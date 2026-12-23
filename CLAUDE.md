# askamastar

A typed router for axum, Askama and Datastar, published to crates.io as `askamastar`, with its macros as `askamastar-macros`. An address is a struct, a page is an address with a loader and a view, and one drawing of it answers a page load, a visit in place and a live update. `askama_datastar` is the layer below: glue with no opinion on how an application is structured. That opinion is this crate, and anything useful without it belongs there.

## Git

- Work in PRs; never push to main. PRs are squashed; merge main into a branch rather than rebasing.
- Never push tags or run `cargo publish`. CI tags and publishes when a release PR merges.
- Commits are signed.

## Invariants

- **The address is the page's state.** What a page draws depends on its address and what it loads. Nothing is kept in signals, cookies or the stream's own memory that a reload would lose.
- **A page is drawn one way.** A load, a visit in place and a live update all go through `Page::load` and `View::draw`; tested in `tests/notes.rs`.
- **An address round-trips.** A request to what `Display` writes gives the same value, whatever the text and whatever path the application is at; tested in `tests/routes/`.
- **What is sent makes the page as it is.** Elements are sent only if doing what is said to the old page makes the new one, space left by what was removed aside; tested in `src/drawn/tests.rs` and `src/open/tests.rs` against thousands of generated pages.
- **An open page is what loading it again would give**, for an application that tells of what it changes. At a change, each part told of since it *began* to be loaded is loaded again, or what is around it is. One is taken as the page has it only if all that it follows can be asked whether it changed, as `Topics` and `every` can and a stream cannot. The stream that is opened as a page is shown goes on from what was loaded to show it, for whoever has its ticket, asks for the same address with the same cookies and `Authorization`, and is let in by `Cx`. Any other loads the whole page and takes nothing from an earlier one, which is what puts right a change nobody told of. Tested in `src/open/tests.rs` against generated trees of parts, and in `tests/parts/` and `tests/kitchen.rs`.
- **What is inside what is found, not declared.** A part is where it was written in this drawing of the page, and no API asks for its parent, its children or its place; tested in `tests/parts/`.
- **What is around a part does not depend on what the part says**, or a part drawn again in its place would not make the page as it is. One that something else has first, as a filter has what is in its block, is followed only if that passes on an empty text and a single character as they were made. Nothing does that looks at the text, unless it was written to, which `Part` says not to. Otherwise it is loaded with what is around it; tested in `src/drawn/sheet/tests.rs`, `src/open/tests.rs` and `tests/parts/filters.rs`.
- **A change costs what changed.** What is loaded, drawn, compared, named and sent for a part does not grow with the page around it, but for moving text; tested by its queries in `tests/kitchen.rs` and measured by `benches/rows.rs`.
- **No address and no text reaches an expression.** The attributes in `src/body.rs` are constant, and read `data-at`, `action` and `href`; tested in `tests/notes.rs`.
- **A view is escaped before it is markup.** One is written into another as it is, so `#[view]` refuses a template that Askama does not escape; tested in `src/lib.rs`.
- **What is kept is the browser's.** An element under `keep()` is not compared, and is not touched while its page is open; tested in `src/drawn/markup.rs` and `tests/browser/`.
- **A visit reads only a page.** What comes back from an address is given to Datastar only if `serve` or `instead` marked it as a page of the same application, since Datastar acts on whatever it is given, and another application's scripts would not run; tested in `tests/browser/`.
- **What an action's error says is text.** It reaches the page as `data-failed` and in the `error` event's `argsRaw.text`, and is never markup or an expression; tested in `tests/browser/`.
- **What an action says it did is text, and is kept nowhere.** It goes from the answer to one `datastar-said` event, after the page it leads to is shown, and never into a header, a cookie, markup or an expression; tested in `tests/routes/` and `tests/browser/`.
- **It works without scripts.** Every link has an `href` and every form an `action`; tested in `tests/notes.rs`.
- **The page goes where an action's answer says as it goes anywhere else.** An action sent in place is told its redirect in an event, not redirected, since `fetch` would hide where it ended and could not leave the site; tested in `tests/routes/`.
- **The browser is sent no script but Datastar.** Behaviour is attributes on `<body>` and on forms.

## Changing the attributes

`mise run browser` checks what a browser does with them, in Chrome with a real mouse and keyboard, and CI runs it on every
change. Each test in `tests/browser/` is something that has been wrong or could be. A change to `src/body.rs`,
`src/keep.rs` or `Action::form` that no test there would notice breaking adds one.

Use its `press`, `write` and `go`, not a script's `.click()` or `history.back()`: Chrome skips history entries made
without a real click.

The attributes depend on the `evt.detail` of `datastar-fetch` events, on Datastar passing on events of its own prefix that it does not know (`datastar-go`, `datastar-failed`, `datastar-said`) to `document`, the last of which applications hear as Datastar sends it, on it keeping the `id` of an event that says nothing else (`datastar-version`) for when it connects again, on it patching from a `datastar-fetch` event it did not send itself, with `{type: 'datastar-patch-elements', el, argsRaw: {elements}}` as its `detail`, and on its `retry` and `requestCancellation` options. Check those against the release notes when `askama_datastar` moves to a new Datastar.

## Macros

`macros/` generates code naming `::askamastar::__private`, so the two crates are released together and `askamastar` pins the exact version. `mise-tasks/release/bump` keeps the pin exact when a release moves it, and moves the version in the README.

askama-analyzer reads `#[view("…")]` by its name and has its generated code reach askama as `::askamastar::__private::askama`. A change to either is a change there too.

## The README, the docs and their figures

None of it is written twice, so none of it can go stale unseen:

- Code in the README and `docs/` is cut from `examples/` and `templates/`; `tests/docs.rs` fails on a block that is in
  neither. The guide's blocks after "Before, " are séanced's, and are exempt.
- A figure is drawn by `tests/figures/` from a run of the kitchen example, and `mise run figures` writes it, with its
  alternative text, wherever it is shown. A figure is never edited by hand. Those of the story are drawn twice from the
  same run, the second time as `-narrow.svg` for a phone, and one text is said of both.
- A link within the repository, and to a heading, is checked by `tests/docs.rs`; one to another site by `mise run links`,
  on `main`.
- What an example sends or asks, where the docs give a number for it, is compared by that example's test.

The README tells one evening at the pass of a kitchen, and each thing that happens in it is one thing that the crate does.
It says what happens and leaves what it means alone. All that is there to be looked up goes in `docs/reference.md`.

In a figure, and on the site, red is what has just changed and nothing else is red. The logo has one slip of five in it,
which is the same thing said once. `tests/figures/logo.rs` draws it, for the README and for the site's tab.

## The site

`site/` is askamastar.radiosilence.dev, an application of this crate in a workspace of its own. It draws the README,
`docs/` and `CHANGELOG.md` as they are, and has no text about the crate that is not in them, but for the command that
adds it and, while `changelog.d/unreleased/` has anything in it, that `main` is ahead of the last release. A link, a
figure or a language of code that it cannot make sense of is an error, which stops its tests and stops it from starting.
An item of the API that the docs begin to link to is added to `ITEMS` in `site/src/docs/links.rs`, which a test compares
with what `cargo doc` writes.

It runs `examples/kitchen/kitchen.rs` and `parts.rs` themselves, with addresses of its own, so a change to either is a
change to the site. The kitchen is everybody's, and what its database was asked is listed for each visitor. Its font is
made by `site/build.rs` from `tests/figures/letters.txt`, with which the figures are lettered.

The kitchen that it is set in is pictures of what light does there, which `site/scene/` counts and `mise run scene` draws,
in Chrome and on a graphics processor. They are files in `site/assets/scene/`, so a page has no scene to run. `kitchen.glsl`
says where everything is and what it is made of, and all light comes from the lamps in it. What is live stays HTML: a
ticket is white paper, and the light that falls where it hangs is multiplied over it. A page is as complete without
scripts and with reduced motion; `sent.js` moves only what has changed or what the pointer goes past.

`BRAND=litacanrana` serves the same site under another name and in another scene: a ring in a wet city, with the kitchen
behind it. `site/src/brand.rs` has all that differs, `site/assets/ring.css` is laid over the stylesheet, and the name is
replaced in what is drawn from the docs, never in an address. In it, jade is what red is elsewhere. The tests take either
name. `ring.glsl`, `city.glsl` and `her.glsl` are its scene, which `BRAND=litacanrana mise run scene` draws.

`site.yml` publishes an image for each commit on `main`, and jaritanet deploys it.

```sh
cd site && cargo run                 # http://127.0.0.1:3000
cd site && cargo test
cd site && cargo test -- --ignored   # in Chrome
cd site && BRAND=litacanrana cargo run   # under the other name
```

## Changelog

`CHANGELOG.md` is generated by `mise run changelog` and never edited by hand. Every change adds one fragment under `changelog.d/unreleased/<section>/`, named `<pr>-<slug>.md` and holding one `- **Lead.** Detail.` entry. The format is in `changelog.d/README.md`.

## Releasing

`mise run release patch|minor|major` (or an exact `X.Y.Z`) opens the release PR, and merging it is the release: CI publishes both crates through crates.io's trusted publishing, macros first, then the GitHub release. `gh workflow run ci-cd.yml` on main retries a release that failed part way, skipping what is already published. Main carries 0.0.0 until the first release, and 0.0.0 is never published. crates.io only trusts a workflow for a crate that exists, so the first version is published by hand from the release commit.

## Check

```sh
mise run check   # format, clippy, tests, docs, changelog, actionlint, shellcheck
mise run browser # what a browser does with a page, in Chrome
mise run pages   # thousands of generated pages, after a change to how one is compared or followed
mise run fast    # Cargo.lock and format, in seconds; the pre-push hook
```

## Where things live

| File | What |
|---|---|
| `macros/src/route.rs` | `#[get]` and `#[post]`: the struct's `at`, setters, constants and extractor |
| `macros/src/view.rs` | `#[view]`: a template as a `View`, as markup in another and as an answer |
| `src/route.rs` | `Route` and `Address`: reading and writing addresses |
| `src/action.rs` | `Action`: a form that posts |
| `src/back.rs` | `Back`: the page a form was sent from |
| `src/page.rs` | `Page`: loading a page, serving it and handing it on to be followed |
| `src/part.rs` | `Part` and `Live`: a view that can load itself, and one written into what is around it |
| `src/instead.rs` | `instead`: a page drawn in place of one that cannot be loaded |
| `src/view.rs` | `View`: what a page draws, or part of one |
| `src/changes.rs`, `src/topics.rs` | `Changes` and `Topics`: what says when, whom that is for, and what changed since a moment |
| `src/open.rs` | A page that somebody has open: its stream, and what one round of it does |
| `src/open/kept.rs` | What a page was loaded with as it was shown, kept a while for the stream that goes on from it |
| `src/open/follows.rs` | Which of its parts follows what, and who has been told |
| `src/open/shown.rs` | Which of them to load at a change, and which to take as the page has them |
| `src/drawn.rs` | A page as it was drawn: putting a part of it in place of what it was, and what the page is sent for that. Nothing in `src/drawn/` loads or waits |
| `src/drawn/sheet.rs`, `written.rs` | Drawing a view, and where in what was written each part is |
| `src/drawn/markup.rs`, `html.rs`, `read.rs`, `elements.rs` | Reading what was drawn: its text without what is kept, its tags, and which elements can be sent alone |
| `src/drawn/same.rs`, `diff.rs`, `patch.rs` | What two drawings have in common, what makes one the other, and how Datastar is told |
| `src/drawn/nested.rs`, `digest.rs` | Lists of things inside one another, kept in step as some are swapped, and a page's version, made of its parts' |
| `src/drawn/browser.rs` | For the tests: a page to which what was sent is done as Datastar does it |
| `src/body.rs` | `head` and `body`: everything the browser is given |
| `src/keep.rs` | `keep`: what the browser owns |
| `src/here.rs` | The page being drawn, for `aria-current` and `body` |
| `src/under.rs` | The path of the site that an application is at, which begins every address |
| `src/router.rs` | `RouterExt`: pages and handlers on axum's router, and the origin check |
| `src/until.rs` | What ends the streams of open pages as the application stops |
| `src/answer.rs` | `afresh` and `said`, and how an action sent in place is told where to go, what it did and why it failed |
| `examples/notes.rs` | A whole application in one file; `tests/notes.rs` runs it |
| `docs/guide.md` | `askamastar::guide`: a page wired by hand beside the same one here, and séanced before and after its move |
| `docs/reference.md` | `askamastar::reference`: all that a page, a part and an action can do, the costs and the limits |
| `docs/tutorial.md` | `askamastar::tutorial`: from `examples/pass.rs` to `examples/kitchen/`; `tests/tutorial.rs` checks its code against theirs |
| `docs/how-it-works.md` | `askamastar::how_it_works`, from a press to the screen |
| `docs/*.svg` | The figures, as `tests/figures/` draws them |
| `tests/figures/` | Draws them: `service.rs` runs the kitchen, `logo.rs` has the logo, `tickets.rs` the README's, `mechanism.rs` the docs', `sheet.rs` the paper and the lettering |
| `tests/docs.rs` | Checks the code, the links and the costs in the README and the docs |
| `examples/albums/` | What the reference's code is cut from, and in `by_hand.rs` the page that the guide compares; `tests/albums.rs` runs both |
| `examples/wishes.rs` | What the guide's code is cut from; `tests/guide.rs` runs it and checks that the two agree |
| `examples/downloads/` | A larger one, for what a live queue asks of a page; `tests/downloads.rs` runs it |
| `examples/pass.rs` | A page that is loaded whole at each change, where the tutorial starts |
| `examples/kitchen/` | The same made of parts, over a database that is slow and says what it was asked; `tests/kitchen.rs` runs it |
| `site/` | The site: `docs/` draws the docs, `pass/` runs the kitchen, `search.rs` finds words in the docs, `scene/` draws the kitchen that it is set in, `assets/style/` is the stylesheet, a file for each thing that it is about, which `assets.rs` joins, and `assets/sent.js` shows what a window was sent |
| `benches/plain.rs` | The downloads example's list beside the same page wired by hand, for the README's figures |
| `benches/rows.rs` | One change among ten thousand rows, the same way, as one view and with each row a part |
| `tests/client/` | A browser with a page open, as far as a server can tell, for both |
| `tests/browser/` | Chrome, and an application with something on it for each thing a browser could get wrong |
