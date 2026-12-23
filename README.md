# askamastar

A typed router for server-rendered applications on [axum](https://docs.rs/axum), [Askama](https://docs.rs/askama) and
[Datastar](https://data-star.dev).

A page's address is a struct. Its fields are the path's parameters and the search, so what a page shows is kept in one
place, the address, and handlers, links and forms are all checked against it when the application is compiled. The
server draws a page one way, and that drawing answers a browser loading the address, a link followed in place, and an
open page whose data has changed. The browser is sent HTML and Datastar, and no other script.

```toml
[dependencies]
askamastar = "0.2"
axum = "0.8"
serde = { version = "1", features = ["derive"] }
```

## Why

Datastar on its own leaves an application to keep several things in step: the route and every address written to it, the
page and the stream that updates it, and what a change touched with what is drawn again. Nothing checks that they agree.
Here is a page of an artist's albums, searched, paged and live, with a button that stars one.

By hand, with axum, Askama and `askama_datastar`:

```rust,ignore
#[derive(Clone, Deserialize)]
struct Search {
    #[serde(default)]
    q: String,
    #[serde(default = "first")]
    page: u32,
}

fn first() -> u32 {
    1
}

#[derive(Template)]
#[template(path = "albums.html", blocks = ["list"])]
struct AlbumsPage {
    artist: String,
    search: Search,
    albums: Vec<Album>,
}

async fn albums(
    State(app): State<App>,
    Path(artist): Path<String>,
    Query(search): Query<Search>,
) -> impl IntoResponse {
    Html::render(&AlbumsPage::load(&app, artist, search).await)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn albums_stream(
    State(app): State<App>,
    Path(artist): Path<String>,
    Query(search): Query<Search>,
) -> impl IntoResponse {
    let changes = WatchStream::from_changes(app.changed.subscribe());
    stream(paced(changes, Pace::default()).filter_map(move |()| {
        let (app, artist, search) = (app.clone(), artist.clone(), search.clone());
        async move {
            let page = AlbumsPage::load(&app, artist, search).await;
            Some(Html::render(&page.as_list()).ok()?.patch())
        }
    }))
}

async fn star(State(app): State<App>, Path(id): Path<u32>) -> StatusCode {
    app.star(id).await;
    StatusCode::NO_CONTENT
}

Router::new()
    .route("/artists/{artist}", get(albums))
    .route("/artists/{artist}/stream", get(albums_stream))
    .route("/albums/{id}/star", post(star))
```

```html
<ul id="albums" data-init="@get('/artists/{{ artist|urlencode_strict }}/stream?q={{ search.q|urlencode_strict }}&page={{ search.page }}')">
  {% for album in albums %}
  <li>{{ album.title }} <button data-on:click="@post('/albums/{{ album.id }}/star')">★ {{ album.stars }}</button></li>
  {% endfor %}
</ul>
<a href="/artists/{{ artist|urlencode_strict }}?q={{ search.q|urlencode_strict }}&page={{ search.page + 1 }}">More</a>
```

With askamastar:

```rust,ignore
#[get("/artists/{artist}")]
struct Albums {
    artist: String,
    q: String,
    #[default(1)]
    page: u32,
}

#[post("/albums/{id}/star")]
struct Star {
    id: u32,
}

#[view("albums.html")]
struct AlbumsView {
    at: Albums,
    albums: Vec<Album>,
}

impl Page for Albums {
    type Cx = State<App>;
    type View = AlbumsView;

    async fn load(&self, app: &State<App>) -> axum::response::Result<AlbumsView> {
        let albums = app.albums(&self.artist, &self.q, self.page).await;
        Ok(AlbumsView { at: self.clone(), albums })
    }

    fn changes(&self, app: &State<App>) -> Option<Changes> {
        Some(watch(app.changed.subscribe()))
    }
}

async fn star(State(app): State<App>, back: Back, Star { id }: Star) -> Back {
    app.star(id).await;
    back
}

Router::new().page::<Albums>().handle(star).datastar()
```

```html
<ul id="albums">
  {% for album in albums %}
  <li id="album-{{ album.id }}">{{ album.title }}
    <form{{ Star::at(album.id).form() }}><button>★ {{ album.stars }}</button></form></li>
  {% endfor %}
</ul>
<a{{ at.page(at.page + 1).link() }}>More</a>
```

There is no stream to write and no address in the template. The rest of the difference is in what happens next:

| | By hand | askamastar |
|---|---|---|
| The action's path or a field of the search is renamed | It compiles, and the buttons and links lead nowhere | The links and forms follow, or it does not compile |
| `?page=x` | 400 | The first page |
| One album of twenty is starred | The list is sent, 5.3 kB | Its `<li>` is sent, 0.3 kB |
| Something else on the page comes to depend on the stars | It is stale until somebody adds it to the stream | It is sent |
| "More" is pressed | The browser loads a page | The page changes in place, and Back works |
| The connection drops and a change is missed | The page is stale until the next change | It is sent the current page when it reconnects |
| Datastar has not loaded, or scripts are off | The button does nothing | It posts, and leads back to the page |
| Another site posts to `/albums/3/star` | It is starred | 403 |

Each on the left can be put right by hand, in every page and every action. Here they are how a page works, and an
application grows by adding addresses and pages without another way to update one.

[séanced](https://github.com/radiosilence/seanced), a Soulseek client, was moved to it from the arrangement on the left.
Its eleven stream modules went, and 88 hand-written routes became 8. The
[guide](https://github.com/radiosilence/askamastar/blob/main/docs/guide.md) sets its code beside the same written here,
for somebody moving an application of their own. For somebody starting one, the
[tutorial](https://github.com/radiosilence/askamastar/blob/main/docs/tutorial.md) begins with a single page and ends with
several that share their parts, each of which is read, drawn and sent by itself.

What it asks for in return is server time and a larger first load, both measured under
[What it costs](#what-it-costs), and that a row which changes has an `id`. For a page with one region to update and
nothing to navigate, `askama_datastar` by itself is less.

## Addresses

```rust
use askamastar::{Address, get};

#[get("/artists/{artist}")]
struct Albums {
    artist: String,
    q: String,
    #[default(1)]
    page: u32,
}

let albums = Albums::at("Burial");
assert_eq!(albums.to_string(), "/artists/Burial");
assert_eq!(albums.q("true love").page(2).to_string(), "/artists/Burial?q=true+love&page=2");
```

`at` takes the path's parameters, and each field of the search has a method giving the address with that field changed.
A field at its default is left out of the address. One that does not parse is its default, and the others stand; a path
parameter that does not parse is a 404.

In a template, `link` writes a link's attributes and `form` a search form's:

```html
<a{{ at.page(at.page + 1).link() }}>More</a>

<form{{ at.live_form() }}>
  <input type="search" name="{{ Albums::Q }}" value="{{ at.q }}">
</form>
```

A link that changes part of the page being read, such as a tab or a row that opens, is written with `stay`, and one at
the end of a list that leads to more of it with `more`:

```html
<a{{ at.sort(Sort::Year).stay() }}>By year</a>

{% if more %}<a{{ at.shown(at.shown + 50).more() }}>More</a>{% endif %}
```

Both leave the page scrolled where it is, with what was typed in its forms, but for a `live_form`, which shows what the
address searches for. Back undoes a `stay`. A `more` is followed by itself as it comes near the window and takes the place
of the address in the history, so Back leaves the list; one that fails, or leads to another path, waits to be pressed, and
none is followed while a form waits for its answer.

Any other link or search form on the page is followed in place as well, so a component that writes its own `<a href>`
needs nothing added. One with a `target`, a `download`, a fragment or `rel="external"` is the browser's.

`live_form` also searches as its fields change. A link has `aria-current` when it leads to the page it is on, or to one
that page is inside.

## Pages

A page is an address, what it loads, and the view it draws.

```rust,ignore
#[view("albums.html")]
struct AlbumsView {
    at: Albums,
    albums: Vec<Album>,
}

impl Page for Albums {
    type Cx = State<App>;
    type View = AlbumsView;

    async fn load(&self, app: &State<App>) -> axum::response::Result<AlbumsView> {
        let albums = app.albums(&self.artist, &self.q, self.page).await?;
        Ok(AlbumsView { at: self.clone(), albums })
    }

    fn changes(&self, app: &State<App>) -> Option<Changes> {
        Some(watch(app.changed.subscribe()))
    }
}
```

`Cx` is any axum extractor, so a page that needs somebody signed in takes the application's own. Pages share a layout by
Askama's `{% extends %}`. The layout loads Datastar in its `<head>` and turns the behaviour on at its `<body>`:

```html
<head>{{ askamastar::head() }}</head>
<body{{ askamastar::body() }}>{% block main %}{% endblock %}</body>
```

`load` can fail with a status, a redirect or the application's own error. For something that is not there it can fail
with a page to draw instead, in the same layout and at the same address:

```rust,ignore
let Some(album) = app.album(self.id).await else {
    return Err(instead(StatusCode::NOT_FOUND, Missing { layout }).into());
};
```

A link that leads there shows that page in place, and an open page whose album is deleted ends on it.

A part of a page that has a template of its own is a view as well. Written in another, it is markup:

```rust,ignore
#[view("album-card.html")]
struct Card {
    album: Album,
    stars: u32,
}
```

```html
<ul id="albums">{% for card in cards %}{{ card }}{% endfor %}</ul>
```

A handler can answer with one, for a part that is loaded once the page is up, and it takes the place of the element with
its `id`.

A page with `changes` is live. It is loaded again at each change, four times a second at most, and the open page is sent
what differs. The two drawings are compared as trees, on the server, by the elements that have an `id`:

```html
<ul id="albums">
  {% for album in albums %}<li id="album-{{ album.id }}">{{ album.title }}</li>{% endfor %}
</ul>
```

One album renamed sends that `<li>`, one added is put in its place, and one removed is taken out, however long the list.
A change to something with no `id` sends the nearest element around it that has one, or the page. Nothing says what on a
page depends on what, so there is nothing to keep in step with the template.

A page that was asleep or offline says which version it has when it reconnects, and is sent the current one if that has
moved on.

Whatever is sent, the page is made what the server drew. What only the browser knows, such as an open `<dialog>`, what
was read into it, or a message a script raised, goes in an element that is kept:

```html
<div{{ askamastar::keep("sheets") }}><dialog id="add">…</dialog></div>
```

`sheets` becomes its `id`. It is left alone until the address changes, other than by a search being typed, a `stay` or a
`more` on the same path. It is not compared, so the time goes in one too, and what is drawn from the address does not. A
patch to something inside it still applies.

A page that reconnects after a change is sent whole, so a part whose rows or open state only the browser knows is lost
then if it is not kept, even where no update has touched it before.

After an action that sets a cookie, such as signing in or out, the browser loads the page the answer leads to, from its
top. Nothing typed, opened or kept on the page it was sent from is left. A session layer around the router sets its
cookie too late for askamastar to see, so an action there answers with `afresh`:

```rust,ignore
async fn sign_out(session: Session, SignOut {}: SignOut) -> impl IntoResponse {
    session.clear().await;
    askamastar::afresh(Redirect::to("/"))
}
```

## Parts

A live page reads all that it shows at each change. Where that is too much, what changes by itself is made a part, which is
a view that can load itself:

```rust,ignore
impl Part for Card {
    type Key = u32;
    type Cx = App;

    fn key(&self) -> u32 {
        self.album.id
    }

    async fn load(id: u32, app: &App) -> axum::response::Result<Self> {
        let (album, stars) = app.album(id).await.ok_or(StatusCode::NOT_FOUND)?;
        Ok(Self { album, stars })
    }

    fn changes(id: u32, app: &App) -> Changes {
        app.topics.follow([Topic::Album(id)])
    }
}
```

The page makes its cards parts from what it has read, and the template writes them as before, `{{ card }}`:

```rust,ignore
let albums = app.albums(&self.artist, &self.q, self.page).await;
let cards = albums.into_iter().map(|(album, stars)| Card { album, stars }.into_live(app));
Ok(AlbumsView { at: self.clone(), cards: cards.collect() })
```

`topics` is a `Topics<Topic>` beside the data, with a type of the application's own for what there is to say. Whatever
stars an album says that it did:

```rust,ignore
app.topics.changed([Topic::Album(id)]);
```

Each open page that has that album loads the one, draws its card and sends it, wherever on the page it is. The page itself
follows what decides which albums there are.

A part can have parts in it. What is inside what is found as the page is drawn, from where each is written, and is declared
nowhere:

<img alt="A page of a kitchen's tickets as nested bars. The page is the widest. In it are four stations and three tickets, and in the first ticket are how long it has waited, two dishes and a tally, each with the topic it follows. Below is the page's markup as one line of text, where dish 2 is a stretch of it, and new markup for that dish takes the stretch's place." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/tree.svg">

`into_live` is for what has been read already, as by one query for a whole list. A part that reads for itself is made with
`Card::live(id, app).await?`, and when what is around it is loaded, it is neither loaded nor drawn unless it has changed.
That suits what is slow to read, and what every page has, such as a count in the layout.

A part follows the time with `every(Duration::from_secs(20))`, a `tokio::sync::watch` channel with `watch`, and any stream
with `into`.

## Actions

```rust,ignore
#[post("/albums/{id}/rename")]
struct Rename {
    id: u32,
    title: String,
}

async fn rename(State(app): State<App>, Rename { id, title }: Rename) -> Result<Redirect> {
    app.rename(id, &title).await?;
    Ok(Album::at(id).redirect())
}
```

```html
<form{{ Rename::at(album.id).form() }}><input name="{{ Rename::TITLE }}" value="{{ album.title }}"></form>
```

The answer to an action is a redirect to the page that shows what it did, or off the site, as to somewhere that takes a
payment. A POST from another site is refused.

An action that several pages have a button for leaves the person on the one they were on, with whatever they had searched
for:

```rust,ignore
async fn star(State(app): State<App>, back: Back, Star { id }: Star) -> Back {
    app.star(id).await;
    back
}
```

A browser that does not say which page that was is answered with a 204 and stays on it, and `back.or(&Albums::at("Burial"))`
leads to another page in that case.

`back.at::<Album>()` is that page as an address, if it is an `Album`: an action that deletes one asks whether it is the
one being shown, and leads somewhere else if so.

A form is `aria-busy` while it is being answered, and so is the `<body>` while a page is on its way, so a stylesheet can
show it:

```css
[aria-busy="true"] { opacity: 0.6 }
form[data-failed]::after { content: "That did not work. Try again." }
form[data-failed]:not([data-failed=""])::after { content: attr(data-failed) }
```

An action that did something no page shows says so with its answer:

```rust,ignore
async fn ban(State(app): State<App>, back: Back, Ban { user }: Ban) -> Result<(Said, Back), AppError> {
    app.ban(&user).await?;
    Ok((askamastar::said(format!("Banned {user}")), back))
}
```

The words come in a `datastar-fetch` event of the type `datastar-said`, once the page the answer leads to is shown. Those
of an action that failed come in one of the type `error`, so what shows the one can show the other:

```html
<output data-on:datastar-fetch="evt.detail.type == 'datastar-said' && (el.textContent = evt.detail.argsRaw.text)"></output>
```

They are kept nowhere, so they are lost where the browser loads the page itself, as it does after a redirect that sets a
cookie or leads off the site and without scripts, and on somebody who is on their way to another page when the answer
comes. They are never the only place that says something that matters.

## The router

```rust,ignore
let app = Router::new()
    .page::<Albums>()
    .page::<Album>()
    .handle(rename)
    .datastar()
    .with_state(app);
```

`handle` reads the route off the handler's own arguments, so a path is written once. These are methods on axum's
`Router`, and any other route, layer or service goes beside them.

## How it works

A page is loaded and drawn one way, whatever asked for it:

<img alt="A browser asking for an address, a link that is followed and a change to what the page shows all lead to load, which reads what the page shows, and then to the view, which draws it. The first is answered with the page, the second with the page in place of the one shown, and the third with the elements that changed." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/one-drawing.svg">

A change finds the parts that follow it in the windows that are open, and those are all that is loaded, drawn, compared and
sent:

<img alt="A window on the pass posts that dish 2 is cooking. The server writes that to the database and says that the topic Dish(2) changed. An index has the pages and the parts that it is for: two windows, one on the pass and one on the grill. For each, the server reads dish 2, draws it and compares it with what is on the page, and sends the one element." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/round.svg">

[How it works](https://github.com/radiosilence/askamastar/blob/main/docs/how-it-works.md) has the rest, with a figure for
each: how it is known what is inside what, what each kind of change loads, how none is missed, and how what to send is
decided.

## Examples

- [`notes`](https://github.com/radiosilence/askamastar/blob/main/examples/notes.rs) is a whole application in one file:
  a searched and sorted list, a page for each note, and two actions.
- [`downloads`](https://github.com/radiosilence/askamastar/tree/main/examples/downloads) is a queue that moves by itself:
  progress on every page, questions answered from a list, a form that explains what is wrong with it, and a prompt before
  something is removed.
- [`kitchen`](https://github.com/radiosilence/askamastar/tree/main/examples/kitchen) is made of parts, over a database that
  is slow on purpose. It lists what each press asked of it beside the page.
  [`pass`](https://github.com/radiosilence/askamastar/blob/main/examples/pass.rs) is its first page without them.

```sh
cargo run --example kitchen
```

## Editors

[askama-analyzer](https://github.com/radiosilence/askama-analyzer) reads `#[view]`, so a template has completion, hover,
definitions and renames for the view's fields and the methods of an address, and a mistake is marked where it is written
instead of on the struct. `askama-analyzer check` reports the same in CI.

## What it costs

`cargo bench` draws the list of the `downloads` example, with nine on it and two of them moving, beside the same
page wired to Datastar by hand. On one core of an M1 Pro:

| | sent | gzipped | server |
|---|--:|--:|--:|
| Load, by hand | 3.6 kB | 1.0 kB | 6 µs |
| Load | 13.7 kB | 4.2 kB | 15 µs |
| Update, by hand, all of `<main>` | 4.9 kB | 0.9 kB | 11 µs |
| Update, by hand, only the section that can change | 1.1 kB | 0.3 kB | 4 µs |
| Update | 1.1 kB | 0.4 kB | 17 µs |

And a change to a list of ten thousand rows, 2.7 MB of page:

| | sent | server |
|---|--:|--:|
| One row changed, by hand, the list | 2.7 MB | 2.4 ms |
| One row changed, by hand, the row | 0.3 kB | under 0.01 ms |
| One row changed | 0.4 kB | 5.5 ms |
| One row changed, each a part | 0.4 kB | 0.08 ms |
| A row added, by hand, the list | 2.7 MB | 2.4 ms |
| A row added | 0.5 kB | 5.9 ms |
| A row added, each a part | 0.5 kB | 7.3 ms |

In Chrome, one of those rows is changed 16 ms after the click that asked for it, and one is added in 22 ms, most of it
the browser laying ten thousand rows out again. A thousand changed at once are sent as the list and take 170 ms.

An update is about the size of the smallest that could be written by hand, without anybody working out what a change
touches. It costs the server more to find, because the whole page is drawn to be sure that nothing else on it moved: of
the 5.5 ms, 4 are drawing ten thousand rows. A row that is a part is all that is drawn, and what is left of its 0.08 ms
goes on moving the text after it. None of these has a database, whose queries are most of what parts save. The markup a load has over the page by hand is the `<body>`'s attributes,
the same on every page. An action that leads to another page takes two requests, its own and one for that page. One
that leads to the live page it is on takes one, and the page's stream shows what it did.

## Without scripts

Links are links and forms are forms, so an application works before Datastar has loaded, and without it. A live form
needs a button to be sent by, which can go in a `<noscript>`.

## Limits

- An application at a path of a site is served with `under("/music")`, and not with axum's `nest`, so that its addresses lead there.
- A search form's address holds what its fields say. Any other part of the search that should be kept is an
  `<input type="hidden">`.
- What is typed in a form stays there while the page changes around it, unless the form comes to post something else: when
  its action, a hidden field or a button's value differs, it is taken for another row's and is as the server wrote it. A hidden field
  that differs at every drawing, such as the time, would empty it each time.
- An action that answers with an error leaves the page as it is, and marks its form with `data-failed`, which holds what
  the handler said if that was plain text of up to 4 kB. A form with several mistakes to explain redirects to a page
  that explains them, with what was typed in its address.
- A link or a redirect to something that is not a page, such as a file, or that leads back to the page shown, is asked
  for twice: by the page, which reads its headers and no more, and then by the browser. A link that should be asked for
  once, such as one that signs somebody in, has `rel="external"`.
- A page is told from a file by its `askamastar-page` header. Without it, as behind a proxy or a layer that takes it out,
  every link loads its page whole, and a live form searches only when it is submitted.
- The pages before this one in a tab's history are the browser's, which may show one as it was left, even after somebody
  has signed out. A page with something private on it sends `Cache-Control: no-store`, and a field for something private
  has `autocomplete="off"`.
- An action leads off the site with a 303, as `Redirect::to` answers. A 307 or a 308 posts the form again, which a script
  cannot do to another site unless that site allows it. Datastar follows one itself and acts on whatever answers, so its
  address has to be one the application chose, never one it was given.
- What somebody has opened on the page, such as a `<details>`, is not in its address, so an update closes it unless the
  element has `data-preserve-attr="open"`.
- A path parameter is one whole segment, and there is no `{*rest}`.
- Templates are read from `templates/`, and `askama.toml` is not.
- Datastar evaluates its attributes, so a Content Security Policy needs `'unsafe-eval'`. `askama_datastar::Csp` writes
  one.
- `None` and an empty list are written as nothing, so an `Option` or a `Vec` in a search cannot have another default.
- A search has no field called `link`, `stay`, `more`, `form`, `live_form` or `redirect`, which are methods of every address.
- What is inside an `<svg>`, a `<math>`, a `<pre>` or a `<template>` is not sent alone, and neither is an element whose
  end tag is left out or whose `id` is anything but ASCII letters, digits and `-_.:`. What is around it is.
- A list whose items change places is sent whole.
- `Cx` is read when a page opens, and again when an action's answer sets a cookie. What else can change while the page is
  open, such as a session kept on the server, is read in `load`.
- A server keeps the last drawing of each open page that is live, and an entry for each part of it. Ten thousand rows are
  about 4 MB for each viewer, or 8 MB with each row a part.
- A part is loaded by itself on a page of the router. In a handler's answer it is a view and no more, until the page around
  it is next loaded.
- Behind a proxy, `Host` has to be passed on unchanged: where a browser does not send `Sec-Fetch-Site`, as on plain HTTP,
  it is what a POST's `Origin` is compared with.
- Uploads are not read: a handler for `multipart/form-data` is an ordinary axum route.

## Related crates

[`askama_datastar`](https://docs.rs/askama_datastar) is the layer below, for an application that wants Datastar's events
and streams with a structure of its own. `axum-extra`'s `TypedPath` types the path alone, for any axum application.

## Licence

MIT or Apache-2.0, at your option.
