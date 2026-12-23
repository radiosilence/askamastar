This builds a kitchen: a screen at the pass, where tickets wait for their dishes, and one at each station that cooks them.
Whatever happens to a dish shows in every window that has it, and by the end a press costs the one query that reads it.

It starts as a single page, [`examples/pass.rs`](https://github.com/radiosilence/askamastar/blob/main/examples/pass.rs),
and ends as [`examples/kitchen`](https://github.com/radiosilence/askamastar/tree/main/examples/kitchen). The code below is
cut from the two, and both run:

```sh
cargo run --example pass
cargo run --example kitchen
```

They depend on `askamastar`, `axum`, `serde` with its `derive`, `tokio` and `futures-util`. They share `kitchen.rs`, which
has the tickets and the dishes and knows nothing of the web, and `log.rs`, which remembers what the database was asked so
that a page can list it. The database is a pretence that takes 20 ms over each query and prints it, since queries are what
this keeps count of.

# A page

An address is a struct. A page is an address with what it loads and the view that draws it:

```rust,ignore
use askamastar::{Back, Changes, Page, RouterExt, get, post, view, watch};
use axum::Router;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::response::{Redirect, Result};
use tokio::sync::watch::Sender;

use kitchen::{Dish, Kitchen, Stage, Ticket};
```

```rust,ignore
/// The open tickets, for whoever is putting them together.
#[get("/")]
struct Pass {}
```

```rust,ignore
#[view("pass.html")]
struct PassView {
    tickets: Vec<(Ticket, Vec<Dish>)>,
}

impl Page for Pass {
    type Cx = State<App>;
    type View = PassView;

    async fn load(&self, app: &State<App>) -> Result<PassView> {
        let mut tickets = Vec::new();
        for id in app.kitchen.tickets().await {
            tickets.extend(app.kitchen.ticket(id).await);
        }
        Ok(PassView { tickets })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        watch(app.changed.subscribe())
    }
}
```

`Cx` is what a page is loaded from, asked for as a handler of axum's would ask for it. `changes` is for [every
window](#every-window), below. The view is an Askama template with two calls in it, one in its `<head>` and one on its
`<body>`, which bring the behaviour of everything that follows:

```html
{{ askamastar::head() }}
```

```html
<body{{ askamastar::body() }}>
```

# Something to press

An action is an address that is posted to. What is not in its path is what its form sends:

```rust,ignore
#[post("/dishes/{id}/stage")]
struct Step {
    id: u32,
    stage: Stage,
}
```

```rust,ignore
async fn step(State(app): State<App>, back: Back, Step { id, stage }: Step) -> Redirect {
    app.kitchen.step(id, stage);
    app.changed.send_replace(());
    back.or(&Pass::at())
}
```

The form in the template is written by that address, with names that the compiler checks:

```html
<form{{ Step::at(dish.id).form() }}>
```

```html
{% when Stage::Waiting %}<button name="{{ Step::STAGE }}" value="{{ Stage::Cooking }}">Start</button>
```

The router takes a page by its type and an action by its handler, and finds the paths on them. `datastar` is the route
that the browser gets Datastar from:

```rust,ignore
Router::new()
    .page::<Pass>()
    .handle(step)
    .datastar()
    .route("/style.css", axum::routing::get(style))
    .with_state(app)
```

The answer to an action says where to go next, which is [`Back`](crate::Back) to the page that the button was on. That
works as it stands with scripts turned off. With them the form is sent in place, and the page stays where it is.

# Every window

The page's `changes` says when it is to be loaded again, which is whenever something is sent to `changed`, a
`tokio::sync::watch` channel. `step` does so once it has done what it has to:

```rust,ignore
pub(crate) struct App {
    pub(crate) kitchen: Kitchen,
    /// Sent to whenever something is done.
    changed: Sender<()>,
}
```

With the page open in two windows, a press of Start in one changes the dish in both. The page is loaded again for each of
them and compared with what that window has. One dish differs, so one dish is sent.

# What that costs

The terminal has what the database was asked for the press, once for each window:

```text
open tickets
ticket 1
ticket 4
ticket 8
ticket 11
…
```

That is everything on the page. It is the least that can be written, it is always right, and for a page that a query or
two can read there is no reason to do more. Here it is a query for each ticket whenever anybody presses anything, and with
twenty tickets the press takes 420 ms to show.

The page cannot tell that only one dish changed, but the kitchen can. It has a type for what there is to say:

```rust,ignore
/// What can change.
#[derive(Hash)]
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
```

[`Topics`](crate::Topics) of those go beside the data. Whatever is done says what it changed, once that is there to be read:

```rust,ignore
let mut changed = vec![Topic::Dish(id)];
if stage == Stage::Ready {
    changed.extend([Topic::Tally(dish.ticket), Topic::Station(dish.station)]);
}
self.topics.changed(changed);
```

# A dish by itself

What follows a topic is a [`Part`](crate::Part), which is a view that can load itself. Those of the kitchen are in `parts.rs`:

```rust,ignore
use askamastar::{Address as _, Changes, Live, Part, every, view};
use axum::http::StatusCode;
use axum::response::Result;
use tokio::time::Instant;

use super::kitchen::{Dish, Kitchen, Stage, Station, Tally, Ticket, Topic};
use super::{Cancel, Line, Serve, Step};
```

```rust,ignore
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
```

Its key says which dish it is, `load` reads that one, and `changes` is when to do so again. The template is what the page
had for a dish. It is one element, with an `id` that no other has, which is how it is found in a window:

```html
<div id="dish-{{ dish.id }}" class="{{ dish.stage }}">
```

# A ticket and what is on it

A ticket is a part with others in it. One query reads its dishes with it, so they and their tally are made from that, with
[`into_live`](crate::Part::into_live). How long it has waited [takes no reading](#what-changes-by-itself). That is made with
[`live`](crate::Part::live), as the tickets themselves are below:

```rust,ignore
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

    /// One query reads its dishes with it, so what shows those is made from that.
    async fn load(id: u32, kitchen: &Kitchen) -> Result<Self> {
        let (ticket, dishes) = kitchen.ticket(id).await.ok_or(StatusCode::NOT_FOUND)?;
        let since = ticket.ordered;
        let tally = dishes.iter().collect();
        let dishes = dishes.into_iter();
        Ok(Self {
            waited: Waited::live((id, since), kitchen).await?,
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
```

The template writes each like any other value:

```html
<ul>{% for dish in dishes %}<li>{{ dish }}</li>{% endfor %}</ul>
```

That is all there is to say about what is in what. Where each part is written is noted as the page is drawn, so when dish 2
changes it is known to be in ticket 1 on this page without either having been told, and [how it
works](crate::how_it_works) has pictures of it. A ticket follows which dishes are on it. What becomes of them they follow
themselves.

# The page itself

`pages.rs` has this page and that of a station:

```rust,ignore
use askamastar::{Address as _, Changes, Live, Page, Part as _, view};
use axum::extract::State;
use axum::response::Result;
use futures_util::future::{join_all, try_join_all};

use super::kitchen::{Kitchen, Station, Topic};
use super::parts::{DishRow, Queries, StationLink, TicketCard};
use super::{Begin, Line, Order, Pass};
```

```rust,ignore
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

    fn changes(&self, kitchen: &State<Kitchen>) -> Changes {
        kitchen.topics.follow([Topic::Tickets])
    }
}
```

[`live`](crate::Part::live) makes a part by its key. It loads the ticket, unless the window that this is for has it as it
now is. When a table orders, the page reads which tickets there are and then the new one, and the others stay as they were.
One query for them all and `into_live` would be fewer as the page opens, and would read every ticket again at each
order. [The reference](crate::reference#parts) has the two side by side.

# What every page has

Each page has the stations in its nav, with how much each has to cook. A count like that is on every page, so it would have
every page loaded again whenever anything was cooked. As a part it is loaded alone:

```rust,ignore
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
```

```rust,ignore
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
```

Those that have not changed are found where they were when the page around them is loaded, so a layout made of parts costs a
page nothing.

# What is drawn from several parts

Under each ticket is how much of it is ready, and the button to serve it once all of it is. Written into the ticket's own
template, it would go on saying what it said, because a ticket is not loaded when one of its dishes is. It is a part as
well, with a topic for when the dishes change it:

```rust,ignore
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
```

# What changes by itself

How long a ticket has waited changes without anything being done to it, so it follows the time. Its key is all that it
shows, and it has nothing to read:

```rust,ignore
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
```

It is drawn every 20 seconds and sent when it says another minute.

# The same part on another page

A station's page is the dishes it has to cook. They are the part that the tickets are made of:

```rust,ignore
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

    fn changes(&self, kitchen: &State<Kitchen>) -> Changes {
        kitchen.topics.follow([Topic::Station(self.station)])
    }
}
```

A dish that is started at the pass changes here too, and nothing was written to have it do so.

# What each press costs

<img alt="Five presses on the pass, each with the parts of the page that it loads, in red, and what it asks of the database. Start dish 2: dish 2. Cancel dish 3: pastry count and ticket 1. Ready dish 2: dish 2, grill count and tally 1. Serve ticket 1: open tickets. Take an order: open tickets, pastry count and ticket 22. Every other part is as it was." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/presses.svg">

Start asks for the dish, whether there are three tickets or three hundred, and shows 20 ms after the press. Ready asks for
three things at once and takes as long. The list beside the page of what was asked is a part too, so each of these can be
watched there. `tests/kitchen.rs` checks them all.

[How it works](crate::how_it_works) goes on from here with how a change finds its parts, how none is missed, and what is
sent. The [guide](crate::guide) is for moving an application that is wired to Datastar by hand.
