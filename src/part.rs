//! A part of a page that is loaded, drawn and sent by itself.

use std::any::{Any, TypeId, type_name};
use std::fmt;
use std::future::Future;
use std::hash::{BuildHasher as _, Hash};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use askama::filters::HtmlSafe;
use askama::{FastWritable, NO_VALUES, Values};
use axum::response::Result;
use foldhash::fast::FixedState;
use futures_util::future::{BoxFuture, FutureExt as _};

use crate::changes::lock;
use crate::here::here;
use crate::shown::{Fresh, Loaded, place};
use crate::{Changes, View};

/// A part of a page that is loaded again by itself when what it shows changes, without what is around it.
///
/// It is to a page what a page is to a site: a struct that names what is shown, how to load that, and when it changes. It
/// has no address of its own. What it draws is a [view](macro@crate::view) with one element around it that has an `id`:
///
/// ```ignore
/// /// A row of the queue.
/// #[derive(PartialEq, Eq, Hash)]
/// struct Row(JobId);
///
/// #[view("row.html")] // <li id="job-{{ job.id }}">…</li>
/// struct RowView {
///     job: Job,
/// }
///
/// impl Part for Row {
///     type Cx = App;
///     type View = RowView;
///
///     async fn load(&self, app: &App) -> axum::response::Result<RowView> {
///         let job = app.job(self.0).await.ok_or(StatusCode::NOT_FOUND)?;
///         Ok(RowView { job })
///     }
///
///     fn changes(&self, app: &App) -> Option<Changes> {
///         Some(app.topics.follow([Topic::Job(self.0)]))
///     }
/// }
/// ```
///
/// What it is in has it as a [`Live`] and writes it like any other view, `{{ row }}`. The page follows what decides which
/// rows there are, and each row what it says:
///
/// ```ignore
/// #[view("queue.html")] // <ul id="queue">{% for row in rows %}{{ row }}{% endfor %}</ul>
/// struct QueueView {
///     layout: Layout,
///     rows: Vec<Live<Row>>,
/// }
///
/// impl Page for Queue {
///     // …
///     async fn load(&self, app: &State<App>) -> axum::response::Result<QueueView> {
///         let jobs = app.jobs().await; // one query, for all that the rows show
///         let rows = jobs.into_iter().map(|job| Row(job.id).with(RowView { job }, app));
///         Ok(QueueView { rows: rows.collect(), layout: Layout::of(app).await })
///     }
///
///     fn changes(&self, app: &State<App>) -> Option<Changes> {
///         Some(app.topics.follow([Topic::Queue]))
///     }
/// }
/// ```
///
/// When job 7 changes, a page that shows it loads job 7, draws that row and sends it. Nothing else is read, drawn or
/// compared, however long the list.
///
/// # What is loaded, and when
///
/// Which part is inside which is where they are written, so it is declared nowhere, and a part can have parts of its own.
/// A change to one loads it with all that is inside it. If it cannot be loaded, as when a job is deleted before the queue
/// is told, what is around it is loaded instead, and in the end the page.
///
/// When something around it is loaded, a part is as well, by whichever of these it was made with:
///
/// - [`with`](Self::with), for what the loader has read already. It is drawn again from that. This is the one for a list
///   that one query can read.
/// - [`live`](Self::live), for what the part reads itself. One that is on the page is taken as it is, and neither loaded
///   nor drawn, if all that it follows are [`Topics`](crate::Topics) and none has changed since. This is the one for
///   what is slow to read, and for what every page has, such as a count in the layout.
///
/// A page that is opened, or that connects again as each does within a minute or so, is loaded whole.
///
/// # What a part may show
///
/// What it shows depends on the struct and on what it loads, and nothing else. Two that are equal are the same part, and
/// one may be taken for the other.
///
/// It is told only of what it follows, so that has to include all that it shows. The same goes for what is around it: a
/// heading that says how many jobs have failed changes when a job does, so it is a part too, or in a page that follows
/// every job. A [`Live`] does not say what is in it, for that reason. Parts are loaded at different moments, so for as
/// long as a change takes to reach them all, one may be ahead of another.
///
/// Its own `id` is what it is sent by. Without one, or with one that is on the page twice, the element around it that has
/// one is sent, and in the end the page: it is right, and more than it had to be. One that is written through a filter,
/// or into a variable, is loaded with what is around it.
///
/// One inside something [kept](crate::keep()) is the browser's with the rest of it, and is not loaded again.
pub trait Part: Eq + Hash + Send + Sync + Sized + 'static {
    /// What it reads from: the application's state, or whatever else its page can lend it. It is cloned for each part.
    type Cx: Clone + Send + Sync + 'static;
    /// What it draws.
    type View: View + Send + 'static;

    /// Reads what it shows.
    ///
    /// Several that change at once are loaded at once, so a loader that gathers what is asked of it together, such as
    /// `async-graphql`'s `DataLoader`, makes one query of them.
    fn load(&self, cx: &Self::Cx) -> impl Future<Output = Result<Self::View>> + Send;

    /// When what it shows may have changed: at each it is loaded again, with others that changed at the same time, four
    /// times a second at most. `None` is a part that changes only with what is around it.
    ///
    /// It is asked once for as long as the part is on the page.
    fn changes(&self, cx: &Self::Cx) -> Option<Changes>;

    /// This part, showing `view`, which has been read already.
    fn with(self, view: Self::View, cx: &Self::Cx) -> Live<Self> {
        Live {
            part: Arc::new(Of {
                part: self,
                cx: cx.clone(),
            }),
            what: What::View(view, Mutex::new(Loaded::Around)),
        }
    }

    /// This part, loaded, unless the page has it already as it now is.
    fn live(self, cx: &Self::Cx) -> impl Future<Output = Result<Live<Self>>> + Send {
        async move {
            let here = here();
            let shown = here.as_ref().and_then(|here| here.shown.as_ref());
            let known = shown.and_then(|shown| shown.find_same(&self));
            if let (Some(here), Some(shown), Some((part, node))) = (&here, shown, &known)
                && shown.is_known(*node)
                && !shown.is_loading(*node, here.loading.as_deref())
                && let Some(fresh) = shown.fresh(here, Some(*node)).await
            {
                return Ok(Live {
                    part: Arc::clone(part),
                    what: What::Same(*node, Mutex::new(fresh)),
                });
            }
            let began = Instant::now();
            // Before it is loaded, so that a change while it loads is not missed.
            let changes = known.is_none().then(|| self.changes(cx)).flatten();
            let view = self.load(cx).await?;
            Ok(Live {
                part: Arc::new(Of {
                    part: self,
                    cx: cx.clone(),
                }),
                what: What::View(view, Mutex::new(Loaded::Alone(began, changes))),
            })
        }
    }
}

/// A [`Part`] as it is written into what is around it: `{{ row }}`. [`with`](Part::with) and [`live`](Part::live) make
/// one.
///
/// Anywhere but on a page of a [`Router`](axum::Router), such as in the answer of a handler, it is the view and nothing
/// more.
pub struct Live<P: Part> {
    part: Arc<Of<P>>,
    what: What<P::View>,
}

enum What<V> {
    View(V, Mutex<Loaded>),
    /// What the open page has, by its place among the parts of that, but for those inside it that had changed.
    Same(usize, Mutex<Vec<Fresh>>),
}

/// A part, and what it reads from.
pub struct Of<P: Part> {
    part: P,
    cx: P::Cx,
}

/// A part of any type.
pub trait AnyPart: Any + Send + Sync {
    /// The same for parts that are the same, and hardly ever for two that are not.
    fn key(&self) -> u64;
    fn is(&self, other: &dyn AnyPart) -> bool;
    fn changes(&self) -> Option<Changes>;
    fn load(self: Arc<Self>) -> BoxFuture<'static, Result<Box<dyn View + Send>>>;
    /// The name of its type, for the log.
    fn name(&self) -> &'static str;
}

pub fn key<P: Part>(part: &P) -> u64 {
    FixedState::default().hash_one((TypeId::of::<P>(), part))
}

/// `part`, if it is this one.
pub fn same<P: Part>(part: &Arc<dyn AnyPart>, as_this: &P) -> Option<Arc<Of<P>>> {
    let part: Arc<dyn Any + Send + Sync> = Arc::<dyn AnyPart>::clone(part);
    let part = part.downcast::<Of<P>>().ok()?;
    (part.part == *as_this).then_some(part)
}

impl<P: Part> AnyPart for Of<P> {
    fn key(&self) -> u64 {
        key(&self.part)
    }

    fn is(&self, other: &dyn AnyPart) -> bool {
        let other = (other as &dyn Any).downcast_ref::<Self>();
        other.is_some_and(|other| other.part == self.part)
    }

    fn changes(&self) -> Option<Changes> {
        self.part.changes(&self.cx)
    }

    fn load(self: Arc<Self>) -> BoxFuture<'static, Result<Box<dyn View + Send>>> {
        async move {
            let view = self.part.load(&self.cx).await?;
            Ok(Box::new(view) as Box<dyn View + Send>)
        }
        .boxed()
    }

    fn name(&self) -> &'static str {
        type_name::<P>()
    }
}

impl<P: Part> FastWritable for Live<P> {
    fn write_into(&self, dest: &mut dyn fmt::Write, values: &dyn Values) -> askama::Result<()> {
        let part: Arc<dyn AnyPart> = Arc::<Of<P>>::clone(&self.part);
        match &self.what {
            What::View(view, loaded) => {
                let loaded = lock(loaded).take();
                place(dest, part, loaded, |dest| view.write(dest, values))
            }
            What::Same(node, fresh) => match here().and_then(|here| here.shown) {
                Some(shown) if shown.has(*node, &part) => {
                    shown.write(*node, &mut lock(fresh), dest)
                }
                _ => Err(askama::Error::custom(
                    "a part that was made for one page, or for an earlier load of it, is written into another",
                )),
            },
        }
    }
}

impl<P: Part> fmt::Display for Live<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_into(f, NO_VALUES).map_err(|_| fmt::Error)
    }
}

impl<P: Part> HtmlSafe for Live<P> {}
