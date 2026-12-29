All that an address, a page, a part and an action can do, and where the limits are. The [tutorial](crate::tutorial) is the
place to begin, and [how it works](crate::how_it_works) says why a page is sent what it is. The code is cut from
[`examples/albums`](https://github.com/radiosilence/askamastar/tree/main/examples/albums), which runs:

```sh
cargo run --example albums
```

A page's address is a struct. Its fields are the path's parameters and the search, so what a page shows is kept in one
place, the address, and handlers, links and forms are all checked against it when the application is compiled. The
server draws a page one way, and that drawing answers a browser loading the address, a link followed in place, and an
open page whose data has changed. The browser is sent HTML and Datastar, and no other script.

# Addresses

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

A field is in the path if the path names it: `artist` is `{artist}`. Every other field of a `get` is in the query, and of a
`post` in the form. The macro matches the names as it compiles, so a `{parameter}` that is not a field is an error.

`at` takes the path's parameters, and each field of the search has a method giving the address with that field changed.
A field at its default is left out of the address. One that does not parse is its default, and the others stand; a path
parameter that does not parse is a 404.

A parameter is one segment of the path. The last can be all that is left of it, as `{*path}` in `/files/{*path}`: its
field is `path`, and a `/` in what it holds is one in the address.

Fields that several addresses have, such as what each list can be searched for, are written once, in a struct under
[`#[group]`](crate::group), and each address has a field of that type which says `#[group]` as well. It is set as any
other is, `at.filter(at.filter.q("moss"))`, and the address is what it would be with the fields one by one.

`None` and an empty list are written as nothing. An `Option<String>` reads `?q=` as `Some("")`.

An `Option` is set with `Some(value)`, by value or by reference, and cleared with a `None` that has its type:
`at.near(None::<u32>)`. A bare `None` does not compile, with "type annotations needed": in a template `Some(id)` is
often a `Some` of a reference, so a method takes both an `Option<u32>` and an `Option<&u32>`, and `None` could be either.

In a template, `link` writes a link's attributes and `form` a search form's:

```html
<a{{ at.page(at.page + 1).link() }}>More</a>
```

```html
<form{{ at.live_form() }}>
  <input type="search" name="{{ Albums::Q }}" value="{{ at.q }}">
</form>
```

A link that changes part of the page being read, such as a tab or a row that opens, is written with `stay`, and one at
the end of a list that leads to more of it with `more`:

```html
<a id="by-year"{{ at.sort(Sort::Year).stay() }}>By year</a>
```

```html
{% if more %}<a id="more"{{ at.shown(at.shown + 50).more() }}>More</a>{% endif %}
```

Both leave the page scrolled where it is, with what was typed in its forms, but for a `live_form`, which shows what the
address searches for. Back undoes a `stay`. A `more` is followed by itself as it comes near the window and takes the place
of the address in the history, so Back leaves the list; one that fails, or leads to another path, waits to be pressed, and
none is followed while a form waits for its answer.

Where that link has an `id`, and so has each row, a step is sent as the rows that are new and what else is not as it
was, so it costs the browser about as much at the end of a long list as at the start. Whatever else says how much is
shown takes an `id` as well, as do the links above, whose addresses have it too. A link to the start of the list, as in
a menu, differs by its `aria-current` once more is shown, so without an `id` the first step is sent whole and those
after it are not. The server loads the page that the browser has once more for that, beside the longer one, to compare
the two. Nothing is kept for it, and the page need not be live. All of the longer one is sent if that page has changed
since, on the server or by what an action did to it in the browser, or if what differs takes more than elements with an
`id`, which is logged at `debug`. Without an `id` on the link all of it is sent each time, and the page is loaded once.

Where the whole of a long list belongs on the page, `more` would have somebody scroll for what is coming anyway, and all
of it at once stops the page for as long as the browser takes to lay it out. `rest` has the page open with the first of
it, and the others come by themselves, a piece at a time:

```html
{% let is_rest = false %}
{% for piece in first %}<ul class="piece">{% for album in piece %}<li>{% include "albums/titles/title.html" %}</li>{% endfor %}</ul>{% endfor %}
<div{{ askamastar::rest("rest") }}>
  {% let is_rest = true %}
  {% for piece in others %}<ul class="piece">{% for album in piece %}<li>{% include "albums/titles/title.html" %}</li>{% endfor %}</ul>{% endfor %}
</div>
{% if !at.whole && total > Titles::FIRST %}
  <a{{ at.whole(true).rest("rest", version) }} data-list="{{ at.open(vec![]) }}">All {{ total }}</a>
{% endif %}
```

```rust,ignore
let shown = if self.whole {
    usize::MAX
} else {
    Titles::FIRST
};
let (titles, total, version) = app.titles(shown).await;
let mut pieces = titles.chunks(Titles::PIECE).map(<[_]>::to_vec);
let first = pieces.by_ref().take(3).collect();
let others = pieces.collect();
```

The link leads to the same page with all of it, which is what somebody without scripts gets. With them it is asked for
once the page is shown, and what is in the element with that `id` is put in this page's. A press is heard between two
pieces, and gives up what is on its way for the page that it leads to. Going back has the list as it was left, at the same
place, and goes on with it.

- `version` is another whenever the list is, also by an action that answers with one item of it. The list is asked for
  again then, and only the pieces that the page does not have are sent. It covers all that the list is ordered or narrowed
  by and that the address does not say, or going back has the first of one list and the rest of another. The plays belong
  in the version of what was played lately. A random order without a seed is another each time the page is loaded, so the
  page redirects to its own address with one.
- A piece is an element by itself with `content-visibility: auto`, which has the browser pass over it while it is out of
  sight, and with about its own height in `contain-intrinsic-block-size`. A page that is loaded again is scrolled by
  those heights. Two dozen items each is a good size, and in a grid the columns have to divide it. Its end tag has to be written.
- The link is `hidden` once all of it is there. It has `aria-busy` until then, and `data-failed` if it does not come. A press
  asks again then, and the page does so by itself when it comes back into sight or is connected again. Where the answer
  led elsewhere, as to sign in, or was a refusal, the press goes to the page of the link.
- An item is known by its `id`. One that moves to another piece, or between those and the first of the list, is the element
  that it was, with its focus and what is ticked and typed in it. Without an `id` it is as the server draws it.
- What an action puts among the pieces is taken out as the list is next asked for, which has it where it belongs.
- `data-list` is for a page on which something in the list opens, or that has another reason for links that stay. The list
  stays with it for as long as that says the same, and nobody loses their place in it. Without it, such a link has all of
  the rest sent again. It has everything that the list is ordered and narrowed by, and nothing that may differ while the
  list is the same. That is the address without what is open, and without how much is shown of a list that has `more`.
- The rest of a list with `data-list` is asked for beside a visit that such a link or form makes, so what opens in it is
  there after one round trip. That is a second request, for which the server loads the page once more, and it goes with
  every such visit to the same path with another search: a tab, a filter or another order as well as a row that opens.
  Where `data-list` is another one then, or the link to all of the list has another path than the page, it brings
  nothing, and the rest is asked for once the page is there. A page with two such lists makes one request for each. A
  list that changes between the two is loaded whole twice.

What is open is in the address, so that Back closes it. A link in each row to the page with that row open as well would be
another in every row once one has opened, and all of the list would be sent again for that. A button is the same whatever
is open, and its form, which is not in the list, has the others:

```html
<form id="opens"{{ at.form() }} data-visit="stay">
  {% for id in at.open %}<input type="hidden" name="{{ Titles::OPEN }}" value="{{ id }}">{% endfor %}
</form>
```

```html
<button{% if is_rest %} type="button" data-press="submit"{% endif %} form="opens" name="{{ Titles::OPEN }}" value="{{ album.id }}">{{ album.title }}</button>
{% if self.is_open(album) %}{{ album.artist }}, {{ album.year }} <a{{ self.without(album).stay() }}>Close</a>{% endif %}
```

`open` is a `Vec`, and `without` is `at.whole(false)` with the others in it, since the rest is drawn at the address of all
of it. Only a row that is open has a link that depends on which are. The form may say the same row twice. The page answers
that as it is, since a redirect to a tidier address forgets the pages to go back to. Where only one row is open at a
time, a link does: it is the same whatever is open.

As a submit is put in the page, Chrome goes over all the fields of its form, so each piece takes longer the more of the
list is there. With 7,000 rows that came to 0.8 s here, and to 3.6 s in an application. A `type="button"` costs nothing of
the kind, and `data-press="submit"` has the `<body>` make it a submit while it is pressed, with the mouse or a key.
Without scripts it does nothing, so the rows that the page opens with have ordinary buttons. A `type="button"` that does
not say so sends nothing, whatever its `form`.

It is for rows, and not for the only button of a form. While it is not pressed the form has no such submit, so Enter in a
field does not press it, and `requestSubmit` refuses it.

A row in the rest opens once that has come, which is after the page. What was pressed is `aria-busy` until then.

Without scripts, only a row that is among the first can be opened or closed. The page with a row open has the first of the
list, as every page but the one with all of it.

Any other link or search form on the page is followed in place as well, so a component that writes its own `<a href>`
needs nothing added. One with a `target`, a `download`, a fragment or `rel="external"` is the browser's.

`live_form` also searches as its fields change. A link has `aria-current` when it leads to the page it is on, or to one
that page is inside.

## Search forms and links

- A search form's address holds what its fields say. Any other part of the search that should be kept is an `<input
  type="hidden">`.
- A link or a redirect to something that is not a page, such as a file, or that leads back to the page shown, is asked
  for twice: by the page, which reads its headers and no more, and then by the browser, since a script cannot hand it
  what it was answered with. A link that should be asked for once, such as one that signs somebody in, has
  `rel="external"`.

## A new version of the application

A page that is open while the application is deployed has the scripts of the old version, and is sent the markup of the
new one. Where a link, a form, an action or going back leads to a page with another version of a script in its `<head>`,
the browser loads that page whole, once. The version is the `v` in the query of the address, as in `/app.js?v=3aab60d6`,
a query that is a value alone, or a hash in the name, as in `/app.3aab60d6.js` or `/app-DkWb3xzA.js`. Nothing is done for
a script whose address stays the same, or for one that only some pages have.

An event comes first, of the type `datastar-outdated`. An application that has something going on, such as music, calls its
`preventDefault` to have the page in place, and the event comes again at the next visit. The page that is left takes what
is kept with it, so what is said of it is in a signal, which the next page shows too:

```html
<output
  data-signals:newer__ifmissing="''"
  data-text="$newer"
  data-on:datastar-fetch="evt.detail.type == 'datastar-outdated' && !document.querySelector('audio').paused
    && (evt.preventDefault(), $newer = 'There is a new version. Load the page again to have it.')"
></output>
```

Nothing is loaded whole for a change to an open page, a search that is typed or a link that stays, so what was typed is
not lost. What an action said is lost where the page that it leads to
is loaded whole.

## Going back

Going back to one of the last eight pages shows it as it was left, before the server is asked, and what has changed
since is then changed on it. Attributes named by `data-preserve-attr` stay as they were left. An element that is
[kept](crate::keep()) is shown as the server first drew it, with what its fields said, unless that may be private: a
password, a one-time code, something of a payment card, or whatever has `autocomplete="off"`, on the field or on its
form. [`keep`](crate::keep()) says which other fields are as they were drawn. The server's own element takes its place
with the answer, unless somebody is in it or has typed there by then. In the rest of a list that is only where the
server has something else for it. The `style` of `<html>` is that of the page being left until the answer comes, so one
that differs from page to page goes on the `<body>`. The pages are forgotten where the browser loads a page whole, as
after signing out with `afresh`, and by a visit that is redirected. `Cache-Control: no-store` does not forget them, so
signing out is an action, or a link with `rel="external"`.

The pages before those in a tab's history are the browser's, which may show one as it was left, even after somebody
has signed out. A page with something private on it sends `Cache-Control: no-store`, and a field for something private
has `autocomplete="off"`.

# Pages

A page is an address, what it loads, and the view it draws.

```rust,ignore
#[view("albums/artists/$artist/page.html")]
pub struct AlbumsView {
    at: Albums,
    albums: Vec<Record>,
}

impl Page for Albums {
    type Cx = State<App>;
    type View = AlbumsView;

    async fn load(&self, app: &State<App>) -> Result<AlbumsView> {
        let albums = app.albums(&self.artist, &self.q, self.page).await;
        let at = self.clone();
        Ok(AlbumsView { at, albums })
    }

    fn changes(&self, app: &State<App>) -> Changes {
        watch(app.changed.subscribe())
    }
}
```

`Cx` is any axum extractor, so a page that needs somebody signed in takes the application's own. Pages share a layout by
Askama's `{% extends %}`. The layout loads Datastar in its `<head>` and turns the behaviour on at its `<body>`:

```html
  {{ askamastar::head() }}
</head>
<body{{ askamastar::body() }}>
```

`load` can fail with a status, a redirect or the application's own error. For something that is not there it can fail
with a page to draw instead, in the same layout and at the same address:

```rust,ignore
let Some(album) = app.album(self.id).await else {
    return Err(instead(StatusCode::NOT_FOUND, Missing { id: self.id }).into());
};
```

A link that leads there shows that page in place, and an open page whose album is deleted ends on it.

An address that no route has, and one whose path cannot be read, such as `/albums/abc` where the `id` is a number, are
answered by the handler that is given to `nowhere`. What it answers with `instead` is a page in the same way:

```rust,ignore
pub async fn lost() -> impl IntoResponse {
    instead(StatusCode::NOT_FOUND, Lost {})
}
```

A part of a page that has a template of its own is a view as well. Written in another, it is markup:

```rust,ignore
#[view("albums/index/card.html")]
pub struct Card {
    album: Record,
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
  {% for album in albums %}
    <li id="album-{{ album.id }}">{{ album.title }}
      <form{{ Star::at(album.id).form() }}><button>★ {{ album.stars }}</button></form></li>
  {% endfor %}
</ul>
```

One album renamed sends that `<li>`, one added is put in its place, and one removed is taken out, however long the list.
Those that change places are moved by name and not sent, where there is only space between the items, as few of them as
can be. Each is the element that it was, with what is typed and open in it, and its focus where the browser has
[`moveBefore`](https://developer.mozilla.org/en-US/docs/Web/API/Element/moveBefore).
A change to something with no `id` sends the nearest element around it that has one, or the page. Nothing says what on a
page depends on what, so there is nothing to keep in step with the template.

A page that was asleep or offline says which version it has when it reconnects, and is sent the current one if that has
moved on.

Whatever is sent, the page is made what the server drew. What only the browser knows, such as an open `<dialog>`, what
was read into it, or a message a script raised, goes in an element that is kept:

```html
<div{{ askamastar::keep("sheets") }}><dialog id="about">Nothing here outlives the process.</dialog></div>
```

`sheets` becomes its `id`. It is left alone until the address changes, other than by a search being typed, a `stay` or a
`more` on the same path. It is not compared, so the time goes in one too, and what is drawn from the address does not. A
patch to something inside it still applies.

A page whose tab was hidden, whose connection was lost or whose server restarted is sent whole if anything on it has
changed since. A part whose rows or open state only the browser knows is lost then if it is not kept, even where no update
has touched it before.

After an action that sets a cookie, such as signing in or out, the browser loads the page the answer leads to, from its
top. Nothing typed, opened or kept on the page it was sent from is left. A session layer around the router sets its
cookie too late for askamastar to see, so an action there answers with `afresh`:

```rust,ignore
async fn sign_out(session: Session, SignOut {}: SignOut) -> impl IntoResponse {
    session.clear();
    askamastar::afresh(Redirect::to("/"))
}
```

## What stays as a page changes

- What is typed in a form stays there while the page changes around it, unless the form comes to post something else:
  when its action, a hidden field or a button's value differs, it is taken for another row's and is as the server
  wrote it. A hidden field that differs at every drawing, such as the time, would empty it each time.
- Text that is typed in an action's form stays where somebody else changes the same thing meanwhile, so whoever saves
  last has it their way. A box, a radio button or a `<select>` shows what the server says, and so does a form that a
  `@post` of your own was made from.
- An action that redirects empties its form. If that leads to the page that the form is on, text that was typed since it
  was sent stays, such as the next line of a chat. What was sent is taken from in front of that where the server has nothing in the field. Where it has something,
  as in a title that was saved, what was typed is more of the same, and all of it stays.
- A `<details>` that somebody has opened stays open through an update, unless the server had drawn it open and now does
  not. It is known by its `id`, so one in a list has one. It is closed by a visit, by a change to it in the rest of
  a list, which `rest` loads, and where the server no longer knows what the page showed, as after a restart.
  `data-preserve-attr="open"` keeps it open through those as well.

A page that is loaded in place cannot be redirected to a sign-in on another site, and an open one that connects again
should not do what is done once for whoever opens it. [`AskedBy`](crate::AskedBy) says which it is: `Browser`, `Page`,
`Stream`, or `Other` for what asks for no page. A `Cx` extracts it, and a layer reads it from the headers with
`AskedBy::of`.

`Cx` is read when a page opens, when the rest of its list is asked for, when its stream connects again, which is about
once a minute, and when an action's answer sets a cookie. What has to count sooner, such as a session that is ended on the server, is read in `load`.

# Parts

A live page reads all that it shows at each change. Where that is too much, what changes by itself is made a part, which is
a view that can load itself:

```rust,ignore
impl Part for Card {
    type Key = u32;
    type Cx = App;

    fn key(&self) -> u32 {
        self.album.id
    }

    async fn load(id: u32, app: &App) -> Result<Self> {
        let album = app.album(id).await.ok_or(StatusCode::NOT_FOUND)?;
        Ok(Self { album })
    }

    fn changes(id: u32, app: &App) -> Changes {
        app.topics.follow([Topic::Album(id)])
    }
}
```

The page makes its cards parts from what it has read, and the template writes them as before, `{{ card }}`:

```rust,ignore
let (albums, more) = app.all(self.sort, self.shown).await;
let cards = albums.into_iter();
let cards = cards.map(|album| Card { album }.into_live(app)).collect();
```

`topics` is a `Topics<Topic>` beside the data, with a type of the application's own for what there is to say. Whatever
stars an album says that it did:

```rust,ignore
self.tell([Topic::Album(id)]);
```

```rust,ignore
fn tell(&self, topics: impl IntoIterator<Item = Topic>) {
    self.topics.changed(topics);
    self.changed.send_replace(());
}
```

`changed` is the channel that the page of an artist follows, which is for whatever has no parts.

Each open page that has that album loads the one, draws its card and sends it, wherever on the page it is. The page itself
follows what decides which albums there are and in what order. They are in the order of their titles, so whatever renames
one tells of both:

```rust,ignore
self.tell([Topic::Album(id), Topic::Albums]);
```

A part can have parts in it. What is inside what is found as the page is drawn, from where each is written, and is declared
nowhere:

<img alt="The list as cards inside one another. The page is the widest. In it are how many are done, eleven tasks and the price, and in task 3 are three steps, each with what it follows. Below is the page's markup as one line of text, where step 2 is a stretch of it, and new markup for that step takes the stretch's place." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/tree.svg">

`into_live` is for what has been read already, as by one query for a whole list. A part that reads for itself is made with
`Card::live(id, app).await?`, and when what is around it is loaded, it is neither loaded nor drawn unless it has changed.
For a list of n, the queries are:

| | `live` | `into_live` |
|---|--:|--:|
| The page opens, or connects again | n + 1 | 1 |
| One of them changes | 1 | 1 |
| One is added | 2 | 1, for all n |
| One is taken away | 1 | 1, for all n |

`live` suits what is slow to read, and what every page has, such as a count in the layout.

A part follows the time with `every(Duration::from_secs(20))`, a `tokio::sync::watch` channel with `watch`, and any stream
with `into`.

# Actions

```rust,ignore
#[post("/albums/{id}/rename")]
pub struct Rename {
    id: u32,
    title: String,
}

pub async fn rename(
    State(app): State<App>,
    Rename { id, title }: Rename,
) -> Result<Redirect, AppError> {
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

A form that is sent in place says which page it is on. Without scripts, and for a `@post` of your own, that is the
`Referer`, which a browser leaves out under a `Referrer-Policy` of `no-referrer`. Where nothing says it, the answer is a
204 and the browser stays on the page, and `back.or(&All::at())` leads to another in that case.

`back.at::<Album>()` is that page as an address, if it is an `Album`: an action that deletes one asks whether it is the
one being shown, and leads somewhere else if so.

```rust,ignore
async fn remove(State(app): State<App>, back: Back, Remove { id }: Remove) -> Redirect {
    app.remove(id).await;
    match back.at::<Album>() {
        Some(shown) if shown.id == id => All::at().redirect(),
        _ => back.or(&All::at()),
    }
}
```

There are two ways to refuse a form. One is a status with a line of plain text, which is all that `AppError` is:

```rust,ignore
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            Self::Missing => (StatusCode::NOT_FOUND, "There is no such album."),
            Self::Untitled => (StatusCode::BAD_REQUEST, "An album has a title."),
            Self::Nobody => (StatusCode::BAD_REQUEST, "Say who."),
        }
        .into_response()
    }
}
```

The page and what was typed stay as they are, and the form has the line, of up to 4 kB, as its `data-failed`. That is empty
where nothing was said, or no answer came:

```css
form[data-failed]::after { content: "That did not work. Try again." }
form[data-failed]:not([data-failed=""])::after { content: attr(data-failed) }
```

Without scripts the line is all that the browser shows, on a page with nothing else on it.

The other is a redirect to the page that the form is on, with what was typed in its address:

```rust,ignore
async fn add(State(jobs): State<Jobs>, Add { link }: Add) -> Redirect {
    match jobs.add(&link).await {
        Ok(_) => Downloads::at().redirect(),
        Err(_) => Downloads::at().refused(link).redirect(),
    }
}
```

`load` works out from `refused` what is wrong with it, and the template says so and writes it into the form again:

```html
{% match problem %}
  {% when Some(Problem::NotALink) %}<p id="problem">That is not a link. One starts with https:// or http://.</p>
  {% when Some(Problem::Listed(id)) %}<p id="problem">That is <a{{ Download::at(id).link() }}>in the list already</a>.</p>
  {% when None %}
{% endmatch %}
```

That is the same page with scripts and without. The first is enough for what few people will see, such as an empty field
that is `required`. The second is for what only the server can tell, and for a form with several mistakes to explain, but
not for a password, which has no place in an address.

A form is `aria-busy` while it is being answered. While a page is on its way, the link or the search that was pressed for
it is, or the button where that is not in its form, and the `<body>`. A stylesheet can show that where a page may be slow to come, since nothing else says that a press
was taken. It is best shown after a moment. A page that comes at once would otherwise be drawn twice, and look slower:

```css
:is(a, form)[aria-busy="true"] { opacity: 0.6; transition: opacity 0.15s 0.2s }
```

An action that did something no page shows says so with its answer:

```rust,ignore
async fn ban(
    State(app): State<App>,
    back: Back,
    Ban { user }: Ban,
) -> Result<(Said, Back), AppError> {
    app.ban(&user).await?;
    Ok((askamastar::said(format!("Banned {user}")), back))
}
```

The words come in a `datastar-fetch` event of the type `datastar-said`, once the page the answer leads to is shown, or the
view that it is: `(said("Banned."), BannedView { .. })` puts the view on the page and then says so. Those
of an action that failed come in one of the type `error`, so what shows the one can show the other. It is kept, or it would
be emptied when what is around it is next sent:

```html
<output{{ askamastar::keep("said") }}
  data-on:datastar-fetch="evt.detail.type == 'datastar-said' && (el.textContent = evt.detail.argsRaw.text)"
></output>
```

They are kept nowhere, so they are lost where the browser loads the page itself, as it does after a redirect that sets a
cookie or leads off the site, for a page of [a newer version](#a-new-version-of-the-application) and without scripts, and on somebody who is on their way to another page when the answer
comes. They are never the only place that says something that matters.

A link that is pressed while the server is away, or while a phone has no signal, leads to what the browser shows then. A
page with something on it that should go on, such as a player, can stay instead, if it says so itself. Another event
tells of it, whose default is to leave:

```html
<output{{ askamastar::keep("away") }}
  data-on:datastar-fetch="evt.detail.type == 'datastar-unreached' && (evt.preventDefault(), el.textContent = 'That page cannot be reached just now.')"
></output>
```

It is sent where nothing answers a visit, and where a proxy says so with a 502, a 503 or a 504, or Cloudflare with one of
its own, 520 to 524 and 530. `detail.argsRaw.to` is
the address that was asked for. `detail.el` is the `<body>`, or a form whose action was done and led there: words that say
"try again" would have it done twice. An error of the application's own from `load` is none of these, whatever its status,
and is shown by the browser. A `Content-Security-Policy` of your own needs `'self'` in its `connect-src`, or every visit looks
like one that nothing answers.

## An action that must not be done twice

A form is sent once, however the connection fares. A browser may still send the request again by itself where the
connection is cut before an answer comes, as Chrome does with one that was open already. Most actions can be done twice
without harm. One that cannot, such as one that makes a key or takes a payment, asks which submission it is with
[`Submission`](crate::Submission). Its `id` is drawn at random as the form is sent, so a request that is sent again has
the same, and a second press or another tab has another.

The crate keeps nothing between requests, so the application stores the `id`, unique for each account, or by itself where
there is no account yet, as in signing up. It does so before anything else, since the second request can come while the
first is still being done, and in the transaction that does what was asked for. Where that is a call to another service,
which no transaction holds, the `id` is stored first and is passed on as that service's idempotency key. What was answered
is stored with it for some minutes, and a request whose `id` is there is answered with that, since the second answer is the
one that arrives. Where the answer has a secret in it that should not be kept for that long, the second is told that the
first was done, and never that something else has taken its place.

This knows only a request that the browser has sent again by itself. **A form that failed may have been done all the
same**, as when the answer is lost for good or a proxy gives up with a 504, and somebody who presses again makes another
submission, with another `id`. So an action that must not be done twice also looks for what was made already before it
does it again, such as a payment for the same order, or shows that and asks. Its form has
words of its own for a `data-failed` that is empty: that it may have been done, where the ones above say to try again.

Without scripts there is no `id`, nor for a `@post` of the application's own. A number in the form does not do instead: two
tabs, or a page that is gone back to, say the same one of two different submissions.

## What a form says

- A form says nothing for a box that is not ticked. A `bool` is `false` then, and a `Vec` of several boxes is empty. A
  box that is ticked is `true` with `value="true"` or with no `value`.
- Anything else that a form leaves out is refused with a 422, unless it is an `Option` or has a default.
- A field that is left empty is sent as an empty text. An `Option` without a default is `None` then, as for `<option
  value="">`, unless an empty text is a value of its type: an `Option<String>` is `Some("")`, and so is one of a type
  that takes any text.
- A form with a file in it is `multipart/form-data`, which axum's own `Multipart` reads, in a handler on an ordinary
  route.

An action leads off the site with a 303, as `Redirect::to` answers. A 307 or a 308 posts the form again, which a
script cannot do to another site unless that site allows it. Datastar follows one itself and acts on whatever answers,
so its address has to be one the application chose, never one it was given.

# Files

An application has a file for each page, named for the page's address, and [`sdo`](https://github.com/radiosilence/sando)
writes the router from them. The names are those of
[TanStack Router](https://tanstack.com/router/latest/docs/routing/file-naming-conventions), which writes its route tree in
the same way:

```text
src/
  main.rs
  shelf.rs               the data, and what goes on without anybody asking
  routes.rs              the router, written by sdo
  routes/
    __root.rs            what every page has
    index.rs             /
    titles.rs            /titles
    artists/$artist.rs   /artists/{artist}
    albums/$id.rs        /albums/{id}
```

A `[routes]` table in `Sando.toml`, which has nothing in it, turns this on. `sdo dev` then writes `routes.rs` whenever a file
of `routes/` changes, `sdo routes` writes it once and lists every address with its file, and `sdo check` fails in CI if it is
not what the files say. It is committed, and is an ordinary module with one function:

```rust,ignore
pub fn router() -> ::axum::Router<__root::Context> {
    ::axum::Router::new()
        .page::<index::All>()               // GET  /
        .page::<albums::id::Album>()        // GET  /albums/{id}
        .handle(albums::id::remove)         // POST /albums/{id}/remove
        .handle(albums::id::rename)         // POST /albums/{id}/rename
        .handle(albums::id::star)           // POST /albums/{id}/star
        .page::<artists::artist::Albums>()  // GET  /artists/{artist}
        .handle(__root::ban)                // POST /ban
        .handle(__root::sign_out)           // POST /sign-out
        .page::<titles::Titles>()           // GET  /titles
}
```

The names that a file can have:

| | |
|---|---|
| `__root.rs` | What every page has around it |
| `index.rs` | The page at `/`, and in a folder the page at the folder's address |
| `library.rs`, `library/route.rs` | The page at `/library` |
| `albums/$id.rs`, `albums.$id.rs` | The page at `/albums/{id}` |
| `files/$.rs` | The page at every address below `/files`, `/files/{*splat}`, with what is left of it in the field `splat` |
| `library/-actions.rs`, `library/-parts/row.rs` | More of the page at `/library`, at no address of its own |
| `_signed_in.rs` | What the pages in `_signed_in/` share, which is in no address: `_signed_in/library.rs` is `/library` |
| `(shop)/basket.rs` | The page at `/basket`, in a folder that only keeps files together |
| `script[.]js.rs` | What is at `/script.js`. What is in brackets means only itself |

A `library_.edit.rs` is the page at `/library/edit`, as
`library.edit.rs` is: a page has only the layout that its template [extends](#pages), so neither is inside the other.

What is in the files:

- **A page's file has its address, what it loads and its view,** and is the only one in it. A `#[get]` that is no page, such as
  a picture, and what a form posts to can be there too, or in a `-` file beside it, as long as they are under the page's address.
  A page's own forms can be with it whatever they post to.
- **A handler is a `pub async fn` in the file of its route,** which it takes as its first argument or its last. The router names
  both, so both are `pub`.
- **`__root.rs` has a `pub type Context`,** which is the state of the router and what each page's `Cx` comes from. A
  `pub async fn not_found` there is given to `nowhere`: it answers for every address that has
  nothing, and for one that a page has but cannot read.
- **A `pub fn layer` puts something around the routes of its file and its folder:** a limit on what an upload is, in the
  `-actions.rs` that takes it, or a login, in `_signed_in.rs`. In `__root.rs` it is around everything.

```rust,ignore
/// The page has the list in two frames, which ask for it at the same moment and have to do so as one visitor.
pub fn layer(router: Router) -> Router {
    router.layer(from_fn(known))
}
```

A module's name has only letters, digits and `_`, so `albums/$id.rs` is `routes::albums::id`, `sign-out.rs` is
`routes::sign_out` and `index/-actions.rs` is `routes::index::_actions`. A page and the files beside it have the same `super`,
which has what is `pub` in each: `super::_actions::Add` is the action in either, and `super::List` the page.

Under `sdo dev` an empty new file becomes a page to start from, and one that is moved gets the address of its new name.
What does not make a router is an error with its file and line: two files for one address, a route that is in the file of
another page, one that nothing answers.

The templates are in folders of the same names. `templates/albums/$id/page.html` is what the page at `/albums/{id}` draws,
and what it is made of is beside it.

What goes on after a request is answered, such as a queue, a cache or a job, is not in `routes`. Nor is the data, or
anything else that would be there if the application had no pages.

None of this is asked for by the crate. An application in one file has its routes where it likes, and adds them to
[the router](#the-router) itself.

# The router

`page` and `handle` are methods on axum's `Router`, and any other route, layer or service goes beside them. `handle` reads
the route off the handler's own arguments, so a path is written once. What the application needs once is added to all that
`sdo` wrote:

```rust,ignore
pub(crate) fn app(app: App) -> Router {
    routes::router()
        .nowhere(routes::__root::lost)
        .datastar()
        .with_state(app)
        .layer(from_fn(Session::layer))
}
```

A server that stops gracefully waits for what it has begun to answer, which an open page is. `open_until(stopping)` ends
the streams of open pages as the application begins to stop. Each page stays as it is, and its browser opens the stream
again.

What an open page is sent is compressed if the application says so. tower-http's `CompressionLayer` leaves event streams
out until it is given another predicate, and passes on each event as it is sent:

```rust,ignore
let compressible = SizeAbove::default()
    .and(NotForContentType::IMAGES)
    .and(NotForContentType::const_new("font/woff2"));
let compression = CompressionLayer::new()
    .no_br()
    .no_zstd()
    .compress_when(compressible);
```

Each stream keeps an encoder for as long as it is open, so this one is gzip, whose window is 32 kB. With 200 windows
open on its to-do list, the crate's site takes 0.3 MB for each, and 0.1 MB if nothing is compressed. It takes 0.7 MB with
brotli and 1 MB with zstd, which is what a browser that accepts all three is given where neither is turned off.

# Where it runs

An application is an axum `Router`, and runs wherever one is served. Most are one process, and need nothing more than
`axum::serve`. [`sdo new`](https://github.com/radiosilence/sando#starting-a-site) writes one that is set up for any of what
follows, and the README beside it says how to deploy it.

Several can serve one site, over a database that they share, and a deployment that starts the new version before it stops
the old has two for a while. A page is then told only of what is changed in the process that has it open. Of the rest it
hears as its stream ends and the next one loads it, within a minute. What tells it at once is
[`Topics::redis`](https://docs.rs/askamastar/latest/askamastar/struct.Topics.html#method.redis) in place of
`Topics::default`, where the application makes its state. It passes the names of topics through a Redis or a Valkey, and
has the crate's feature `redis`. [`Topics::shared`](crate::Topics::shared) does the same over any other channel. Each
process loads what it shows from the database, so what changed has to be there for all of them before
[`changed`](crate::Topics::changed) is called.

It runs on [Cloudflare Workers](https://developers.cloudflare.com/workers/languages/rust/) too, built for
`wasm32-unknown-unknown`, where its clock and its timers are JavaScript's. The Worker's `fetch` calls the router, so there
is no socket to listen on and nothing to stop. Two things differ:

- [`Topics`](crate::Topics) need the whole router inside one Durable Object, where each request comes to the same memory
  and a change is told to every page. That memory is lost whenever the object is stopped, so what has to stay is in its
  storage. In a Worker without one, any number of copies run at once, so a change reaches only the pages that happen to be
  with the request that made it, and what it does to them is done as that request, which cannot stop the timers of theirs:
  each goes off later as an uncaught error.
- Nothing is kept between a page and its stream. What is on a page is loaded twice as it opens, once to show it and once
  to follow it, and if anything on it changed in between, all of it is sent.

## Behind a proxy, or at a path

- An application at a path of a site is served with `under("/music")`, in place of axum's `nest`, so that its
  addresses lead there.
- `Host` has to be passed on unchanged: where a browser does not send `Sec-Fetch-Site`, as on plain HTTP, it is what a
  POST's `Origin` is compared with.
- The `askamastar-page` header has to be passed on. It tells a page from a file, and without it every link loads its
  page whole, and a live form searches only when it is submitted.
- Datastar evaluates its attributes, so a Content Security Policy needs `'unsafe-eval'`. `askama_datastar::Csp` writes
  one.

# Prerendering

A page that is the same for everyone until the next deployment can be drawn as the site is built. It is served from then on
without asking the application, so it is there sooner, and also while what it was read from is not.
[`sdo build`](https://github.com/radiosilence/sando#prerendering) does so for a site that wants it. It goes from page to
page by their links and asks for each with the header `sando-prerender: true`. The answer says `true` in the same header,
or why the page is left to the application:

| It is left to the application if | because |
|---|---|
| its address has a search | what serves a file has one for every search |
| it has `changes`, even if nothing can change it now, or a part is on it | whoever has it open is sent them |
| its `Cx` is an extractor other than `State` or `()` | that may read who asks |
| something on it posts | it may show what that does |
| it asks for the [`rest`](crate::rest()) of a list | a file is all of a page, and cannot answer with that alone |
| it keeps a stream open with `askama_datastar::reopen` | that is there to change it |

A page that reads what somebody may change, and does not say when it does, is as it was when the site was built. One that
should not be is named in `Sando.toml` under `skip`, or has `changes`, which may answer `Changes::default()`.

A page that was drawn ahead is shown in place as any other is, if it is served with the headers that the application
answered with. It is known by its `askamastar-page`.

# How it works

A page is loaded and drawn one way, whatever asked for it:

<img alt="A browser asking for an address, a link that is pressed and a change to what the page shows all lead to load, which reads what is shown, and then to the view, which draws it. The first is answered with the page, the second with the page in place of the one shown, and the third with what differs." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/one-drawing.svg">

A change finds the parts that follow it in the windows that are open, and those are all that is loaded, drawn, compared and
sent:

<img alt="A window with the list posts that step 2 is ticked. The server writes that to the database, says that Step(2) changed and finds who follows it: two windows, one with the list and one with the page of task 3. For each it reads step 2, draws it, compares it with what is on the page and sends the one element." src="https://raw.githubusercontent.com/radiosilence/askamastar/main/docs/round.svg">

[How it works](crate::how_it_works) has the rest, with a figure for
each: how it is known what is inside what, what each kind of change loads, how none is missed, and how what to send is
decided.

# Editors

[askama-analyzer](https://github.com/radiosilence/askama-analyzer) reads `#[view]`, so a template has completion, hover,
definitions and renames for the view's fields and the methods of an address, and a mistake is marked where it is written
instead of on the struct. `askama-analyzer check` reports the same in CI.

# What it costs

`cargo bench` draws the list of the `downloads` example, with nine on it and two of them moving, beside the same
page wired to Datastar by hand. At v0.11.0, on one core of an M1 Pro:

| | sent | gzipped | server |
|---|--:|--:|--:|
| Load, by hand | 4.4 kB | 1.1 kB | 5 µs |
| Load | 31.4 kB | 9.5 kB | 21 µs |
| Update, by hand, all of `<main>` | 6.6 kB | 1.0 kB | 16 µs |
| Update, by hand, only the section that can change | 1.4 kB | 0.4 kB | 5 µs |
| Update | 1.2 kB | 0.4 kB | 23 µs |

And a change to a list of ten thousand rows, 2.7 MB of page, at v0.3.1:

| | sent | server |
|---|--:|--:|
| One row changed, by hand, the list | 2.7 MB | 2.4 ms |
| One row changed, by hand, the row | 0.3 kB | under 0.01 ms |
| One row changed | 0.4 kB | 5.6 ms |
| One row changed, each a part | 0.4 kB | 0.09 ms |
| A row added, by hand, the list | 2.7 MB | 2.4 ms |
| A row added | 0.5 kB | 6.2 ms |
| A row added, each a part | 0.5 kB | 7.2 ms |

In Chrome (`cargo bench --bench clicks`), one of those rows is changed 35 ms after the click that asked for it, and one is
added in 30 ms, whether or not each is a part. The last 10 ms of either are the browser laying ten thousand rows out
again. A thousand changed at once take 180 ms.

An update is about the size of the smallest that could be written by hand, without anybody working out what a change
touches. It costs the server more to find, because the whole page is drawn to be sure that nothing else on it moved: of
the 5.6 ms, 4.4 are drawing ten thousand rows. A row that is a part is all that is drawn, and what is left of its 0.09 ms
goes on moving the text after it. None of these has a database, whose queries are most of what parts save.

The markup a load has over the page by hand is the `<body>`'s attributes, 27 kB or about 8 kB gzipped, the same on every
page. They are expressions that Datastar reads, and all that askamastar has the browser do. The to-do list with them is
9.8 kB gzipped, which fits in the 14 kB or so that a new connection is usually sent before the browser has answered. A
server that compresses each page as it is asked for spends about 0.45 ms on them with gzip, or 0.35 ms with brotli at
quality 4. They are sent as they are written: with shorter names throughout and no spare spaces, a page would be at most
0.9 kB less, gzipped. The page with the [`rest`](crate::rest()) of a list has 18 kB more on its link, 5 kB gzipped,
and no other page has that.

An action that leads to another page takes two requests, its own and one for that page. One that leads to the live page
it is on takes one, and the page's stream shows what it did.

The server keeps the last drawing of each open page that is live, and an entry for each part of it. Ten thousand rows
are about 4 MB for each viewer, or 7 MB with each row a part.

On a page of thousands of elements, a style rule that asks of any element whether it is the last, such as `.panel >
:last-child` or what Tailwind writes for `space-y`, `divide-y` and `last:`, has Safari work out every style again
whenever anything is patched: for 5,000 tiles that is a quarter of a second. Datastar puts an element after the
`<body>` as it patches, and the rule asks it of the `<body>` as well. One that names its element, `li:last-child`,
does not.

# Without scripts

Links are links and forms are forms, so an application works before Datastar has loaded, and without it. A live form
needs a button to be sent by, which can go in a `<noscript>`. A button with `data-press="submit"` is the exception, and
does nothing until Datastar has loaded.

# Testing

A page and an action are tested as axum's handlers are, with `oneshot` and no browser. What an open page is sent is the
answer to a GET of its own address with these headers:

| Header | Its value |
|---|---|
| `datastar-request` | `true` |
| `last-event-id` | `data-seen` of the `<body>`, the version that is shown |
| `askamastar-ticket` | `data-ticket` of the `<body>`, by which a page that has just been loaded is not loaded again |

```rust,ignore
#[tokio::test(start_paused = true)]
async fn a_star_is_sent_to_a_page_that_is_open() {
    let app = albums::app(shelf());
    let page = text(ask(&app, "/artists/Burial", &[]).await).await;
    let seen = attribute(&page, "data-seen").unwrap();
    let ticket = attribute(&page, "data-ticket").unwrap();
    let open = [
        ("datastar-request", "true"),
        ("last-event-id", seen),
        ("askamastar-ticket", ticket),
    ];
    let mut stream = ask(&app, "/artists/Burial", &open)
        .await
        .into_body()
        .into_data_stream();

    send(&app, "/albums/5/star", "", &[]).await;

    let sent = stream.next().await.unwrap().unwrap();
    let sent = str::from_utf8(&sent).unwrap();
    assert!(sent.contains(r#"<li id="album-5""#) && !sent.contains("album-6"));
}
```

`ask` and `send` are a GET and a POST with those headers, through `oneshot`. `attribute` reads what an attribute says.

The answer is a `text/event-stream` of `datastar-patch-elements` events. For a change these are, in order: one with
`mode remove` and a `selector` for all the elements that have gone, one with all those that differ, the rows of a table
apart from the rest, and one for each that is new, which says where it goes. The last has the new version as its `id`.
Where the whole page is sent, it is one event. The first change is sent at once, and those in the quarter of a second
after it come together in the next. After 15 seconds without one comes an `event: datastar-heartbeat`, for a test to
skip. `start_paused` passes over the waiting where nothing that is loaded needs a clock of its own.

# Limits

- An `Option` or a list in a search has no default but `None` or the empty one. An address says nothing for those, so
  with another default there would be no address for them. A type of the application's own, such as an `enum`, says
  which of its values is the default and has a word for each of the others.
- A field of a search cannot be called `at`, `link`, `stay`, `more`, `rest`, `form`, `live_form` or `redirect`. Each
  field has a method of its name, and those are methods that every address has. A [`#[group]`](crate::group) has none of
  them, so a field in one can have any of these names.
- A list whose items change places is sent whole if there is anything but space between them, such as a comma. That would
  have to move as well, and has no name to be moved by. One that a stylesheet draws, as `li + li::before`, is not between
  them.
- What is inside an `<svg>`, a `<math>`, a `<pre>` or a `<template>` is sent with all of that element. A browser reads
  the same markup otherwise by itself than it does inside one of those, and what is in a `<template>` is not on the page.
  In a `<pre>` every space shows, and an item that is taken out leaves the space beside it. A log that grows a line at a
  time is a list with an `id` on each line and `white-space: pre` on it.
- An element whose end tag is left out is sent with what is around it, since where it ends is for the browser to work
  out. So is one whose `id` has a space, a `"`, a `&` or a `\` in it.
- A part that a handler answers with is not followed until the page around it is next loaded. The page's stream has
  not loaded it, so it does not know that it is there, and to find out it would load the whole page after each such
  answer. An action that adds something to follow answers with `Back`, which has the page loaded.

# Examples

- [`notes`](https://github.com/radiosilence/askamastar/blob/main/examples/notes.rs) is a whole application in one file:
  a searched and sorted list, a page for each note, and two actions.
- [`albums`](https://github.com/radiosilence/askamastar/tree/main/examples/albums) has the code on this page, and one of
  its pages wired to Datastar by hand.
- [`downloads`](https://github.com/radiosilence/askamastar/tree/main/examples/downloads) is a queue that moves by itself:
  progress on every page, questions answered from a list, a form that explains what is wrong with it, and a prompt before
  something is removed.
- [`todo`](https://github.com/radiosilence/askamastar/tree/main/examples/todo) is a list that a household shares, made of
  parts, over a database that is slow on purpose. It lists what each tick asked of it beside the page.
  [`one_page`](https://github.com/radiosilence/askamastar/blob/main/examples/one_page.rs) is the same list without them.

# Related crates

[`askama_datastar`](https://docs.rs/askama_datastar) is the layer below, for an application that wants Datastar's events
and streams with a structure of its own. `axum-extra`'s `TypedPath` types the path alone, for any axum application.
