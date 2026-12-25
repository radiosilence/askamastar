What changes when an application wired to Datastar by hand moves to askamastar: one page written both ways, and then the
steps that a larger application took. For somebody starting one, the [tutorial](crate::tutorial) begins with a single page
and ends with several that share their parts, each of which is read, drawn and sent by itself.

# One page, twice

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
#[template(path = "albums/by_hand.html", blocks = ["list"])]
struct AlbumsPage {
    artist: String,
    search: Search,
    albums: Vec<Record>,
}
```

```rust,ignore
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
```

```rust,ignore
Router::new()
    .route("/artists/{artist}", get(albums))
    .route("/artists/{artist}/stream", get(albums_stream))
    .route("/albums/{id}/star", post(star))
```

```html
<ul
  id="albums"
  data-init="@get('/artists/{{ artist|urlencode_strict }}/stream?q={{ search.q|urlencode_strict }}&page={{ search.page }}')"
>
  {% for album in albums %}
    <li>{{ album.title }} <button data-on:click="@post('/albums/{{ album.id }}/star')">★ {{ album.stars }}</button></li>
  {% endfor %}
</ul>
```

```html
<a
  href="/artists/{{ artist|urlencode_strict }}?q={{ search.q|urlencode_strict }}&page={{ search.page + 1 }}"
>More</a>
```

With askamastar, in [`examples/albums`](https://github.com/radiosilence/askamastar/tree/main/examples/albums), which has
the other beside it:

```rust,ignore
#[get("/artists/{artist}")]
pub struct Albums {
    artist: String,
    q: String,
    #[default(1)]
    page: u32,
}
```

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

```rust,ignore
#[post("/albums/{id}/star")]
pub struct Star {
    id: u32,
}

pub async fn star(State(app): State<App>, back: Back, Star { id }: Star) -> Back {
    app.star(id).await;
    back
}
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

The router is given `Albums` and `star`, and has their paths from them. There is no stream to write and no address in the
template. The rest of the difference is in what happens next:

| | By hand | askamastar |
|---|---|---|
| The action's path or a field of the search is renamed | It compiles, and the buttons and links lead nowhere | The links and forms follow, or it does not compile |
| `?page=x` | 400 | The first page |
| One album of twenty is starred | The list is sent, 2.9 kB | Its `<li>` is sent, 0.3 kB |
| Something else on the page comes to depend on the stars | It is stale until somebody adds it to the stream | It is sent |
| "More" is pressed | The browser loads a page | The page changes in place, and Back works |
| The connection drops and a change is missed | The page is stale until the next change | It is sent the current page when it reconnects |
| Datastar has not loaded, or scripts are off | The button does nothing | It posts, and leads back to the page |
| Another site posts to `/albums/3/star` | It is starred | 403 |

Each on the left can be put right by hand, in every page and every action. Here they are how a page works, and an
application grows by adding addresses and pages without another way to update one.

What it asks for in return is server time and a larger first load, both measured in the
[reference](crate::reference#what-it-costs), and that a row which changes has an `id`. For a page with one region to update
and nothing to navigate, `askama_datastar` by itself is less.

# An application that moved

The code under "Before" is from [séanced](https://github.com/radiosilence/seanced), a Soulseek client whose whole web UI
was [moved](https://github.com/radiosilence/seanced/pull/401) from the arrangement on the left, shortened where it says
`…`. Its eleven stream modules went, and 88 hand-written routes became 8. The code under "After" is the same thing in a
small wishlist, [`examples/wishes.rs`](https://github.com/radiosilence/askamastar/blob/main/examples/wishes.rs), which
runs.

# Keeping a page live

Before, each live page had a second module. It remembered what it had sent, chose which part of the page a change
touched, and drew that part again:

```rust,ignore
impl Live for Wishlist {
    const TAB: Tab = Tab::Wishlist;

    async fn open(_: &UiState, _: Shown) -> Self {
        Self { list: Last::new() }
    }

    async fn draw(&mut self, s: &UiState, c: &Changed) -> Vec<Event> {
        if !(c.topic(Topic::Social) || c.topic(Topic::Jobs)) {
            return Vec::new();
        }
        self.list
            .send(&Wishes::of(&s.app).await.draw())
            .into_iter()
            .collect()
    }
}
```

After, the page says when to look again. [`load`](crate::Page::load), which answers a browser asking for the page, is run
again, and what differs is sent:

```rust,ignore
fn changes(&self, app: &State<App>) -> Changes {
    watch(app.changed.subscribe())
}
```

An `id` on each item of a list is what lets one be sent without the rest:

```html
<ul id="wishes">
  {% for wish in wishes %}
    <li id="wish-{{ wish.id }}">
```

The price is that `load` runs at every change, up to four times a second for each open page. A query that is slow once is
slow each time, so what it reads belongs in memory or behind an index. The changes have to include whatever the page's
own actions change, since those are what show the result.

# Routes and what they carry

Before, a path was written in the router, in the template and in every link, and the form's fields had a struct of their
own:

```rust,ignore
.route("/wishlist", get(page::serve::<Wishlist>))
.route(
    "/stream/wishlist",
    get(stream::serve::<stream::wishlist::Wishlist>),
)
.route("/wishlist/add", post(wishlist::add))
.route("/wishlist/{id}/remove", post(wishlist::remove))
```

```rust,ignore
#[derive(serde::Deserialize)]
pub(in crate::web) struct AddForm {
    q: String,
    #[serde(default)]
    lossless: bool,
    // …
}
```

After, the route is a type that has all of it, and the router lists handlers:

```rust,ignore
#[post("/wishes")]
struct Add {
    title: String,
    // A box left unticked is not sent.
    #[default(false)]
    lossless: bool,
}

#[post("/wishes/{id}/remove")]
struct Remove {
    id: usize,
}
```

```rust,ignore
.page::<Wishlist>()
.handle(add)
.handle(remove)
```

# Answering a form

Before, the handler listed what the browser should change:

```rust,ignore
match s.app.social.add_wish(q, f.lossless, f.grab).await {
    Ok(_) => askama_datastar::events([
        kit::Flash::ok(format!("Wished for {q}")).patch().into(),
        signals(serde_json::json!({ "_wishq": "" })),
    ]),
    Err(e) => failed(&e),
}
```

After, it leads to the page that shows what it did, and the form is emptied by that. An error is an ordinary answer:

```rust,ignore
async fn add(State(app): State<App>, Add { title, lossless }: Add) -> Result<Redirect, Refusal> {
    app.wish(title.trim(), lossless).await?;
    Ok(Wishlist::at().redirect())
}
```

`Refusal` is the application's own, with a status and a line of plain text for each reason, which a stylesheet shows beside
the form:

```rust,ignore
Self::Empty => (StatusCode::BAD_REQUEST, "Say what to look for.").into_response(),
```

```html
form[data-failed]::after { content: attr(data-failed) }
```

With scripts turned off the redirect is as good, and a refusal is that line on a page by itself. [The
reference](crate::reference#actions) has a second way to refuse, which is the same page in both.

# Forms in a template

Before, the paths and the names of fields were text that nothing checked:

```html
{% let wish = kit::Form::post("/wishlist/add") %}
<form {{ wish.attrs() }} class="flex flex-wrap items-center gap-2">
  …
  {{ kit::Check::new("lossless", "lossless").value("true").checked(true) }}
```

After, they are the route's. A field renamed in one and not the other does not compile:

```html
<form{{ Add::at().form() }}>
  <input name="{{ Add::TITLE }}" aria-label="Artist and album">
  <label><input type="checkbox" name="{{ Add::LOSSLESS }}" value="true" checked> lossless</label>
  <button>Add wish</button>
</form>
```

# A list that goes on

Before, "show more" was a query read by hand, and a function that wrote it back:

```rust,ignore
fn next(tab: Uuid, shown: usize) -> String {
    place_url(
        "/search",
        &[
            ("tab", &tab.to_string()),
            ("shown", &(shown + FOUND).to_string()),
        ],
    )
}
```

After, it is the address being shown with one part of it changed. The rest of the address, such as a search, stays:

```html
{% if more %}<a{{ at.shown(at.shown + 20).more() }}>Show more</a>{% endif %}
```

# What only the browser knows

This is new work, and the easiest thing to miss. Whatever is sent is made what the server drew. A page whose tab was
hidden, whose connection was lost or whose server restarted is sent whole if anything on it has changed since, so whatever
the browser alone knew is lost. A review of séanced found two cases before it was released: a form whose rows are added in
the browser lost them, and a `<details>` that somebody had opened closed.

An element the browser changes is [kept](crate::keep()):

```html
<div{{ askamastar::keep("notes") }}>
  <button type="button" data-on:click="el.after(document.createElement('input'))">Add a note</button>
</div>
```

A `<details>` that somebody opened stays open through an update without that. To have it stay through a visit and a restart
of the server too, with what is in it still updated:

```html
<details data-preserve-attr="open">
```

What is typed in a form is left alone without either.

A script that puts `data-ignore-morph` on a list for a while, as one is dragged about in, has to change. It was safe when
the whole list was sent each time. Here a change to one item is sent once, and Datastar drops what arrives for anything
inside an ignored element, so the item stays as it was until it next changes or the page is loaded. Put
`data-preserve-attr` on the items instead, naming the attributes the script sets.

# What it came to

séanced's web UI went from 10,907 lines to 9,968, counting its Rust and its templates without tests, blank lines and
lines that are only a comment. The modules that kept pages live were 821 of those. The pages themselves lost 167 lines of
Rust, and the templates gained 23.

It was not less everywhere. Search lost 24%. The library, 3,932 lines that are mostly about tagging and filing music,
gained 8, and the triage page gained 5 as it became live. The figures are for one application, whose pages were
consistent with one another before the move.
