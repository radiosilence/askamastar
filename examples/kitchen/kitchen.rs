//! What has been ordered and how far it is. The kitchen is pretend, and so is the database it is kept in, which takes its
//! time over each query, prints it and remembers it.

use std::collections::VecDeque;
use std::fmt::{self, Display};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use askamastar::{Changes, Topics};
use serde::{Deserialize, Serialize};
use tokio::time::{Instant, sleep};

/// How long the database takes over a query.
pub const QUERY: Duration = Duration::from_millis(20);

/// How many tickets there is room for on the rail.
pub const RAIL: usize = 10;

/// How many of the last queries are remembered.
const REMEMBERED: usize = 1000;

#[derive(Clone, Default)]
pub struct Kitchen {
    data: Arc<Mutex<Data>>,
    pub topics: Topics<Topic>,
    pub log: Log,
}

/// What the database was asked, by whoever shares this.
#[derive(Clone, Default)]
pub struct Log {
    asked: Arc<Mutex<Asked>>,
    topics: Topics<()>,
}

/// What can change.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Topic {
    /// Which tickets are open.
    Tickets,
    /// Which dishes are on a ticket.
    Ticket(u32),
    /// How many of them are ready.
    Tally(u32),
    Dish(u32),
    /// Which dishes a station has to cook.
    Station(Station),
}

#[derive(Default)]
struct Data {
    /// In the order they came.
    tickets: Vec<Ticket>,
    dishes: Vec<Dish>,
    /// How many there have been.
    orders: usize,
    last: u32,
}

#[derive(Default)]
struct Asked {
    /// The latest first.
    last: VecDeque<String>,
    /// How much in all.
    count: usize,
}

#[derive(Clone)]
pub struct Ticket {
    pub id: u32,
    pub table: usize,
    pub ordered: Instant,
}

#[derive(Clone)]
pub struct Dish {
    pub id: u32,
    pub ticket: u32,
    pub table: usize,
    pub name: &'static str,
    pub station: Station,
    pub stage: Stage,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Station {
    Grill,
    Fryer,
    Larder,
    Pastry,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Waiting,
    Cooking,
    Ready,
}

/// How many dishes are ready, of how many.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    pub ready: usize,
    pub of: usize,
}

/// What is ordered, by the table and what it has. After the last comes the first again.
const ORDERS: [(usize, &[(&str, Station)]); 10] = [
    (9, &[RIBEYE, APPLE_TART]),
    (4, &[HADDOCK, CHIPS, BURGER]),
    (6, &[OYSTERS, WHOLE_BREAM]),
    (2, &[PORK_TERRINE, CAESAR_SALAD, ONION_RINGS]),
    (15, &[CHEESECAKE, TRIFLE]),
    (7, &[WHOLE_BREAM, CHIPS, CAESAR_SALAD]),
    (9, &[APPLE_TART]),
    (11, &[BURGER, BURGER, CHIPS]),
    (3, &[OYSTERS, RIBEYE, ONION_RINGS]),
    (12, &[HADDOCK, CHEESECAKE]),
];

const RIBEYE: (&str, Station) = ("Ribeye", Station::Grill);
const BURGER: (&str, Station) = ("Burger", Station::Grill);
const WHOLE_BREAM: (&str, Station) = ("Whole bream", Station::Grill);
const HADDOCK: (&str, Station) = ("Haddock", Station::Fryer);
const CHIPS: (&str, Station) = ("Chips", Station::Fryer);
const ONION_RINGS: (&str, Station) = ("Onion rings", Station::Fryer);
const OYSTERS: (&str, Station) = ("Oysters", Station::Larder);
const PORK_TERRINE: (&str, Station) = ("Pork terrine", Station::Larder);
const CAESAR_SALAD: (&str, Station) = ("Caesar salad", Station::Larder);
const APPLE_TART: (&str, Station) = ("Apple tart", Station::Pastry);
const CHEESECAKE: (&str, Station) = ("Cheesecake", Station::Pastry);
const TRIFLE: (&str, Station) = ("Trifle", Station::Pastry);

impl Station {
    pub const ALL: [Self; 4] = [Self::Grill, Self::Fryer, Self::Larder, Self::Pastry];
}

impl Display for Station {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Grill => "grill",
            Self::Fryer => "fryer",
            Self::Larder => "larder",
            Self::Pastry => "pastry",
        })
    }
}

impl Display for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Waiting => "waiting",
            Self::Cooking => "cooking",
            Self::Ready => "ready",
        })
    }
}

impl<'a> FromIterator<&'a Dish> for Tally {
    fn from_iter<I: IntoIterator<Item = &'a Dish>>(dishes: I) -> Self {
        dishes
            .into_iter()
            .fold(Self { ready: 0, of: 0 }, |tally, dish| Self {
                ready: tally.ready + usize::from(dish.stage == Stage::Ready),
                of: tally.of + 1,
            })
    }
}

/// What is read. Each of these is a query.
impl Kitchen {
    /// Which tickets are open.
    pub async fn tickets(&self) -> Vec<u32> {
        let ids = |data: &Data| data.tickets.iter().map(|ticket| ticket.id).collect();
        self.ask("open tickets", ids).await
    }

    /// A ticket and its dishes, unless it has gone.
    pub async fn ticket(&self, id: u32) -> Option<(Ticket, Vec<Dish>)> {
        self.ask(format!("ticket {id}"), |data| {
            let ticket = data.tickets.iter().find(|ticket| ticket.id == id)?;
            Some((ticket.clone(), data.dishes_of(id).cloned().collect()))
        })
        .await
    }

    pub async fn dish(&self, id: u32) -> Option<Dish> {
        let dish = |data: &Data| data.dishes.iter().find(|dish| dish.id == id).cloned();
        self.ask(format!("dish {id}"), dish).await
    }

    pub async fn tally(&self, ticket: u32) -> Tally {
        let tally = |data: &Data| data.dishes_of(ticket).collect();
        self.ask(format!("tally {ticket}"), tally).await
    }

    /// How many dishes a station has to cook.
    pub async fn count_at(&self, station: Station) -> usize {
        let count = |data: &Data| data.dishes_at(station).count();
        self.ask(format!("{station} count"), count).await
    }

    /// What they are.
    pub async fn dishes_at(&self, station: Station) -> Vec<Dish> {
        let dishes = |data: &Data| data.dishes_at(station).cloned().collect();
        self.ask(format!("{station} dishes"), dishes).await
    }

    async fn ask<T>(&self, query: impl Display, read: impl FnOnce(&Data) -> T) -> T {
        println!("{query}");
        sleep(QUERY).await;
        let answer = read(&self.data());
        self.log.add(query.to_string());
        answer
    }

    fn data(&self) -> MutexGuard<'_, Data> {
        self.data.lock().expect("nobody panicked holding it")
    }
}

impl Log {
    fn add(&self, query: String) {
        {
            let mut asked = self.asked();
            asked.last.truncate(REMEMBERED - 1);
            asked.last.push_front(query);
            asked.count += 1;
        }
        self.topics.changed([()]);
    }

    /// How much has been asked.
    pub fn count(&self) -> usize {
        self.asked().count
    }

    /// The last `count` things that were, the latest first.
    pub fn last(&self, count: usize) -> Vec<String> {
        self.asked().last.iter().take(count).cloned().collect()
    }

    /// Says when something is asked.
    pub fn changes(&self) -> Changes {
        self.topics.follow([()])
    }

    fn asked(&self) -> MutexGuard<'_, Asked> {
        self.asked.lock().expect("nobody panicked holding it")
    }
}

/// What is done. Each says what it changed, once that is there to be read.
impl Kitchen {
    /// The evening begins, or begins again, with the first orders on the rail.
    pub fn begin(&self) {
        let last = {
            let mut data = self.data();
            let last = data.last;
            data.tickets.clear();
            data.dishes.clear();
            (data.orders, data.last) = (0, 0);
            for _ in 0..6 {
                data.order();
            }
            last.max(data.last)
        };
        let all = |id| [Topic::Ticket(id), Topic::Tally(id), Topic::Dish(id)];
        let stations = Station::ALL.map(Topic::Station);
        let changed = (1..=last).flat_map(all).chain(stations);
        self.topics.changed(changed.chain([Topic::Tickets]));
    }

    /// A table orders, whatever is next in [`ORDERS`], if there is room on the rail.
    pub fn order(&self) {
        let stations = {
            let mut data = self.data();
            if data.tickets.len() == RAIL {
                return;
            }
            data.order()
        };
        let stations = stations.into_iter().map(Topic::Station);
        self.topics.changed(stations.chain([Topic::Tickets]));
    }

    /// A dish goes on to another stage. Two people may press the same button, so it never goes back.
    pub fn step(&self, id: u32, stage: Stage) {
        let dish = {
            let mut data = self.data();
            let mut dishes = data.dishes.iter_mut();
            let Some(dish) = dishes.find(|dish| dish.id == id && dish.stage < stage) else {
                return;
            };
            dish.stage = stage;
            dish.clone()
        };
        let mut changed = vec![Topic::Dish(id)];
        if stage == Stage::Ready {
            changed.extend([Topic::Tally(dish.ticket), Topic::Station(dish.station)]);
        }
        self.topics.changed(changed);
    }

    /// A dish that nobody has started is not wanted after all.
    pub fn cancel(&self, id: u32) {
        let dish = {
            let mut data = self.data();
            let mut dishes = data.dishes.iter();
            let at = dishes.position(|dish| dish.id == id && dish.stage == Stage::Waiting);
            let Some(at) = at else { return };
            data.dishes.remove(at)
        };
        self.topics.changed([
            Topic::Ticket(dish.ticket),
            Topic::Tally(dish.ticket),
            Topic::Station(dish.station),
        ]);
    }

    /// A ticket goes out, if all of it is ready.
    pub fn serve(&self, id: u32) {
        {
            let mut data = self.data();
            if data.dishes_of(id).any(|dish| dish.stage < Stage::Ready) {
                return;
            }
            data.tickets.retain(|ticket| ticket.id != id);
            data.dishes.retain(|dish| dish.ticket != id);
        }
        self.topics.changed([Topic::Tickets]);
    }
}

impl Data {
    fn dishes_of(&self, ticket: u32) -> impl Iterator<Item = &Dish> {
        self.dishes.iter().filter(move |dish| dish.ticket == ticket)
    }

    fn dishes_at(&self, station: Station) -> impl Iterator<Item = &Dish> {
        let at = move |dish: &&Dish| dish.station == station && dish.stage < Stage::Ready;
        self.dishes.iter().filter(at)
    }

    /// The stations that have something to cook of the next order.
    fn order(&mut self) -> Vec<Station> {
        let (table, dishes) = ORDERS[self.orders % ORDERS.len()];
        self.orders += 1;
        let ticket = self.next();
        self.tickets.push(Ticket {
            id: ticket,
            table,
            ordered: Instant::now(),
        });
        let mut stations = Vec::new();
        for &(name, station) in dishes {
            stations.push(station);
            let id = self.next();
            self.dishes.push(Dish {
                id,
                ticket,
                table,
                name,
                station,
                stage: Stage::Waiting,
            });
        }
        stations
    }

    fn next(&mut self) -> u32 {
        self.last += 1;
        self.last
    }
}
