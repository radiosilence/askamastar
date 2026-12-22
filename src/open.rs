//! A page that somebody has open: what it shows, what each part of it follows, and what it is sent when one changes.

use std::iter;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use askama_datastar::{Pace, PatchElements, paced};
use axum::http::StatusCode;
use axum::response::{IntoResponse as _, Response};
use futures_util::StreamExt as _;
use futures_util::stream::{self, unfold};

use crate::Page;
use crate::changes::{Follows, PAGE, is_since, lock};
use crate::here::{Drawing, Here};
use crate::page::{Instead, write};
use crate::shown::{Loaded, Shown, Written};
use crate::view::{Drawn, Numbered};

struct Open<P: Page> {
    page: P,
    cx: P::Cx,
    address: Arc<str>,
    drawn: Arc<Drawn>,
    /// When it began to be loaded, but for the parts of it that have been since.
    began: Instant,
    /// Asked by the stream if anybody has been told, and by what is loaded for that whom.
    follows: Arc<Mutex<Follows>>,
    numbers: Numbers,
}

/// The numbers that the parts of an open page are told by.
#[derive(Default)]
struct Numbers {
    last: usize,
}

/// Answers with what changes on `page` from the version that is `seen`, for as long as anybody is there to be sent it.
pub async fn follow<P: Page>(
    page: P,
    cx: P::Cx,
    address: Arc<str>,
    seen: &str,
) -> Result<Response, Instead> {
    let mut follows = Follows::default();
    let began = Instant::now();
    // Before the page is loaded, so that a change while it loads is drawn after it, not missed.
    if let Some(changes) = page.changes(&cx) {
        follows.join(PAGE, changes, began, false);
    }
    let here = Here::new(Arc::clone(&address), Drawing::Loading);
    let written = write(&page, &cx, here, 0).await?;
    let mut numbers = Numbers::default();
    let drawn = numbers.give(written, began, None, &mut follows);
    if follows.is_empty() {
        // Which Datastar takes for the end of it, where it asks again after anything else.
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let version = drawn.version();
    let first = (version != seen).then(|| drawn.whole(Some(&address)).patch().id(version));
    let follows = Arc::new(Mutex::new(follows));
    let told = {
        let follows = Arc::clone(&follows);
        stream::poll_fn(move |cx| lock(&follows).poll_told(cx))
    };
    let open = Open {
        page,
        cx,
        address,
        drawn: Arc::new(drawn),
        began,
        follows,
        numbers,
    };
    let told = Box::pin(paced(told, Pace::default()));
    let rest = unfold((open, told), |(mut open, mut told)| async {
        loop {
            told.next().await?;
            let events = open.again().await?;
            if !events.is_empty() {
                return Some((stream::iter(events), (open, told)));
            }
        }
    });
    Ok(askama_datastar::stream(
        stream::iter(first).chain(rest.flatten()),
    ))
}

impl<P: Page> Open<P> {
    /// Loads what has changed, and says what the page is sent for it. `None` if it is over, since the page cannot be
    /// loaded.
    async fn again(&mut self) -> Option<Vec<PatchElements>> {
        let told = lock(&self.follows).take();
        let shown = Arc::new(Shown::new(Arc::clone(&self.drawn), self.began, told));
        let mut here = Here::new(Arc::clone(&self.address), Drawing::Loading);
        here.shown = Some(Arc::clone(&shown));
        let parts = if shown.is_changed() {
            None
        } else {
            shown.fresh(&here, None).await
        };
        let (events, were) = if let Some(parts) = parts {
            let inside = parts.iter().flat_map(|part| {
                let next = self.drawn.nodes[part.node].place.next;
                &self.drawn.nodes[part.node + 1..next]
            });
            let were = inside.map(|node| node.id).collect();
            let mut began = Vec::with_capacity(parts.len());
            let mut now = Vec::with_capacity(parts.len());
            for part in parts {
                began.push((part.node, part.began));
                let drawn = self.number(part.written, part.began, Some(&shown));
                now.push((part.node, drawn));
            }
            drop((here, shown));
            let drawn = Arc::make_mut(&mut self.drawn);
            for (node, began) in began {
                drawn.nodes[node].began = began;
            }
            (drawn.swap(now, &self.address), were)
        } else {
            let (began, room) = (Instant::now(), self.drawn.markup.html.len());
            // Datastar opens the stream again in a second, and is told why then. Whoever deleted what the page shows is
            // on their way to another by that time, and should not be sent back to see it gone.
            let written = write(&self.page, &self.cx, here, room).await.ok()?;
            let now = self.number(written, began, Some(&shown));
            drop(shown);
            let were = self.drawn.nodes.iter().map(|node| node.id).collect();
            self.began = began;
            let events = Arc::make_mut(&mut self.drawn).next(now, &self.address);
            (events, were)
        };
        self.leave(were);
        self.settle();
        Some(events)
    }

    fn number(&mut self, written: Written, began: Instant, shown: Option<&Shown>) -> Drawn {
        self.numbers
            .give(written, began, shown, &mut lock(&self.follows))
    }

    /// Follows nothing more for those that `were` on the page and are nowhere on it now.
    fn leave(&self, were: Vec<usize>) {
        if were.is_empty() {
            return;
        }
        let mut is_there = vec![false; self.numbers.last + 1];
        is_there[PAGE] = true;
        for node in &self.drawn.nodes {
            is_there[node.id] = true;
        }
        if !were.into_iter().all(|id| is_there[id]) {
            lock(&self.follows).retain(|id| is_there[id]);
        }
    }

    /// Forgets the changes that came while this was loaded and are in it, as those are that came before what they are
    /// about began to be.
    fn settle(&self) {
        lock(&self.follows).settle(|told| {
            let parts = self.drawn.nodes.iter().map(|node| (node.id, node.began));
            let all = iter::once((PAGE, self.began)).chain(parts);
            let left = all.filter(|(id, began)| is_since(told, *id, *began));
            left.map(|(id, _)| (id, told[&id])).collect()
        });
    }
}

impl Numbers {
    /// What was `written`, each part of it with the number it has on the page that is `shown`, or with a new one if it is
    /// not there, which is told of what that follows from then on. It `began` to be loaded at this moment.
    fn give(
        &mut self,
        written: Written,
        began: Instant,
        shown: Option<&Shown>,
        follows: &mut Follows,
    ) -> Drawn {
        // Most are where they were, one after another.
        let mut likely = 0;
        Drawn::of(written, |found, around| {
            let (began, same, asked) = match found.loaded.take() {
                Loaded::Around => (around.map_or(began, |around| around.began), None, None),
                Loaded::Alone(began, changes) => (began, None, changes),
                Loaded::Same(node) => (began, Some(node), None),
            };
            let known = shown.and_then(|shown| {
                let node = same.or_else(|| shown.find(&*found.part, likely))?;
                likely = node + 1;
                Some(&shown.drawn.nodes[node])
            });
            if let Some(node) = known {
                return Numbered {
                    id: node.id,
                    began: if same.is_some() { node.began } else { began },
                    is_known: node.is_known,
                };
            }
            self.last += 1;
            let is_late = asked.is_none();
            let changes = asked.unwrap_or_else(|| found.part.changes());
            Numbered {
                id: self.last,
                began,
                is_known: follows.join(self.last, changes, began, is_late),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fmt;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use askama::{FastWritable as _, NO_VALUES, Values};
    use axum::Router;
    use axum::body::{Body, BodyDataStream, to_bytes};
    use axum::extract::State;
    use axum::http::{Request, StatusCode};
    use axum::response::{Response, Result};
    use futures_util::StreamExt as _;
    use futures_util::future::{BoxFuture, FutureExt as _};
    use tokio::sync::watch::Sender;
    use tower::ServiceExt as _;

    use crate::browser::{Numbers, apply, spaced};
    use crate::keep::{Markup, keep};
    use crate::shown::Written;
    use crate::{Changes, Live, Page, Part, RouterExt as _, Topics, View, body, get, watch};

    /// How a block is written.
    #[derive(Clone, Copy, PartialEq)]
    enum Style {
        Plain,
        /// With no `id`.
        Bare,
        /// As two elements.
        Two,
        Nothing,
        /// With text beside its element.
        Beside,
        /// What is inside is the browser's.
        Kept,
        /// What is inside is written through something that passes it on.
        Passed,
        /// What is inside is gathered by something else first.
        Filtered,
        /// The same, and that changes it.
        Altered,
        /// The same, and that is written here twice.
        Echoed,
        /// Each of those inside is gathered, and they are here from the last to the first.
        Turned,
        /// What is inside is in an element where space shows, and nothing is sent alone.
        Pre,
        /// The end of its element is left to be implied.
        Open,
    }

    const BLOCKS: usize = 9;

    const STYLES: [Style; 15] = [
        Style::Plain,
        Style::Plain,
        Style::Passed,
        Style::Passed,
        Style::Bare,
        Style::Two,
        Style::Nothing,
        Style::Beside,
        Style::Kept,
        Style::Filtered,
        Style::Altered,
        Style::Echoed,
        Style::Turned,
        Style::Pre,
        Style::Open,
    ];

    #[derive(Clone)]
    struct Item {
        text: usize,
        style: Style,
        /// Each has a larger number, and may be in several, or in one twice.
        inside: Vec<usize>,
    }

    /// Blocks, the first of which is the page. Every one follows itself and nothing else.
    #[derive(Clone)]
    struct App {
        items: Arc<Mutex<Vec<Option<Item>>>>,
        /// Those that had something in them that is gone, and have not been told.
        untold: Arc<Mutex<Vec<usize>>>,
        topics: Topics<usize>,
        any: Sender<()>,
        numbers: Arc<Mutex<Numbers>>,
        /// Whether reading takes any time.
        is_slow: bool,
        /// How many names there are for elements. Blocks have to share them if there are fewer than of those.
        names: usize,
    }

    struct Block {
        id: usize,
        name: usize,
        item: Item,
        inside: Vec<Live<Self>>,
    }

    impl App {
        fn below(&self, n: usize) -> usize {
            self.numbers.lock().unwrap().below(n)
        }

        async fn read(&self, id: usize) -> Option<Item> {
            if self.is_slow {
                tokio::time::sleep(Duration::from_millis(self.below(40) as u64)).await;
            }
            self.items.lock().unwrap()[id].clone()
        }

        fn block(&self, id: usize) -> BoxFuture<'_, Result<Block>> {
            async move {
                let item = self.read(id).await.ok_or(StatusCode::NOT_FOUND)?;
                let mut inside = Vec::new();
                for &id in &item.inside {
                    inside.push(if id % 2 == 0 {
                        Block::live(id, self).await?
                    } else {
                        self.block(id).await?.into_live(self)
                    });
                }
                Ok(Block {
                    id,
                    name: id % self.names,
                    item,
                    inside,
                })
            }
            .boxed()
        }

        /// Changes something, and tells of it.
        fn change(&self) {
            let mut items = self.items.lock().unwrap();
            let (id, what) = (self.below(items.len()), self.below(12));
            let last = items.len();
            let mut changed = vec![id];
            if what == 0 && id > 0 {
                // It cannot be loaded, and what it was in is told of that only once there is another by its name.
                items[id] = None;
                let mut untold = self.untold.lock().unwrap();
                for (around, item) in items.iter_mut().enumerate() {
                    if let Some(item) = item
                        && item.inside.contains(&id)
                    {
                        item.inside.retain(|inside| *inside != id);
                        untold.push(around);
                    }
                }
            } else if let Some(item) = &mut items[id] {
                match what {
                    1..=3 if id > 0 => item.style = STYLES[self.below(STYLES.len())],
                    4..=6 if id + 1 < last && item.inside.len() < 3 => {
                        let new = id + 1 + self.below(last - id - 1);
                        let at = self.below(item.inside.len() + 1);
                        item.inside.insert(at, new);
                        items[new].get_or_insert_with(|| {
                            changed.append(&mut self.untold.lock().unwrap());
                            Item {
                                text: 7,
                                style: STYLES[self.below(STYLES.len())],
                                inside: Vec::new(),
                            }
                        });
                    }
                    7 if !item.inside.is_empty() => {
                        item.inside.remove(self.below(item.inside.len()));
                    }
                    8 if !item.inside.is_empty() => {
                        let by = self.below(item.inside.len());
                        item.inside.rotate_left(by);
                    }
                    _ => item.text = self.below(200),
                }
            }
            drop(items);
            self.topics.changed(changed);
            self.any.send_replace(());
        }
    }

    impl Part for Block {
        type Key = usize;
        type Cx = App;

        fn key(&self) -> usize {
            self.id
        }

        async fn load(id: usize, app: &App) -> Result<Self> {
            app.block(id).await
        }

        fn changes(id: usize, app: &App) -> Changes {
            let own = app.topics.follow([id]);
            match id {
                3 | 8 => watch(app.any.subscribe()),
                5 => own.or(watch(app.any.subscribe())),
                _ => own,
            }
        }
    }

    impl View for Block {
        fn draw(&self) -> askama::Result<String> {
            let mut html = String::new();
            self.write(&mut html, NO_VALUES)?;
            Ok(html)
        }

        fn write(&self, page: &mut dyn fmt::Write, values: &dyn Values) -> askama::Result<()> {
            let (id, text) = (self.name, self.item.text);
            let (start, end) = match self.item.style {
                Style::Plain => (format!("<div id=\"b{id}\">{text}"), "</div>"),
                Style::Passed
                | Style::Filtered
                | Style::Altered
                | Style::Echoed
                | Style::Turned => (format!("<ul id=\"b{id}\">{text}"), "</ul>"),
                Style::Bare => (format!("<div>{text}"), "</div>"),
                Style::Two => (
                    format!("<i id=\"b{id}\">{text}</i><b id=\"c{id}\">"),
                    "</b>",
                ),
                Style::Nothing => return Ok(()),
                Style::Beside => (format!("{text} <div id=\"b{id}\">"), "</div> after"),
                Style::Kept => (format!("<div{}>{text}", keep(format!("b{id}"))), "</div>"),
                Style::Pre => (format!("<pre id=\"b{id}\">{text}"), "</pre>"),
                Style::Open => (format!("<div><p id=\"b{id}\">{text}"), "</div>"),
            };
            page.write_str(&start)?;
            let inside = || self.inside.iter().map(|part| format!("\n {part}"));
            match self.item.style {
                Style::Passed => {
                    for part in &self.inside {
                        write!(page, "\n {part}")?;
                    }
                }
                Style::Filtered => page.write_str(&inside().collect::<String>())?,
                Style::Altered => {
                    page.write_str(&inside().collect::<String>().replace("</div>", "!</div>"))?;
                }
                Style::Echoed => page.write_str(&inside().collect::<String>().repeat(2))?,
                Style::Turned => {
                    let inside: Vec<String> = inside().collect();
                    page.write_str(&inside.into_iter().rev().collect::<String>())?;
                }
                _ => {
                    for part in &self.inside {
                        page.write_str("\n ")?;
                        part.write_into(page, values)?;
                    }
                }
            }
            page.write_str(end)?;
            Ok(())
        }
    }

    #[get("/")]
    struct Blocks;

    struct BlocksView(Block);

    impl View for BlocksView {
        fn draw(&self) -> askama::Result<String> {
            unreachable!("a page is written")
        }

        fn write(&self, page: &mut dyn fmt::Write, values: &dyn Values) -> askama::Result<()> {
            write!(page, "<html><body{}>", body())?;
            self.0.write(page, values)?;
            write!(page, "<p>{}</p></body></html>", "foot ".repeat(600))?;
            Ok(())
        }
    }

    impl Page for Blocks {
        type Cx = State<App>;
        type View = BlocksView;

        async fn load(&self, app: &State<App>) -> Result<BlocksView> {
            app.block(0).await.map(BlocksView)
        }

        fn changes(&self, app: &State<App>) -> Option<Changes> {
            Some(app.topics.follow([0]))
        }
    }

    async fn ask(router: &Router, headers: &[(&str, &str)]) -> Response {
        let mut request = Request::get("/");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let request = request.body(Body::empty()).unwrap();
        router.clone().oneshot(request).await.unwrap()
    }

    async fn page(router: &Router) -> String {
        let body = ask(router, &[]).await.into_body();
        let body = to_bytes(body, 1 << 20).await.unwrap();
        String::from_utf8(body.to_vec()).unwrap()
    }

    async fn follow(router: &Router, version: &str) -> BodyDataStream {
        let headers = [("datastar-request", "true"), ("last-event-id", version)];
        let response = ask(router, &headers).await;
        assert_eq!(response.status(), StatusCode::OK);
        response.into_body().into_data_stream()
    }

    /// What is on a page, without what is the browser's, and its version.
    fn compared(html: &str) -> (String, String) {
        let (_, rest) = html.split_once("data-seen=\"").unwrap();
        let (version, rest) = rest.split_once('"').unwrap();
        let (_, inside) = rest.rsplit_once("el.follow()\">").unwrap();
        let written = Written {
            html: inside.to_owned(),
            found: Vec::new(),
        };
        (spaced(&Markup::of(written).0.html), version.to_owned())
    }

    /// Whatever changes, and whenever, a page that is open ends as it would be if it were opened then.
    async fn ends_as_it_is(seed: u64, is_slow: bool, names: usize) {
        const STEPS: usize = 60;
        let app = App {
            items: Arc::new(Mutex::new(vec![None; BLOCKS])),
            untold: Arc::default(),
            topics: Topics::default(),
            any: Sender::new(()),
            numbers: Arc::new(Mutex::new(Numbers(seed))),
            is_slow,
            names,
        };
        app.items.lock().unwrap()[0] = Some(Item {
            text: 0,
            style: Style::Plain,
            inside: Vec::new(),
        });
        let router = Router::new().page::<Blocks>().with_state(app.clone());
        let mut html = page(&router).await;
        let mut version = compared(&html).1;
        let mut open = follow(&router, &version).await;
        let mut changes = 0;
        for step in 0..STEPS {
            let mut said = compared(&html).0.replace("foot ", "") + "\n";
            let (changing, count) = (app.clone(), 1 + app.below(6));
            changes += count;
            let changing = tokio::spawn(async move {
                for _ in 0..count {
                    changing.change();
                    tokio::time::sleep(Duration::from_millis(changing.below(70) as u64)).await;
                }
            });
            let mut is_quiet = false;
            while !is_quiet {
                match tokio::time::timeout(Duration::from_secs(3), open.next()).await {
                    Ok(Some(sent)) => {
                        let sent = sent.unwrap();
                        for event in std::str::from_utf8(&sent).unwrap().split("\n\n") {
                            if event.contains("data: ") {
                                html = apply(&html, event);
                                let short = event.split("</body>").next().unwrap();
                                let short = short.rsplit("el.follow()\">").next().unwrap();
                                said += &(short.replace("foot ", "") + "\n");
                            }
                            if let Some((_, id)) = event.split_once("id: ") {
                                version = id.lines().next().unwrap().to_owned();
                            }
                        }
                    }
                    // A minute has gone.
                    Ok(None) => open = follow(&router, &version).await,
                    Err(_) => is_quiet = true,
                }
            }
            changing.await.unwrap();
            let (is, is_version) = compared(&page(&router).await);
            let shown = compared(&html).0;
            assert_eq!(shown, is, "after {step} of {seed}: {said}");
            assert_eq!(version, is_version, "after {step} of {seed}: {said}{is}");
        }
        assert!(changes > STEPS);
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_ends_as_it_is_whatever_changes_in_it() {
        for seed in 0..60 {
            ends_as_it_is(seed, false, BLOCKS).await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_ends_as_it_is_whatever_changes_while_it_loads() {
        for seed in 100..160 {
            ends_as_it_is(seed, true, BLOCKS).await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_page_ends_as_it_is_where_an_id_is_on_it_more_than_once() {
        for seed in 200..260 {
            ends_as_it_is(seed, false, 5).await;
        }
    }
}
