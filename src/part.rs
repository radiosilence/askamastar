//! A part of a page that is loaded, drawn and sent by itself.

use std::any::{Any, TypeId, type_name};
use std::fmt;
use std::future::Future;
use std::hash::{BuildHasher as _, Hash};
use std::sync::{Arc, Mutex};

use askama::filters::HtmlSafe;
use askama::{FastWritable, NO_VALUES, Values};
use axum::response::Result;
use foldhash::fast::FixedState;
use futures_util::future::{BoxFuture, FutureExt as _};

use crate::clock::Instant;
use crate::drawn::{Found, Loaded, Written, draw, gather, paste, place};
use crate::open::{Had, had};
use crate::page::undrawn;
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
///     fn changes(&self, app: &State<App>) -> Changes {
///         app.topics.follow([Topic::Queue])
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
///   for a list that one query can read. If many of them change at once, more than 32 and more than one in 32, that is
///   loaded in their place, and once.
/// - [`live`](Self::live), for what the part reads itself. One that is on the page is taken as it is, and neither loaded
///   nor drawn, if all that it follows are [`Topics`](crate::Topics) and [`every`](crate::every()), and none has changed
///   since. This is the one for what is slow to read, for what every page has, such as a count in the layout, and for
///   what takes no reading, such as how long ago something was.
///
/// A page that is opened, or that connects again as each does within a minute or so, is loaded whole.
///
/// # What a part may show
///
/// What it shows depends on its key and on what it loads, and nothing else. Two of a type with the same key are the same
/// part, and one may be taken for the other.
///
/// The page is not loaded with it, so if only some people may see it, `load` checks that this is one of them, from what is
/// true by then. [`Cx`](Self::Cx) is from when the page was opened or last connected, up to about a minute before.
///
/// It is told only of what it follows, so that has to include all that it shows. The same goes for what is around it: a
/// heading that says how many jobs have failed changes when a job does, so it is a part too, or in a page that follows
/// every job. A [`Live`] does not say what is in it, for that reason. Parts are loaded at different moments, so for as
/// long as a change takes to reach them all, one may be ahead of another.
///
/// It is sent by the `id` of the one element that it is. Without one, or with one that is on the page twice, the element
/// around it that has one is sent, and in the end the page: it is right, and more than it had to be.
///
/// One in the block of a filter, or of a component that is written as one, is loaded by itself as well if the filter
/// writes its block straight to where it goes, as `write!(f, "<div>{block}</div>")` does. If it makes a string of the
/// block, or has a writer of its own for it, what it writes may depend on what the part says, so the part is loaded with
/// what is around it. So is one that is written while something is loaded, as into a string. What a part says comes to a
/// writer in pieces, and one that passes on an empty text and a single character as they are is trusted to do so with all
/// of them.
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
    /// It is asked once for as long as the part is on the page and that is connected, and once more when all that is followed
    /// there has ended. A part that waits for one thing answers `Changes::default()` once it has that, or the page goes on
    /// connecting again for it.
    fn changes(key: Self::Key, cx: &Self::Cx) -> Changes;

    /// This, which has been read already, as a part of what it is written into.
    ///
    /// What it follows is asked for once it is on a page. [`Topics`](crate::Topics) can say what has changed since it was
    /// read, and a stream such as [`watch`](crate::watch()) cannot, so for one that follows a stream what is around it is
    /// loaded once more. Where that reads others each time, as a random choice does, follow topics: a change to one in the
    /// moment between is not seen otherwise until the page connects again.
    fn into_live(self, cx: &Self::Cx) -> Live<Self> {
        Live {
            part: Of::<Self>::new(self.key(), cx, true),
            loaded: Loaded::Around,
            what: What::Read(self, Vec::new()),
        }
    }

    /// The one with this key, loaded, unless the page has it already as it now is.
    ///
    /// An error is one of [`load`](Self::load). It is drawn once it is written, so one of its template is an error of what
    /// it is written into.
    ///
    /// Several are loaded at once if they are waited for at once, as `try_join_all` does. In a task of its own it is always
    /// loaded, since what the page has is not known there.
    fn live(
        key: Self::Key,
        cx: &Self::Cx,
    ) -> impl Future<Output = Result<Live<Self>>> + Send + use<Self> {
        let part = Of::<Self>::new(key, cx, false);
        async move {
            // Before it is loaded, so that a change while it loads is not missed.
            let changes = match had(&*part).await {
                Some(Had::Now(drawn)) => {
                    return Ok(Live {
                        part,
                        loaded: Loaded::Alone(drawn.began, None),
                        what: What::Drawn(drawn),
                    });
                }
                Some(Had::Before) => None,
                None => Some(Arc::new(Mutex::new(Some(part.changes().begun())))),
            };
            let (view, gathered, began) = part.read().await?;
            Ok(Live {
                part,
                loaded: Loaded::Alone(began, changes),
                what: What::Read(view, gathered),
            })
        }
    }
}

/// A [`Part`] as it is written into what is around it: `{{ row }}`. [`into_live`](Part::into_live) and
/// [`live`](Part::live) make one.
///
/// Where the page is not known, it is the view and nothing more: in the answer of a handler, or in `spawn_blocking` or a
/// task of its own while a page is loaded.
pub struct Live<P: Part> {
    part: Arc<dyn AnyPart>,
    loaded: Loaded,
    what: What<P>,
}

enum What<P> {
    /// It has been read, with these parts written meanwhile, and is drawn where it is written.
    Read(P, Vec<Found>),
    /// It is taken as the page has it.
    Drawn(Written),
}

impl<P: Part> FastWritable for Live<P> {
    fn write_into(&self, dest: &mut dyn fmt::Write, values: &dyn Values) -> askama::Result<()> {
        place(dest, &self.part, &self.loaded, |dest| match &self.what {
            What::Read(view, gathered) => {
                paste(dest, "", gathered)?;
                view.write(dest, values)
            }
            What::Drawn(Written { html, found, .. }) => paste(dest, html, found),
        })
    }
}

impl<P: Part> fmt::Display for Live<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_into(f, NO_VALUES).map_err(|_| fmt::Error)
    }
}

impl<P: Part> HtmlSafe for Live<P> {}

/// A part of any type: which it is, and how it is loaded and followed.
pub trait AnyPart: Any + Send + Sync {
    /// The same for parts that are the same, and hardly ever for two that are not.
    fn hash(&self) -> u64;
    fn is(&self, other: &dyn AnyPart) -> bool;
    fn changes(&self) -> Changes;
    /// Whether what it is in reads it, along with others.
    fn is_read_with_others(&self) -> bool;
    /// Loads it and draws it. It is about `room` long.
    fn load(self: Arc<Self>, room: usize) -> BoxFuture<'static, Result<Written>>;
    /// The name of its type, for the log.
    fn name(&self) -> &'static str;
}

struct Of<P: Part> {
    key: P::Key,
    cx: P::Cx,
    is_read_with_others: bool,
}

impl<P: Part> Of<P> {
    fn new(key: P::Key, cx: &P::Cx, is_read_with_others: bool) -> Arc<Self> {
        Arc::new(Self {
            key,
            cx: cx.clone(),
            is_read_with_others,
        })
    }

    /// Loads it, with the parts that are written meanwhile and when it began.
    async fn read(&self) -> Result<(P, Vec<Found>, Instant)> {
        let began = Instant::now();
        let (view, gathered) = gather(P::load(self.key.clone(), &self.cx)).await;
        Ok((view?, gathered, began))
    }
}

impl<P: Part> AnyPart for Of<P> {
    fn hash(&self) -> u64 {
        FixedState::default().hash_one((TypeId::of::<P>(), &self.key))
    }

    fn is(&self, other: &dyn AnyPart) -> bool {
        let other = (other as &dyn Any).downcast_ref::<Self>();
        other.is_some_and(|other| other.key == self.key)
    }

    fn changes(&self) -> Changes {
        P::changes(self.key.clone(), &self.cx)
    }

    fn is_read_with_others(&self) -> bool {
        self.is_read_with_others
    }

    fn load(self: Arc<Self>, room: usize) -> BoxFuture<'static, Result<Written>> {
        async move {
            let (view, gathered, began) = self.read().await?;
            draw(&view, &gathered, began, room).map_err(|e| undrawn(e).into())
        }
        .boxed()
    }

    fn name(&self) -> &'static str {
        type_name::<P>()
    }
}
