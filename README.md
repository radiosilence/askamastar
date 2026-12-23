<img alt="A star of five slips of paper, one of them red." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/logo.svg">

# askamastar

<img alt="askamastar, a letter on each of ten kitchen tickets that hang from a steel rail. One of them is printed in red." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/cover.svg">

A typed router for server-rendered applications on [axum](https://docs.rs/axum), [Askama](https://docs.rs/askama) and
[Datastar](https://data-star.dev). A page that somebody has open is sent what changes on it, when it changes.

Pauline had worked the pass for eleven years. It is the counter where plates wait until a ticket is complete. The room was
on the other side of a door, and by six the window in the door had steamed over, so what she knew of a table was what was
on its ticket.

## 19:42

The printer went. Table nine, a ribeye and an apple tart, wanted together. It was the first of the evening. She tore it
off, read it out once from top to bottom, and hung it at the left of the rail. The grill said yes, and the pastry said
yes.

<picture>
<source media="(max-width: 40rem)" srcset="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/table-nine-1-narrow.svg">
<img alt="An empty rail with one ticket on it, all in red: table 9, a ribeye and an apple tart, 0 of 2 ready. Under it the grill has the ribeye on its list and the pastry the tart, and beside them is a spike with nothing on it. In the margin, asked: grill count, open tickets, pastry count and ticket 1. Sent: station-grill, station-pastry and tickets." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/table-nine-1.svg">
</picture>

The punched paper in each picture has what the page asked its database, and what the window that it is open in was sent. A
page has an address, which is a struct, and a way to read what is at it:

```rust,ignore
/// The open tickets, for whoever is putting them together.
#[get("/")]
struct Pass {}
```

```rust,ignore
async fn load(&self, app: &State<App>) -> Result<PassView> {
    let mut tickets = Vec::new();
    for id in app.kitchen.tickets().await {
        tickets.extend(app.kitchen.ticket(id).await);
    }
    Ok(PassView { tickets })
}
```

`PassView` is a template. Whoever asks, the page is read and drawn this one way: for a browser that loads it, for a link
that is pressed, and for a window that was open already when table nine ordered.

## 19:46

By then there were five more beside it. The grill put the ribeye on and called it, and Pauline marked it on the ticket.
The grill had the same dish on a list of their own, and marked it there. The fryer and the larder had nothing for nine
and did not look up.

<picture>
<source media="(max-width: 40rem)" srcset="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/table-nine-2-narrow.svg">
<img alt="Six tickets on the rail. On table nine's, and on the grill's list, the word cooking is in red under the ribeye. All the rest is in black. In the margin, asked: dish 2. Sent: dish-2." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/table-nine-2.svg">
</picture>

A dish is a part of the page. It has its own way to be read, and says what it listens for:

```rust,ignore
async fn load(id: u32, kitchen: &Kitchen) -> Result<Self> {
    let dish = kitchen.dish(id).await.ok_or(StatusCode::NOT_FOUND)?;
    Ok(Self { dish })
}

fn changes(id: u32, kitchen: &Kitchen) -> Changes {
    kitchen.topics.follow([Topic::Dish(id)])
}
```

When dish 2 is called, each window that has it reads that dish, draws it and is sent it. The rest of the rail is not read
out again, however long the rail is.

## 19:51

Every minute or so Pauline read the rail from left to right, whether anybody had called or not, because sooner or later
somebody forgets to. If a call came while she was reading a ticket, she began that ticket again. The printer had died on
her twice in the eleven years, and both nights they had gone on in pencil.

A waiter came to the pass. Table nine did not want the tart after all. The pastry had not started it. Pauline put a line through it
and said so, and the pastry said yes.

<picture>
<source media="(max-width: 40rem)" srcset="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/table-nine-3-narrow.svg">
<img alt="The same rail. The apple tart is struck out in red on table nine's ticket and on the pastry's list, and the ticket says 0 of 1 ready. In the margin, asked: pastry count and ticket 1. Sent: station-pastry and ticket-1." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/table-nine-3.svg">
</picture>

A ticket is a part with others in it:

```html
<article id="ticket-{{ ticket.id }}">
  <h2>Table {{ ticket.table }} {{ waited }}</h2>
  <ul>{% for dish in dishes %}<li>{{ dish }}</li>{% endfor %}</ul>
  {{ tally }}
</article>
```

That is the only place that says a dish is on it. The tart is off the ticket once it is no longer written there.

An open page is read whole about once a minute, when its connection is renewed, so whatever it was not told of is put
right by then. A part that changes while it is being read is read again. Every link has an address and every form an action, so with
scripts turned off all of this still works, a page at a time.

## 19:55

The ribeye was ready. The grill called it once and slid it across. Pauline turned the plate, wiped the edge of it and
looked at the ticket. One of one.

<picture>
<source media="(max-width: 40rem)" srcset="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/table-nine-4-narrow.svg">
<img alt="The same rail. Table nine's ticket has only the ribeye, and under it, in red, ready, and 1 of 1 ready. It is struck out on the grill's list. In the margin, asked: dish 2, grill count and tally 1. Sent: dish-2, station-grill and tally-1." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/table-nine-4.svg">
</picture>

Whatever changes something calls it, once it is done:

```rust,ignore
let mut changed = vec![Topic::Dish(id)];
if stage == Stage::Ready {
    changed.extend([Topic::Tally(dish.ticket), Topic::Station(dish.station)]);
}
self.topics.changed(changed);
```

The dish, the tally under it and the number that the grill has on are three parts of the page. They are read at the same
time and sent together.

## 19:56

One plate went out. Pauline took the ticket down and put it on the spike. The other five hung where they were.

<picture>
<source media="(max-width: 40rem)" srcset="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/table-nine-5-narrow.svg">
<img alt="The same rail. Where table nine's ticket hung there is only its shape, in red. The ticket is on the spike. The other five have not moved. In the margin, asked: open tickets. Sent: no ticket-1." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/table-nine-5.svg">
</picture>

A button is a form, and what it posts to is a struct as well:

```rust,ignore
#[post("/tickets/{id}/serve")]
struct Serve {
    id: u32,
}
```

```rust,ignore
async fn serve(State(kitchen): State<Kitchen>, back: Back, Serve { id }: Serve) -> Redirect {
    kitchen.serve(id);
    back.or(&Pass::at())
}
```

The list of open tickets is read again. The five still on it have not changed, so they are neither read nor drawn, and
the window is told to take down the first.

## 20:09

The printer went. Table nine, one apple tart.

She tore it off, read it out once from top to bottom, and hung it at the right of the rail. The pastry said yes.

<picture>
<source media="(max-width: 40rem)" srcset="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/table-nine-6-narrow.svg">
<img alt="The same rail, empty where the first ticket hung. At the other end is a new one in red: table 9, an apple tart, 0 of 1 ready. The old one is still on the spike. In the margin, asked: open tickets, pastry count and ticket 22. Sent: station-pastry and ticket-22." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/table-nine-6.svg">
</picture>

---

## Using it

askamastar is a router for axum. An address is a struct, a page is an address with what it loads and the Askama template
it is drawn by, and links, forms and handlers are checked against the struct when the application is compiled. The browser
is sent HTML and Datastar, and no other script.

```toml
[dependencies]
askamastar = "0.2"
axum = "0.8"
serde = { version = "1", features = ["derive"] }
```

The kitchen is [an example](https://github.com/radiosilence/askamastar/tree/main/examples/kitchen), over a database that is
slow on purpose, and lists what each press asks of it. [One is open](https://askamastar.radiosilence.dev/kitchen) to
whoever comes by. For one of your own, in two windows:

```sh
cargo run --example kitchen
```

[`pass`](https://github.com/radiosilence/askamastar/blob/main/examples/pass.rs) is its first page without parts,
[`notes`](https://github.com/radiosilence/askamastar/blob/main/examples/notes.rs) a whole application in one file, and
[`downloads`](https://github.com/radiosilence/askamastar/tree/main/examples/downloads) a queue that moves by itself.

- The [tutorial](https://github.com/radiosilence/askamastar/blob/main/docs/tutorial.md) builds the kitchen, from one page to its parts.
- [How it works](https://github.com/radiosilence/askamastar/blob/main/docs/how-it-works.md) follows a change from the press to the screen.
- The [reference](https://github.com/radiosilence/askamastar/blob/main/docs/reference.md) has all that a page, a part and an action can
  do, and the limits.
- The [guide](https://github.com/radiosilence/askamastar/blob/main/docs/guide.md) is for an application that is wired to Datastar by hand,
  and sets the two side by side.
- [docs.rs](https://docs.rs/askamastar) has every type.

## What it costs

A change to a list of ten thousand rows, 2.7 MB of page, on one core of an M1 Pro:

| | sent | server |
|---|--:|--:|
| One row changed, by hand, the list | 2.7 MB | 2.4 ms |
| One row changed, by hand, the row | 0.3 kB | under 0.01 ms |
| One row changed | 0.4 kB | 5.5 ms |
| One row changed, each a part | 0.4 kB | 0.09 ms |

Measured at 91600a4 with `cargo bench`, without a database, whose queries are most of what parts save. The
[reference](https://github.com/radiosilence/askamastar/blob/main/docs/reference.md#what-it-costs) has the rest, a first load among them.

## Licence

MIT or Apache-2.0, at your option.
