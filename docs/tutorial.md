This builds a to-do list that a household shares while it moves house. Whatever one of them ticks shows wherever the list
is open, and by the end a tick costs the one query that reads what was ticked. [It is running
here](https://askamastar.radiosilence.dev/list/), to be opened in two windows.

It starts as a single page,
[`examples/one_page.rs`](https://github.com/radiosilence/askamastar/blob/main/examples/one_page.rs), and ends as
[`examples/todo`](https://github.com/radiosilence/askamastar/tree/main/examples/todo). The code below is cut from the two,
and both run in a clone of the repository:

```sh
cargo run --example one_page
cargo run --example todo
```

They depend on `askamastar`, `axum`, `serde` with its `derive`, and `tokio`. They share four files that know nothing of the
web: `list.rs` says what a task is, `start.rs` what is on the list to begin with, `db.rs` keeps it, and `log.rs` remembers
what the database was asked, so that a page can show it. The database is a pretence that takes 20 ms over each query and
prints it, since queries are what this keeps count of.

# A page

An address is a struct. A page is an address with what it loads and the view that draws it:

```rust,ignore
use askamastar::{Address as _, Back, Changes, Page, RouterExt, get, post, view, watch};
use axum::Router;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::response::{Redirect, Result};
use tokio::sync::watch::Sender;

use db::Db;
use list::{Count, Section, Task};
```

```rust,ignore
/// The list.
#[get("/")]
struct List {}
```

```rust,ignore
#[view("one_page.html")]
struct ListView {
    count: Count,
    tasks: Vec<Task>,
}

impl Page for List {
    type Cx = State<App>;
    type View = ListView;

    async fn load(&self, app: &State<App>) -> Result<ListView> {
        // All of them, done or not and whoever does them.
        let tasks = app.db.list(false, None).await;
        let count = Count::of(&tasks);
        Ok(ListView { count, tasks })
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
#[post("/steps/{id}/tick")]
struct TickStep {
    id: u32,
    done: bool,
}
```

```rust,ignore
async fn tick_step(
    State(app): State<App>,
    back: Back,
    TickStep { id, done }: TickStep,
) -> Redirect {
    app.db.tick_step(id, done);
    app.changed.send_replace(());
    back.or(&List::at())
}
```

The form in the template is written by that address, with names that the compiler checks. The box is a button that says
which way it is ticked, so two people who press it at once do not undo each other:

```html
<form{{ TickStep::at(step.id).form() }}>
  <button
    role="checkbox"
    aria-checked="{{ step.done }}"
    name="{{ TickStep::DONE }}"
    value="{{ !step.done }}"
  >{{ step.title }}</button>
</form>
```

The router takes a page by its type and an action by its handler, and finds the paths on them. `datastar` is the route
that the browser gets Datastar from:

```rust,ignore
Router::new()
    .page::<List>()
    .handle(tick)
    .handle(tick_step)
    .datastar()
    .route("/style.css", axum::routing::get(style))
    .with_state(app)
```

The answer to an action says where to go next, which is [`Back`](crate::Back) to the page that the button was on. That
works as it stands with scripts turned off. With them the form is sent in place, and the page stays where it is. An action
that will not do what it is asked has two ways to say so, which [the reference](crate::reference#actions) sets side by side.

# Every window

The page's `changes` says when it is to be loaded again, which is whenever something is sent to `changed`, a
`tokio::sync::watch` channel. `tick_step` does so once it has done what it has to:

```rust,ignore
pub(crate) struct App {
    pub(crate) db: Db,
    /// Sent to whenever something is done.
    changed: Sender<()>,
}
```

With the page open in two windows, a tick in one is a tick in both. The page is loaded again for each of them and compared
with what that window has. One step differs, so one step is sent, which is found by its `id`:

```html
<li id="step-{{ step.id }}">
```

Whatever changes by itself needs one that nothing else on the page has. Without it, what is sent is the nearest element
around it that has one, or the page.

# What that costs

The terminal has what the database was asked for the tick, once for each window:

```text
the list
the list
```

One query reads the whole list. It is the least that can be written, it is always right, and for a list of eleven tasks
there is no reason to do more. It also reads, draws and compares all of it for one step, and whatever else is put on the
page is read again with it: how much is done, what the removal firm asks for, who is signed in. Each of those is read at
every tick, in every window, and the slowest of them is how long a tick takes to show.

The page cannot tell that only one step changed, but whatever ticked it can. There is a type for what there is to say:

```rust,ignore
/// What can change.
#[derive(Hash)]
pub enum Topic {
    /// Which tasks there are.
    List,
    /// Which of them are done, and out of how many.
    Done,
    /// Who does which.
    Whose,
    /// What a task says, and which steps it has.
    Task(u32),
    Step(u32),
    Price,
}
```

[`Topics`](crate::Topics) of those go beside the data:

```rust,ignore
#[derive(Clone, Default)]
pub struct Db {
    data: Arc<Mutex<Data>>,
    pub topics: Topics<Topic>,
    pub log: Log,
}
```

Whatever is done says what it changed, once that is there to be read:

```rust,ignore
/// Ticks a task, or takes the tick away. Two people may press the same box, so it is said which.
pub fn tick(&self, id: u32, done: bool) {
    self.change(id, |task| task.done = done);
    self.topics.changed([Topic::Task(id), Topic::Done]);
}
```

# A file for each page

All of this is in one file so far. From here on the list is made of parts, and a task has a page of its own, so each page
has a file, in the folder `routes`. The file is named for the page's address, and what begins with a `-` is no page:

```text
main.rs
db.rs, firm.rs, list.rs, log.rs, start.rs
routes.rs               the router, written by sdo
routes/
  __root.rs             what every page has
  index.rs              /
  index/-actions.rs     what is done on the list
  index/-parts.rs       what the list is made of
  tasks/$id.rs          /tasks/{id}, and what is done there
```

[`sdo`](https://github.com/radiosilence/sando) writes `routes.rs` from the others, so nobody adds a page to a router by hand.
That of the list says what every address is answered by:

```rust,ignore
pub fn router() -> ::axum::Router<__root::Context> {
    ::axum::Router::new()
        .page::<index::List>()               // GET  /
        .handle(index::_actions::ask_price)  // POST /price
        .handle(index::_actions::add)        // POST /sections/{section}/tasks
        .handle(index::_actions::tick_step)  // POST /steps/{id}/tick
        .page::<tasks::id::Details>()        // GET  /tasks/{id}
        .handle(tasks::id::edit)             // POST /tasks/{id}
        .handle(tasks::id::remove)           // POST /tasks/{id}/remove
        .handle(tasks::id::add_step)         // POST /tasks/{id}/steps
        .handle(tasks::id::tick)             // POST /tasks/{id}/tick
}
```

An application that [`sdo new`](https://github.com/radiosilence/sando#starting-a-site) writes is laid out so from the start,
and has the router written whenever a file changes while `sdo dev` runs. [The reference](crate::reference#files) has the names
that a file can have.

# A step by itself

What follows a topic is a [`Part`](crate::Part), which is a view that can load itself. Those of the list are in
`routes/index/-parts.rs`:

```rust,ignore
use std::time::Duration;

use askamastar::{Address as _, Changes, Live, Part, every, view};
use axum::http::StatusCode;
use axum::response::Result;
use tokio::time::Instant;

use super::_actions::{AskPrice, TickStep};
use crate::db::{Db, Topic};
use crate::list::{Price, Step, Task};
use crate::routes::tasks::id::{Details, Tick};
```

```rust,ignore
/// A step, in the list and on the page of its task.
#[view("todo/index/step.html")]
pub struct StepRow {
    step: Step,
}
```

```rust,ignore
impl Part for StepRow {
    type Key = u32;
    type Cx = Db;

    fn key(&self) -> u32 {
        self.step.id
    }

    async fn load(id: u32, db: &Db) -> Result<Self> {
        let step = db.step(id).await.ok_or(StatusCode::NOT_FOUND)?;
        Ok(Self { step })
    }

    fn changes(id: u32, db: &Db) -> Changes {
        db.topics.follow([Topic::Step(id)])
    }
}
```

Its key says which step it is, `load` reads that one, and `changes` is when to do so again. The template is what the page
had for a step, the one element with its `id`. A part is given what the page hands to it, so its `Cx` is the database, where
a page's is asked for as axum would and comes in a `State`.

# A task and its steps

A task is a part with others in it:

```rust,ignore
/// A task on the list, and its steps.
#[view("todo/index/task.html")]
pub struct TaskRow {
    task: Task,
    steps: Vec<Live<StepRow>>,
}
```

The query for a task reads its steps with it, so they are made from that, with [`into_live`](crate::Part::into_live):

```rust,ignore
impl StepRow {
    /// A task is read with its steps, so they are made from that.
    pub fn all_of(task: &Task, db: &Db) -> Vec<Live<Self>> {
        let steps = task.steps.iter().cloned();
        steps.map(|step| Self { step }.into_live(db)).collect()
    }
}
```

```rust,ignore
impl TaskRow {
    pub fn of(task: Task, db: &Db) -> Self {
        let steps = StepRow::all_of(&task, db);
        Self { task, steps }
    }
}
```

```rust,ignore
impl Part for TaskRow {
    type Key = u32;
    type Cx = Db;

    fn key(&self) -> u32 {
        self.task.id
    }

    async fn load(id: u32, db: &Db) -> Result<Self> {
        let task = db.task(id).await.ok_or(StatusCode::NOT_FOUND)?;
        Ok(Self::of(task, db))
    }

    fn changes(id: u32, db: &Db) -> Changes {
        db.topics.follow([Topic::Task(id)])
    }
}
```

The template writes each like any other value:

```html
<ul>{% for step in steps %}{{ step }}{% endfor %}</ul>
```

Nothing else says that a step is in a task. Where each part is written is noted as the page is drawn, which [how it
works](crate::how_it_works) has pictures of. A task follows what it says and which steps it has. Whether a step is ticked is
for the step to follow.

# The page itself

The page is in `routes/index.rs`:

```rust,ignore
use askamastar::{Address as _, Changes, Live, Page, Part as _, get, view};
use axum::extract::State;
use axum::response::Result;

use super::_actions::Add;
use super::_parts::{Quote, TaskRow};
use crate::db::{Db, Topic};
use crate::list::{Person, Section};
use crate::routes::__root::{LONGEST, Layout};
```

What is on the list depends on its address:

```rust,ignore
/// The list, or what of it is asked for.
#[get("/")]
pub struct List {
    /// Only what is not done.
    left: bool,
    /// Only what this one does.
    pub whose: Option<Person>,
}
```

```rust,ignore
impl Page for List {
    type Cx = State<Db>;
    type View = ListView;

    async fn load(&self, db: &State<Db>) -> Result<ListView> {
        let (layout, quote, tasks) = tokio::join!(
            Layout::of(db),
            Quote::live((), db),
            db.list(self.left, self.whose),
        );
        let rows_in = |section| {
            let tasks = tasks.iter().filter(|task| task.section == section);
            let rows = tasks.map(|task| TaskRow::of(task.clone(), db).into_live(db));
            (section, rows.collect())
        };
        Ok(ListView {
            layout: layout?,
            at: self.clone(),
            quote: quote?,
            sections: Section::ALL.map(rows_in),
        })
    }

    /// A list of what is left changes as a task is done, and one person's as a task is given to somebody.
    fn changes(&self, db: &State<Db>) -> Changes {
        let left = self.left.then_some(Topic::Done);
        let whose = self.whose.map(|_| Topic::Whose);
        let topics = [Topic::List].into_iter().chain(left).chain(whose);
        db.topics.follow(topics)
    }
}
```

One query reads the tasks, so they are made with `into_live`. The page is loaded again when a task is added or taken off,
and a tick on a task is not for the page unless it shows only what is left. [The reference](crate::reference#parts) has
what a list costs made this way and with [`live`](crate::Part::live), which is for what a part reads for itself.

# What every page has

Each page says how much is done. As part of the page it would have every page loaded again whenever a task was ticked. As
a part it is loaded alone, and it is in `routes/__root.rs` with whatever else every page has:

```rust,ignore
/// How much is done, on every page.
#[view("todo/__root/progress.html")]
pub struct Progress {
    count: Count,
}

impl Part for Progress {
    type Key = ();
    type Cx = Db;

    fn key(&self) {}

    async fn load((): (), db: &Db) -> Result<Self> {
        let count = db.count().await;
        Ok(Self { count })
    }

    fn changes((): (), db: &Db) -> Changes {
        db.topics.follow([Topic::Done])
    }
}
```

It says out of how many as well, so adding a task changes it, and not the list alone:

```rust,ignore
/// What is added to one person's list is theirs.
pub async fn add(State(db): State<Db>, back: Back, form: Add) -> Result<Redirect, Refusal> {
    let whose = back.at::<List>().and_then(|list| list.whose);
    db.add(form.section, title(&form.title)?, whose);
    Ok(back.or(&List::at()))
}
```

`db.add` tells of both once the task is there:

```rust,ignore
self.topics.changed([Topic::List, Topic::Done]);
```

Without `Topic::Done` every window would have the new task under a count that is one short, until its page was next loaded
whole. A topic is told of by whatever changes what it stands for, and not by what the action is called.

There is one `Progress`, so its key is `()`. The layout makes it with [`live`](crate::Part::live), by its key:

```rust,ignore
pub struct Layout {
    pub progress: Live<Progress>,
    pub queries: Live<Queries>,
}

impl Layout {
    pub async fn of(db: &Db) -> Result<Self> {
        let (progress, queries) = tokio::join!(Progress::live((), db), Queries::live((), db));
        Ok(Self {
            progress: progress?,
            queries: queries?,
        })
    }
}
```

Each page has one in its view, as `ListView` has above, and its template begins with `{% extends "todo/__root/layout.html" %}`,
which writes `{{ layout.progress }}` at the head of the page.

`live` loads a part unless the window that it is for has it as it now is. When only the page around it is loaded again,
while somebody has it open, it is found where it was and nothing is asked for it. A page that is being opened asks for all
of its parts.

# What takes its time

The removal firm says what the move costs, and takes two seconds to. Nothing on the page can wait for that, so what is asked
of them is not asked in a `load`. It is asked beside it, and written down when it comes:

```rust,ignore
/// Asks for a price, and writes it down when it comes.
pub fn ask(db: &Db) {
    db.set_price(Price::Asked);
    let db = db.clone();
    tokio::spawn(async move {
        sleep(ANSWER).await;
        db.set_price(Price::Pounds(420, Instant::now()));
    });
}
```

`set_price` tells of `Topic::Price`, and a part follows it. It says that they have been asked until there is a price to
show:

```rust,ignore
async fn load((): (), db: &Db) -> Result<Self> {
    let price = db.price().await;
    let ago = match price {
        Price::Pounds(_, since) => Some(Ago::live(since, db).await?),
        Price::Unknown | Price::Asked => None,
    };
    Ok(Self { price, ago })
}
```

# What changes by itself

How long ago the firm said so changes without anything being done to it, so it follows the time. Its key is when that was,
and what it loads is how many minutes have passed. The clock is read there and not in the template, since what a view shows
is what it was loaded with:

```rust,ignore
impl Part for Ago {
    type Key = Instant;
    type Cx = Db;

    fn key(&self) -> Instant {
        self.since
    }

    async fn load(since: Instant, _: &Db) -> Result<Self> {
        let minutes = since.elapsed().as_secs() / 60;
        Ok(Self { since, minutes })
    }

    fn changes(_: Instant, _: &Db) -> Changes {
        every(Duration::from_secs(20))
    }
}
```

It is drawn every 20 seconds and sent when it says another minute.

# The same part on another page

A task has a page of its own, in `routes/tasks/$id.rs`, where it is renamed and given to somebody. Its steps are the part
that the list has:

```rust,ignore
impl Page for Details {
    type Cx = State<Db>;
    type View = DetailsView;

    async fn load(&self, db: &State<Db>) -> Result<DetailsView> {
        let (layout, task) = tokio::join!(Layout::of(db), db.task(self.id));
        let layout = layout?;
        let Some(task) = task else {
            return Err(instead(StatusCode::NOT_FOUND, Gone { layout }).into());
        };
        let steps = StepRow::all_of(&task, db);
        Ok(DetailsView {
            layout,
            task,
            steps,
        })
    }

    fn changes(&self, db: &State<Db>) -> Changes {
        db.topics.follow([Topic::Task(self.id)])
    }
}
```

A step that is ticked on the list changes here too, and nothing was written to have it do so. A task that somebody takes off
the list while its page is open is loaded again and is not there, so that window is shown `Gone`
[instead](crate::instead()).

# What each press costs

<img alt="Five things done to the list, each with the parts of the page that it loads, in green, and what it asks of the database. Tick step 2: step 2. Tick task 7: how many are done and task 7. Rename task 7: task 7. Add a task: how many are done and the list. Ask for a price: the price. Every other part is as it was." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/presses.svg">

A step asks for the step, whether there are eleven tasks or a thousand, and shows 20 ms after the press. A task asks for two
things at once and takes as long. What was asked is listed on the page, in a part as well, so each of these can be
watched there. That part is sent with each, and is left out here. `tests/todo.rs` checks them all, and [the reference](crate::reference#testing) says how a page that is open is
tested.

[How it works](crate::how_it_works) goes on from here with how a change finds its parts, how none is missed, and what is
sent. The [guide](crate::guide) is for moving an application that is wired to Datastar by hand.
