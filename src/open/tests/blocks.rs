//! A page made of blocks, which are in one another and change in every way that a page can.

use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use askama::Values;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Result;
use futures_util::future::{BoxFuture, FutureExt as _, try_join_all};
use tokio::sync::watch::Sender;

use super::style::{STYLES, Style};
use crate::drawn::browser::Numbers;
use crate::{Changes, Live, Page, Part, Topics, View, body, get, watch};

pub const BLOCKS: usize = 9;

#[derive(Clone)]
pub struct Item {
    pub text: usize,
    pub style: Style,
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
    pub name: String,
    pub item: Item,
    pub inside: Vec<Live<Self>>,
    /// What is inside, where that is written as this is loaded.
    pub early: String,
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
            let is_kept_there = is_kept || item.style == Style::Kept;
            let inside = item.inside.iter().map(async |&id| {
                let key = (id, is_kept_there);
                if id % 2 == 0 {
                    Block::live(key, self).await
                } else {
                    Ok(self.block(key).await?.into_live(self))
                }
            });
            let mut inside = try_join_all(inside).await?;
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

    /// Has a block be this from now on.
    pub fn put(&self, id: usize, style: Style, inside: &[usize]) {
        self.items.lock().unwrap()[id] = Some(Item {
            text: 0,
            style,
            inside: inside.to_vec(),
        });
        self.topics.changed([id]);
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
