//! What the pages are made of. Each part says how to load itself and what it follows; what is inside what is where the
//! templates write them.

use std::time::Duration;

use askamastar::{Address as _, Changes, Live, Part, every, view};
use axum::http::StatusCode;
use axum::response::Result;
use tokio::time::Instant;

use super::kitchen::{Dish, Kitchen, Stage, Station, Tally, Ticket, Topic};
use super::{Cancel, Line, Serve, Step};

/// A station and how much it has on, in the nav of every page.
#[view("kitchen/station.html")]
pub struct StationLink {
    station: Station,
    on: usize,
}

impl Part for StationLink {
    type Key = Station;
    type Cx = Kitchen;

    fn key(&self) -> Station {
        self.station
    }

    async fn load(station: Station, kitchen: &Kitchen) -> Result<Self> {
        let on = kitchen.count_at(station).await;
        Ok(Self { station, on })
    }

    fn changes(station: Station, kitchen: &Kitchen) -> Changes {
        kitchen.topics.follow([Topic::Station(station)])
    }
}

/// A ticket on the pass, and its dishes.
#[view("kitchen/ticket.html")]
pub struct TicketCard {
    ticket: Ticket,
    waited: Live<Waited>,
    dishes: Vec<Live<DishRow>>,
    tally: Live<TallyLine>,
}

impl Part for TicketCard {
    type Key = u32;
    type Cx = Kitchen;

    fn key(&self) -> u32 {
        self.ticket.id
    }

    /// One query reads all that is on it, so the parts inside it are made from that.
    async fn load(id: u32, kitchen: &Kitchen) -> Result<Self> {
        let (ticket, dishes) = kitchen.ticket(id).await.ok_or(StatusCode::NOT_FOUND)?;
        let since = ticket.ordered;
        let tally = dishes.iter().collect();
        let dishes = dishes.into_iter();
        Ok(Self {
            waited: Waited { ticket: id, since }.into_live(kitchen),
            tally: TallyLine { ticket: id, tally }.into_live(kitchen),
            dishes: dishes
                .map(|dish| DishRow { dish }.into_live(kitchen))
                .collect(),
            ticket,
        })
    }

    fn changes(id: u32, kitchen: &Kitchen) -> Changes {
        kitchen.topics.follow([Topic::Ticket(id)])
    }
}

/// A dish and what can be done with it, on its ticket and at its station.
#[view("kitchen/dish.html")]
pub struct DishRow {
    pub dish: Dish,
}

impl Part for DishRow {
    type Key = u32;
    type Cx = Kitchen;

    fn key(&self) -> u32 {
        self.dish.id
    }

    async fn load(id: u32, kitchen: &Kitchen) -> Result<Self> {
        let dish = kitchen.dish(id).await.ok_or(StatusCode::NOT_FOUND)?;
        Ok(Self { dish })
    }

    fn changes(id: u32, kitchen: &Kitchen) -> Changes {
        kitchen.topics.follow([Topic::Dish(id)])
    }
}

/// How much of a ticket is ready, and the button to serve it once all of it is.
#[view("kitchen/tally.html")]
pub struct TallyLine {
    ticket: u32,
    tally: Tally,
}

impl Part for TallyLine {
    type Key = u32;
    type Cx = Kitchen;

    fn key(&self) -> u32 {
        self.ticket
    }

    async fn load(ticket: u32, kitchen: &Kitchen) -> Result<Self> {
        let tally = kitchen.tally(ticket).await;
        Ok(Self { ticket, tally })
    }

    fn changes(ticket: u32, kitchen: &Kitchen) -> Changes {
        kitchen.topics.follow([Topic::Tally(ticket)])
    }
}

/// How long ago a ticket was ordered. Its key is all that it shows, so there is nothing to read.
#[view("kitchen/waited.html")]
pub struct Waited {
    ticket: u32,
    since: Instant,
}

impl Waited {
    fn minutes(&self) -> u64 {
        self.since.elapsed().as_secs() / 60
    }
}

impl Part for Waited {
    type Key = (u32, Instant);
    type Cx = Kitchen;

    fn key(&self) -> (u32, Instant) {
        (self.ticket, self.since)
    }

    async fn load((ticket, since): (u32, Instant), _: &Kitchen) -> Result<Self> {
        Ok(Self { ticket, since })
    }

    fn changes(_: (u32, Instant), _: &Kitchen) -> Changes {
        every(Duration::from_secs(20))
    }
}

/// The last things that the database was asked, for you to see what a press costs.
#[view("kitchen/queries.html")]
pub struct Queries {
    count: usize,
    last: Vec<String>,
}

impl Part for Queries {
    type Key = ();
    type Cx = Kitchen;

    fn key(&self) {}

    async fn load((): (), kitchen: &Kitchen) -> Result<Self> {
        let queries = kitchen.queries();
        Ok(Self {
            count: queries.len(),
            last: queries.into_iter().rev().take(16).collect(),
        })
    }

    fn changes((): (), kitchen: &Kitchen) -> Changes {
        kitchen.topics.follow([Topic::Queries])
    }
}
