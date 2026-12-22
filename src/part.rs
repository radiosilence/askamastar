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

/// A [view](macro@crate::view) that can load itself, and so is loaded, drawn and sent by itself when what it shows
/// changes, without the page around it.
///
/// It says which one it is, how to load that one, and what it follows:
///
/// ```ignore
/// /// A row of the queue.
/// #[view("row.html")] // <li id="job-{{ job.id }}">…</li>
/// struct Row {
///     job: Job,
/// }
///
/// impl Part for Row {
///     type Key = JobId;
///     type Cx = App;
///
///     fn key(&self) -> JobId {
///         self.job.id
///     }
///
///     async fn load(id: JobId, app: &App) -> axum::response::Result<Self> {
///         let job = app.job(id).await.ok_or(StatusCode::NOT_FOUND)?;
///         Ok(Self { job })
///     }
///
///     fn changes(id: JobId, app: &App) -> Changes {
///         app.topics.follow([Topic::Job(id)])
///     }
/// }
/// ```
///
/// What it is in has it as a [`Live`] and writes it as it would any other view, `{{ row }}`. The page follows what decides
/// which rows there are, and each row what it says:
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
///         let rows = jobs.into_iter().map(|job| Row { job }.into_live(app));
///         Ok(QueueView { rows: rows.collect(), layout: Layout::of(app).await? })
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
/// A change to one loads it, with what it loads for those inside it. If it cannot be loaded, as when a job is deleted
/// before the queue is told, what is around it is loaded instead, and in the end the page.
///
/// When something around it is loaded, a part is as well, by whichever of these it was made with:
///
/// - [`into_live`](Self::into_live), for what the loader has read already. It is drawn again from that. This is the one
///   for a list that one query can read.
/// - [`live`](Self::live), for what the part reads itself. One that is on the page is taken as it is, and neither loaded
///   nor drawn, if all that it follows are [`Topics`](crate::Topics) and [`every`](crate::every()), and none has changed
///   since. This is the one for what is slow to read, and for what every page has, such as a count in the layout.
///
/// A page that is opened, or that connects again as each does within a minute or so, is loaded whole.
///
/// # What a part may show
///
/// What it shows depends on its key and on what it loads, and nothing else. Two of a type with the same key are the same
/// part, and one may be taken for the other.
///
/// It is told only of what it follows, so that has to include all that it shows. The same goes for what is around it: a
/// heading that says how many jobs have failed changes when a job does, so it is a part too, or in a page that follows
/// every job. A [`Live`] does not say what is in it, for that reason. Parts are loaded at different moments, so for as
/// long as a change takes to reach them all, one may be ahead of another.
///
/// It is sent by the `id` of the one element that it is. Without one, or with one that is on the page twice, the element
/// around it that has one is sent, and in the end the page: it is right, and more than it had to be.
///
/// One in the block of a filter is loaded by itself if the filter passes on what it is given as that is written. One that
/// is gathered first, as into a string or a variable, may be changed before it is on the page, and is loaded with what is
/// around it.
///
/// One inside something [kept](crate::keep()) is the browser's with the rest of it, and is loaded with the page alone.
///
/// The [tutorial](crate::tutorial) builds an application of parts, and [how it works](crate::how_it_works) has pictures
/// of what is loaded and sent.
pub trait Part: View + Send + Sized + 'static {
    /// Which it is of those of its type: a job's number, or `()` where there is only one.
    type Key: Clone + Eq + Hash + Send + Sync + 'static;
    /// What it is loaded from: the application's state, or whatever else its page can lend it. Each part has a clone.
    type Cx: Clone + Send + Sync + 'static;

    /// Which one this is.
    fn key(&self) -> Self::Key;

    /// Reads what it shows.
    ///
    /// Several that change at once are loaded at once, so a loader that gathers what is asked of it together, such as
    /// `async-graphql`'s `DataLoader`, makes one query of them.
    fn load(key: Self::Key, cx: &Self::Cx) -> impl Future<Output = Result<Self>> + Send;

    /// When what it shows may have changed: at each it is loaded again, with others that changed at the same time, four
    /// times a second at most.
    ///
    /// It is asked once for as long as the part is on the page.
    fn changes(key: Self::Key, cx: &Self::Cx) -> Changes;

    /// This, which has been read already, as a part of what it is written into.
    fn into_live(self, cx: &Self::Cx) -> Live<Self> {
        Live {
            part: Arc::new(Of {
                key: self.key(),
                cx: cx.clone(),
            }),
            what: What::View(self, Mutex::new(Loaded::Around)),
        }
    }

    /// The one with this key, loaded, unless the page has it already as it now is.
    ///
    /// Several are loaded at once if they are waited for at once, as `try_join_all` does.
    fn live(key: Self::Key, cx: &Self::Cx) -> impl Future<Output = Result<Live<Self>>> + Send {
        async move {
            let here = here();
            let shown = here.as_ref().and_then(|here| here.shown.as_ref());
            let known = shown.and_then(|shown| shown.find_same::<Self>(&key));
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
            let changes = known.is_none().then(|| Self::changes(key.clone(), cx));
            let view = Self::load(key.clone(), cx).await?;
            Ok(Live {
                part: Arc::new(Of {
                    key,
                    cx: cx.clone(),
                }),
                what: What::View(view, Mutex::new(Loaded::Alone(began, changes))),
            })
        }
    }
}

/// A [`Part`] as it is written into what is around it: `{{ row }}`. [`into_live`](Part::into_live) and
/// [`live`](Part::live) make one.
///
/// Anywhere but on a page of a [`Router`](axum::Router), such as in the answer of a handler, it is the view and nothing
/// more.
pub struct Live<P: Part> {
    part: Arc<Of<P>>,
    what: What<P>,
}

enum What<P> {
    View(P, Mutex<Loaded>),
    /// What the open page has, by its place among the parts of that, but for those inside it that had changed.
    Same(usize, Mutex<Vec<Fresh>>),
}

/// Which part it is, and what it is loaded from.
pub struct Of<P: Part> {
    key: P::Key,
    cx: P::Cx,
}

/// A part of any type.
pub trait AnyPart: Any + Send + Sync {
    /// The same for parts that are the same, and hardly ever for two that are not.
    fn hash(&self) -> u64;
    fn is(&self, other: &dyn AnyPart) -> bool;
    fn changes(&self) -> Changes;
    fn load(self: Arc<Self>) -> BoxFuture<'static, Result<Box<dyn View + Send>>>;
    /// The name of its type, for the log.
    fn name(&self) -> &'static str;
}

pub fn hash<P: Part>(key: &P::Key) -> u64 {
    FixedState::default().hash_one((TypeId::of::<P>(), key))
}

/// `part`, if it is the one of this type with this key.
pub fn same<P: Part>(part: &Arc<dyn AnyPart>, key: &P::Key) -> Option<Arc<Of<P>>> {
    let part: Arc<dyn Any + Send + Sync> = Arc::<dyn AnyPart>::clone(part);
    let part = part.downcast::<Of<P>>().ok()?;
    (part.key == *key).then_some(part)
}

impl<P: Part> AnyPart for Of<P> {
    fn hash(&self) -> u64 {
        hash::<P>(&self.key)
    }

    fn is(&self, other: &dyn AnyPart) -> bool {
        let other = (other as &dyn Any).downcast_ref::<Self>();
        other.is_some_and(|other| other.key == self.key)
    }

    fn changes(&self) -> Changes {
        P::changes(self.key.clone(), &self.cx)
    }

    fn load(self: Arc<Self>) -> BoxFuture<'static, Result<Box<dyn View + Send>>> {
        async move {
            let view = P::load(self.key.clone(), &self.cx).await?;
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
