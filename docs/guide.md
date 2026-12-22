What changes when an application wired to Datastar by hand moves to askamastar.

The code under "Before" is from [séanced](https://github.com/radiosilence/seanced), a Soulseek client whose whole web UI
was [moved](https://github.com/radiosilence/seanced/pull/401), shortened where it says `…`. The code under "After" is the
same thing in a small wishlist,
[`examples/wishes.rs`](https://github.com/radiosilence/askamastar/blob/main/examples/wishes.rs), which runs.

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
    fn changes(&self, app: &State<App>) -> Option<Changes> {
        Some(watch(app.changed.subscribe()))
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

`Refusal` is the application's own, with a status and a line of plain text for each reason. The text is the form's
`data-failed`, and the page is otherwise left as it is:

```rust,ignore
            Self::Empty => (StatusCode::BAD_REQUEST, "Say what to look for.").into_response(),
```

```html
    form[data-failed]::after { content: attr(data-failed) }
```

Both answers are also right for a browser with scripts turned off, which the list of patches was not.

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

This is new work, and the easiest thing to miss. A page that reconnects after a change is sent whole and made what the
server drew, so whatever the browser alone knew is lost. A review of séanced found two cases before it was released: a
form whose rows are added in the browser lost them, and a `<details>` that somebody had opened closed.

An element the browser changes is [kept](crate::keep()):

```html
<div{{ askamastar::keep("notes") }}>
  <button type="button" data-on:click="el.after(document.createElement('input'))">Add a note</button>
</div>
```

One that is only opened keeps that, and what is in it is still updated:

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
