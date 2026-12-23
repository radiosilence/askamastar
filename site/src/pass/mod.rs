//! The kitchen, which everybody who has the site open shares. What it knows and what its pages are made of are the
//! example's own files, and only the addresses and what is around them are the site's.

pub mod cover;
#[path = "../../../examples/kitchen/kitchen.rs"]
pub mod kitchen;
#[path = "../../../examples/kitchen/parts.rs"]
mod parts;

use std::convert::Infallible;
use std::ops::Deref;

use askamastar::{
    Address as _, Back, Changes, Live, Page, Part as _, RouterExt as _, get, post, view,
};
use axum::Router;
use axum::extract::{FromRequestParts, Request, State};
use axum::http::Method;
use axum::http::request::Parts;
use axum::middleware::{Next, from_fn};
use axum::response::{Redirect, Result};
use futures_util::future::{join, join_all, try_join_all};
use tokio::sync::watch;

use kitchen::{Kitchen, Log, RAIL, Stage, Station, Topic};
use parts::{DishRow, Queries, StationLink, TicketCard};

/// The open tickets, with a page to themselves.
#[get("/kitchen")]
pub struct Pass {}

/// What one station has to cook.
#[get("/kitchen/{station}")]
struct Line {
    station: Station,
}

#[post("/kitchen/evening")]
pub struct Begin {}

#[post("/kitchen/tickets")]
pub struct Order {}

#[post("/kitchen/tickets/{id}/serve")]
struct Serve {
    id: u32,
}

#[post("/kitchen/dishes/{id}/stage")]
struct Step {
    id: u32,
    stage: Stage,
}

#[post("/kitchen/dishes/{id}/cancel")]
struct Cancel {
    id: u32,
}

/// The kitchen as one window has it, which is told what it asked of the database itself and not what everybody did.
pub struct Window(Kitchen);

impl FromRequestParts<Kitchen> for Window {
    type Rejection = Infallible;

    async fn from_request_parts(_: &mut Parts, kitchen: &Kitchen) -> Result<Self, Infallible> {
        let mut own = kitchen.clone();
        own.log = Log::default();
        Ok(Self(own))
    }
}

impl Deref for Window {
    type Target = Kitchen;

    fn deref(&self) -> &Kitchen {
        &self.0
    }
}

/// The tickets, the stations and what the database was asked, on whichever page they are.
pub struct Kit {
    pub tickets: Vec<Live<TicketCard>>,
    pub around: Around,
}

/// What a station's page has of them too.
pub struct Around {
    pub stations: Vec<Live<StationLink>>,
    pub queries: Live<Queries>,
}

impl Kit {
    pub async fn load(kitchen: &Kitchen) -> Result<Self> {
        let tickets = async {
            let ids = kitchen.tickets().await;
            let tickets = ids.into_iter().map(|id| TicketCard::live(id, kitchen));
            join_all(tickets).await
        };
        let (around, tickets) = Around::load(kitchen, tickets).await?;
        Ok(Self {
            // One that was served since the list was read is left out.
            tickets: tickets.into_iter().flatten().collect(),
            around,
        })
    }

    /// What a page that has it follows. The parts follow the rest.
    pub fn changes(kitchen: &Kitchen) -> Changes {
        kitchen.topics.follow([Topic::Tickets])
    }

    pub fn has_room(&self) -> bool {
        self.tickets.len() < RAIL
    }
}

impl Around {
    /// Beside the `rest` of the page, after which what was asked is all there to be read.
    async fn load<T>(kitchen: &Kitchen, rest: impl Future<Output = T>) -> Result<(Self, T)> {
        let stations = Station::ALL.map(|station| StationLink::live(station, kitchen));
        // This asks in the same order each time, where tokio's `join!` takes turns. A list in another order is another page,
        // which would be sent to a window that has just been given it.
        let (stations, rest) = join(try_join_all(stations), rest).await;
        let around = Self {
            stations: stations?,
            queries: Queries::live((), kitchen).await?,
        };
        Ok((around, rest))
    }
}

#[view("pass.html")]
pub struct PassView {
    kit: Kit,
}

impl Page for Pass {
    type Cx = Window;
    type View = PassView;

    async fn load(&self, kitchen: &Window) -> Result<PassView> {
        Ok(PassView {
            kit: Kit::load(kitchen).await?,
        })
    }

    fn changes(&self, kitchen: &Window) -> Option<Changes> {
        Some(Kit::changes(kitchen))
    }
}

#[view("line.html")]
struct LineView {
    station: Station,
    /// Each with its table.
    dishes: Vec<(usize, Live<DishRow>)>,
    around: Around,
}

impl Page for Line {
    type Cx = Window;
    type View = LineView;

    async fn load(&self, kitchen: &Window) -> Result<LineView> {
        let dishes = kitchen.dishes_at(self.station);
        let (around, dishes) = Around::load(kitchen, dishes).await?;
        let dishes = dishes.into_iter();
        Ok(LineView {
            station: self.station,
            dishes: dishes
                .map(|dish| (dish.table, DishRow { dish }.into_live(kitchen)))
                .collect(),
            around,
        })
    }

    fn changes(&self, kitchen: &Window) -> Option<Changes> {
        Some(kitchen.topics.follow([Topic::Station(self.station)]))
    }
}

async fn begin(State(kitchen): State<Kitchen>, back: Back, _: Begin) -> Redirect {
    kitchen.begin();
    back.or(&Pass::at())
}

async fn order(State(kitchen): State<Kitchen>, back: Back, _: Order) -> Redirect {
    kitchen.order();
    back.or(&Pass::at())
}

async fn serve(State(kitchen): State<Kitchen>, back: Back, Serve { id }: Serve) -> Redirect {
    kitchen.serve(id);
    back.or(&Pass::at())
}

async fn step(State(kitchen): State<Kitchen>, back: Back, Step { id, stage }: Step) -> Redirect {
    kitchen.step(id, stage);
    back.or(&Pass::at())
}

async fn cancel(State(kitchen): State<Kitchen>, back: Back, Cancel { id }: Cancel) -> Redirect {
    kitchen.cancel(id);
    back.or(&Pass::at())
}

pub fn router(pressed: watch::Sender<()>) -> Router<Kitchen> {
    let press = move |request: Request, next: Next| {
        if request.method() == Method::POST {
            pressed.send_replace(());
        }
        next.run(request)
    };
    Router::new()
        .page::<Pass>()
        .page::<Line>()
        .handle(begin)
        .handle(order)
        .handle(serve)
        .handle(step)
        .handle(cancel)
        .route_layer(from_fn(press))
}
