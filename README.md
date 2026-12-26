<img alt="A star of five pieces, one of them green." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/logo.svg">

# askamastar

A Rust library for web applications whose open pages keep themselves up to date. When something changes, only the parts
of a page that follow it are read again, and only the elements that came out different are sent, however long the page is.
It is built on [axum](https://docs.rs/axum), [Askama](https://docs.rs/askama) and [Datastar](https://data-star.dev), with
a router whose links and forms are checked as the application is compiled.

The example is a to-do list that two people share while they move house. [It is running
here](https://askamastar.radiosilence.dev/list/): open it in two windows and tick something in one. Or run your
own, in a clone of the repository:

```sh
cargo run --example todo
```

## Why

A page that somebody leaves open is out of date as soon as somebody else changes something. One way out is a second
application in the browser, with an API between the two, a cache that has to be told what is stale, and the same
things described on both sides. The other is to send HTML from the server, and then there is a handler for the page,
another for its stream, and code for each kind of change that says which piece of the page to replace. Nothing checks
that those agree.

Here a page has one function that loads what it shows and one template that draws it. A visit, a press and a change
that somebody else made all go through those two. An action says what it changed, and what to send for that is found
by comparing the new drawing with the one that the page has, so nobody writes it.

That need not cost more. When one row of ten thousand changes, 0.4 kB of a page of 2.7 MB is sent, and with each row a
part of the page the server spends 0.09 ms on it. [What it costs](#what-it-costs) has the same page wired by hand
beside it.

It does not suit everything. What a page shows is on the server, so it does nothing without a connection, and the
server keeps the last drawing of each page that is open. A text editor, a game or something to be used on a train is
better off with its state in the browser.

## How a tick travels

Nell is at the old flat, giving out the new address. Idris is at the new house, waiting for somebody to come about the
boiler. They have the same list open. Nell gets through to the doctor at the third try, and ticks it.

<picture>
<source media="(max-width: 40rem)" srcset="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/tick-narrow.svg">
<img alt="The list, Moving house, open in two windows, Nell's and Idris's. In both of them the doctor has just been ticked, in green, under Give out the new address. All the rest is as it was. Beside them, the queries for each: step 2. Sent to each: step-2." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/tick.svg">
</picture>

The box is a form, and what it posts to is a struct:

```rust,ignore
#[post("/steps/{id}/tick")]
pub struct TickStep {
    id: u32,
    done: bool,
}
```

```rust,ignore
pub async fn tick_step(
    State(db): State<Db>,
    back: Back,
    TickStep { id, done }: TickStep,
) -> Redirect {
    db.tick_step(id, done);
    back.or(&List::at())
}
```

`db.tick_step` writes the tick down, and then says what it changed:

```rust,ignore
self.topics.changed([Topic::Step(id)]);
```

A step is a part of the page. It can be read by itself, and says what it follows:

```rust,ignore
async fn load(id: u32, db: &Db) -> Result<Self> {
    let step = db.step(id).await.ok_or(StatusCode::NOT_FOUND)?;
    Ok(Self { step })
}

fn changes(id: u32, db: &Db) -> Changes {
    db.topics.follow([Topic::Step(id)])
}
```

Both windows have that step, so it is read, drawn and sent for each of them. That is one query and one element for a
window, however long the list is. (The example also shows what its database was asked, and sends that.)

## Somebody else is typing

Idris has thought of something, and is half way through writing *Measure the sofa* when Nell adds *Label the boxes*.

<picture>
<source media="(max-width: 40rem)" srcset="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/add-narrow.svg">
<img alt="The same two windows. In both of them Label the boxes is new under The kitchen, in green, and so is that 3 of 12 are done. In Idris's, Measure the so has been typed in the field below it. Beside them, the queries for each: how many are done and the list. Sent to each: progress and task-12." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/add.svg">
</picture>

A page is an address with what it loads and the Askama template that draws it. This is a section of the list, and the
form under it:

```html
<ul id="section-{{ loop.index }}">{% for task in tasks %}{{ task }}{% endfor %}</ul>
<form{{ Add::at(section).form() }}>
  <input name="{{ Add::TITLE }}" aria-label="What else: {{ section }}" placeholder="What else?"
    maxlength="{{ LONGEST }}" required>
  <button>Add</button>
</form>
```

Which tasks there are is what the page itself follows, and how many are done is a part of it, so there are two queries. The
list is drawn again and compared with what each window has. The other eleven tasks are as they were, so what is sent is the
new one and the count. What Idris has typed stays in the field.

## What is shown is in the address

By the afternoon Idris only wants to see what is left:

```rust,ignore
#[get("/")]
pub struct List {
    /// Only what is not done.
    left: bool,
    /// Only what this one does.
    pub whose: Option<Person>,
}
```

```html
<a{{ at.left(true).stay() }}>To do</a>
```

The link is written from the struct, so one that asks for what the page does not have does not compile. The address can be
sent to somebody, and loading it again shows the same.

## The price comes when it comes

The removal firm's price is on their own service, which takes two seconds to answer. The list does not wait for it. It
says that they have been asked, and the price is written down when it arrives, as a tick is:

```rust,ignore
pub fn ask(db: &Db) {
    db.set_price(Price::Asked);
    let db = db.clone();
    tokio::spawn(async move {
        sleep(ANSWER).await;
        db.set_price(Price::Pounds(420, Instant::now()));
    });
}
```

Whoever has the list open is sent it then.

There is no signal in the cellar of the new house. When Idris comes up from it his phone connects again, and is sent the
list as it is by then. A page that is open is also read whole about once a minute, which puts right whatever it was not
told of. With scripts turned off every link and every button still works, a page at a time.

At eight that evening both phones say 11 of 12. What is left is *Give the ladder back*, and the ladder went in the van.

## Using it

An address is a struct, a page is an address with what it loads and the Askama template it is drawn by, and links, forms
and handlers are checked against the struct when the application is compiled. The only script file that the browser is
sent is Datastar, a small one that puts new HTML in place of the old. What askamastar has it do is in attributes on the
`<body>`.

```toml
[dependencies]
askamastar = "0.11"
axum = "0.8"
serde = { version = "1", features = ["derive"] }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

[`sdo new`](https://github.com/radiosilence/sando#starting-a-site) writes an application to start from, a list that is shared
as below, with what it takes to run it as one binary, in containers, on
[Cloudflare Workers](https://github.com/radiosilence/sando#on-cloudflare-workers) or on
[Kubernetes](https://github.com/radiosilence/sando#on-kubernetes):

```sh
mise exec github:radiosilence/sando -- sdo new moving --template askamastar --deploy binary
cd moving
mise install
mise run dev
```

Each page is in a file that is named for its address, and `sdo` writes the router from the files, as
[TanStack Router](https://tanstack.com/router) does. A new file is a page as soon as it is saved:

```text
routes.rs               the router, written by sdo
routes/
  __root.rs             what every page has
  index.rs              /
  index/-actions.rs     what is done on the list
  index/-parts.rs       what the list is made of
  tasks/$id.rs          /tasks/{id}, and what is done there
```

The reference has [the names](https://github.com/radiosilence/askamastar/blob/main/docs/reference.md#files) that a file can
have.

The list is [`todo`](https://github.com/radiosilence/askamastar/tree/main/examples/todo), over a database that is slow on
purpose, and shows what each tick asks of it.
[`one_page`](https://github.com/radiosilence/askamastar/blob/main/examples/one_page.rs) is the same list without parts,
[`notes`](https://github.com/radiosilence/askamastar/blob/main/examples/notes.rs) a whole application in one file, and
[`downloads`](https://github.com/radiosilence/askamastar/tree/main/examples/downloads) a queue that moves by itself.

- The [tutorial](https://github.com/radiosilence/askamastar/blob/main/docs/tutorial.md) builds the list, from one page to its parts.
- [How it works](https://github.com/radiosilence/askamastar/blob/main/docs/how-it-works.md) follows a change from the tick to the screen.
- The [reference](https://github.com/radiosilence/askamastar/blob/main/docs/reference.md) has all that a page, a part and an action can
  do, and the limits.
- The [guide](https://github.com/radiosilence/askamastar/blob/main/docs/guide.md) is for an application that is wired to Datastar by hand,
  and sets the two side by side.
- [docs.rs](https://docs.rs/askamastar) has every type.

## What it costs

A change to a list of ten thousand rows, 2.7 MB of page, on one core of an M1 Pro. *By hand* is the same page wired to
Datastar without askamastar, sending either the whole list or the row:

| | sent | server |
|---|--:|--:|
| One row changed, by hand, the list | 2.7 MB | 2.4 ms |
| One row changed, by hand, the row | 0.3 kB | under 0.01 ms |
| One row changed | 0.4 kB | 5.6 ms |
| One row changed, each a part | 0.4 kB | 0.09 ms |

Measured at v0.3.1 with `cargo bench`, without a database, whose queries are most of what parts save. The
[reference](https://github.com/radiosilence/askamastar/blob/main/docs/reference.md#what-it-costs) has the rest, a first load among them.

## Licence

MIT or Apache-2.0, at your option.
