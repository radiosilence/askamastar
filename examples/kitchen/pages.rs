//! The two pages, and what both have around them.

use askamastar::{Address as _, Changes, Live, Page, Part as _, view};
use axum::extract::State;
use axum::response::Result;
use futures_util::future::{join_all, try_join_all};

use super::kitchen::{Kitchen, Station, Topic};
use super::parts::{DishRow, Queries, StationLink, TicketCard};
use super::{Begin, Line, Order, Pass};

pub struct Layout {
    stations: Vec<Live<StationLink>>,
    queries: Live<Queries>,
}

impl Layout {
    async fn of(kitchen: &Kitchen) -> Result<Self> {
        let stations = Station::ALL.map(|station| StationLink::live(station, kitchen));
        Ok(Self {
            stations: try_join_all(stations).await?,
            queries: Queries::live((), kitchen).await?,
        })
    }
}

#[view("kitchen/pass.html")]
pub struct PassView {
    layout: Layout,
    tickets: Vec<Live<TicketCard>>,
}

impl Page for Pass {
    type Cx = State<Kitchen>;
    type View = PassView;

    async fn load(&self, kitchen: &State<Kitchen>) -> Result<PassView> {
        let tickets = async {
            let ids = kitchen.tickets().await;
            let tickets = ids.into_iter().map(|id| TicketCard::live(id, kitchen));
            join_all(tickets).await
        };
        let (layout, tickets) = tokio::join!(Layout::of(kitchen), tickets);
        Ok(PassView {
            layout: layout?,
            // One that was served since the list was read is left out.
            tickets: tickets.into_iter().flatten().collect(),
        })
    }

    fn changes(&self, kitchen: &State<Kitchen>) -> Option<Changes> {
        Some(kitchen.topics.follow([Topic::Tickets]))
    }
}

#[view("kitchen/line.html")]
pub struct LineView {
    layout: Layout,
    station: Station,
    /// Each with its table.
    dishes: Vec<(usize, Live<DishRow>)>,
}

impl Page for Line {
    type Cx = State<Kitchen>;
    type View = LineView;

    async fn load(&self, kitchen: &State<Kitchen>) -> Result<LineView> {
        let (layout, dishes) = tokio::join!(Layout::of(kitchen), kitchen.dishes_at(self.station));
        let dishes = dishes.into_iter();
        Ok(LineView {
            layout: layout?,
            station: self.station,
            dishes: dishes
                .map(|dish| (dish.table, DishRow { dish }.into_live(kitchen)))
                .collect(),
        })
    }

    fn changes(&self, kitchen: &State<Kitchen>) -> Option<Changes> {
        Some(kitchen.topics.follow([Topic::Station(self.station)]))
    }
}
