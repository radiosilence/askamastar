//! A page made of blocks, which are in one another and change in every way that a page can.

use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use askama::{FastWritable as _, NO_VALUES, Values};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Result;
use futures_util::future::{BoxFuture, FutureExt as _};
use tokio::sync::watch::Sender;

use crate::drawn::browser::Numbers;
use crate::{Changes, Live, Page, Part, Topics, View, body, get, keep, watch};

/// How a block is written. No two write the same, as no two templates do.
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
    /// Each of those inside is right after a field that is the browser's, and right before another.
    Fields,
    /// What is inside is written through something that passes it on.
    Passed,
    /// What is inside is gathered by something else first.
    Gathered,
    /// The same, and that changes it.
    Altered,
    /// The same, and that is written here twice.
    Echoed,
    /// Each of those inside is gathered, and they are here from the last to the first.
    Turned,
    /// What is inside is written as this is loaded.
    Early,
    /// What is inside is in an element where space shows, and nothing is sent alone.
    Pre,
    /// The end of its element is left to be implied.
    Open,
}

const STYLES: [Style; 18] = [
    Style::Plain,
    Style::Plain,
    Style::Plain,
    Style::Passed,
    Style::Passed,
    Style::Bare,
    Style::Two,
    Style::Nothing,
    Style::Beside,
    Style::Kept,
    Style::Fields,
    Style::Gathered,
    Style::Altered,
    Style::Echoed,
    Style::Turned,
    Style::Early,
    Style::Pre,
    Style::Open,
];

pub const BLOCKS: usize = 9;

#[derive(Clone)]
struct Item {
    text: usize,
    style: Style,
    /// Each has a larger number, and may be in several, or in one twice.
    inside: Vec<usize>,
}

/// A block by its number, and whether it is inside something that is kept. What is in there has names of its own.
type Key = (usize, bool);

/// Blocks, the first of which is the page. Every one follows itself and nothing else.
#[derive(Clone)]
pub struct App {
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

pub struct Block {
    key: Key,
    name: String,
    item: Item,
    inside: Vec<Live<Self>>,
    early: String,
}

impl App {
    pub fn new(seed: u64, is_slow: bool, names: usize) -> Self {
        let mut items = vec![None; BLOCKS];
        items[0] = Some(Item {
            text: 0,
            style: Style::Plain,
            inside: Vec::new(),
        });
        Self {
            items: Arc::new(Mutex::new(items)),
            untold: Arc::default(),
            topics: Topics::default(),
            any: Sender::new(()),
            numbers: Arc::new(Mutex::new(Numbers(seed))),
            is_slow,
            names,
        }
    }

    pub fn below(&self, n: usize) -> usize {
        self.numbers.lock().unwrap().below(n)
    }

    async fn read(&self, id: usize) -> Option<Item> {
        if self.is_slow {
            tokio::time::sleep(Duration::from_millis(self.below(40) as u64)).await;
        }
        self.items.lock().unwrap()[id].clone()
    }

    fn block(&self, (id, is_kept): Key) -> BoxFuture<'_, Result<Block>> {
        async move {
            let item = self.read(id).await.ok_or(StatusCode::NOT_FOUND)?;
            let mut inside = Vec::new();
            for &id in &item.inside {
                let key = (id, is_kept || item.style == Style::Kept);
                inside.push(if id % 2 == 0 {
                    Block::live(key, self).await?
                } else {
                    self.block(key).await?.into_live(self)
                });
            }
            let mut early = String::new();
            if item.style == Style::Early {
                early.extend(inside.drain(..).map(|part| format!("\n {part}")));
            }
            Ok(Block {
                key: (id, is_kept),
                name: format!("{}{}", if is_kept { "k" } else { "b" }, id % self.names),
                item,
                inside,
                early,
            })
        }
        .boxed()
    }

    /// Changes something, and tells of it.
    pub fn change(&self) {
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
    type Key = Key;
    type Cx = App;

    fn key(&self) -> Key {
        self.key
    }

    async fn load(key: Key, app: &App) -> Result<Self> {
        app.block(key).await
    }

    fn changes((id, _): Key, app: &App) -> Changes {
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
        let (id, text) = (&self.name, self.item.text);
        let tag = |name: &str| (format!("<{name} id=\"{id}\">{text}"), format!("</{name}>"));
        let (start, end) = match self.item.style {
            Style::Plain => tag("div"),
            Style::Fields => tag("form"),
            Style::Passed => tag("ul"),
            Style::Gathered => tag("ol"),
            Style::Altered => tag("menu"),
            Style::Echoed => tag("nav"),
            Style::Turned => tag("aside"),
            Style::Early => tag("main"),
            Style::Pre => tag("pre"),
            Style::Nothing => return Ok(()),
            Style::Bare => (format!("<div>{text}"), "</div>".into()),
            Style::Two => (
                format!("<i id=\"{id}\">{text}</i><b id=\"{id}-2\">"),
                "</b>".into(),
            ),
            Style::Beside => (format!("{text} <div id=\"{id}\">"), "</div> after".into()),
            Style::Kept => (format!("<div{}>{text}", keep(id)), "</div>".into()),
            Style::Open => (format!("<div><p id=\"{id}\">{text}"), "</div>".into()),
        };
        page.write_str(&start)?;
        let inside = || self.inside.iter().map(|part| format!("\n {part}"));
        match self.item.style {
            Style::Passed => {
                for part in &self.inside {
                    write!(page, "\n {part}")?;
                }
            }
            Style::Gathered => page.write_str(&inside().collect::<String>())?,
            Style::Altered => {
                page.write_str(&inside().collect::<String>().replace("</div>", "!</div>"))?;
            }
            Style::Echoed => page.write_str(&inside().collect::<String>().repeat(2))?,
            Style::Turned => {
                let inside: Vec<String> = inside().collect();
                page.write_str(&inside.into_iter().rev().collect::<String>())?;
            }
            Style::Early => page.write_str(&self.early)?,
            Style::Fields => {
                let field = |nth: usize| format!("<input{}>", keep(format!("{id}-field-{nth}")));
                for (nth, part) in self.inside.iter().enumerate() {
                    page.write_str(&field(nth))?;
                    part.write_into(page, values)?;
                }
                page.write_str(&field(self.inside.len()))?;
            }
            _ => {
                for part in &self.inside {
                    page.write_str("\n ")?;
                    part.write_into(page, values)?;
                }
            }
        }
        page.write_str(&end)?;
        Ok(())
    }
}

#[get("/")]
pub struct Blocks;

pub struct BlocksView(Block);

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
        app.block((0, false)).await.map(BlocksView)
    }

    fn changes(&self, app: &State<App>) -> Option<Changes> {
        Some(app.topics.follow([0]))
    }
}
