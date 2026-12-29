# Changelog

## 0.11.3

### Fixed

- **An item of a long list keeps what is typed in it whichever part of the page hears of a move first.** One that went between the first of the list and the `rest` of it was replaced by a blank one, and lost its text, its tick and the focus, if the rest had been asked for again before the page's own update came. The same happened in the usual order to one that came out of the rest into a list with an `id`. It is the element that it was in both.

### Internal

- **An issue is open while `main` is failing.** `main-red.yml` opens it when CI/CD fails there and closes it when it passes.
- **The site is published again.** Its stylesheet is made from koan-kit-web 0.33, as its markup already was. Two browser tests that failed now and then wait for the whole of a page, and the one of a redirected visit fails where the pages before it are not forgotten.
- **One formatting check before a push.** The Claude Code hook that ran before a push is gone, because hk's pre-push hook checks the formatting whoever pushes.
- **Cargo dependencies updated.** `koan-kit-web`.

## 0.11.2

### Internal

- **Renovate alone updates dependencies.** Dependabot opened the same updates beside it.

## 0.11.1

### Internal

- **A browser test no longer fails as a list grows.** It took the page for one that had failed to come to rest while a step of its list was on its way.
- **The size of the `<body>`'s attributes is in the reference and is held to it.** They are 27 kB, or about 8 kB gzipped, where the docs still said the 15 kB of 0.3.1, and a test fails once they are no longer what the reference says.

## 0.11.0

### Added

- **`Submission` says which submission of a form a request is.** A browser may send a form again by itself where the connection is cut before an answer comes. Both requests have the same `id`, and another press or another tab has another, so an action that must not be done twice can store it and answer the second as the first.
- **Fields that several addresses have are written once.** A struct under `#[group]` holds them, and each address has a field of that type that says `#[group]` as well. The address is what it would be with the fields one by one, and is read as it would be then.

### Changed

- **A visit to a page of a newer release loads it whole.** A page that was open during a deployment went on with the scripts of the old version and was sent the markup of the new one. A visit to a page whose `<head>` has another version of a script that the document was loaded with is now left to the browser, as is going back to one. A cancelable `datastar-outdated` event comes first, for an application that has something going on.
- **A list that grows with `more` is sent only what is new.** That takes an `id` on the link and on each row, and the server loads the page before it once more to compare the two. Without one on the link, all of the page is sent as before.
- **`Address` no longer implies `DeserializeOwned`.** An address with a `#[group]` has no such implementation, since it is read in pieces. A function that reads an address with serde itself says so, as `A: Address + DeserializeOwned`, and takes any but those.
- **An element is sent alone whatever its `id` is.** One whose `id` had anything in it but ASCII letters, digits and `-_.:`, such as a path or a name with an accent, was sent with all that is around it. Only one with a space, a `"`, a `&` or a `\` in it still is.

### Internal

- **The site is published again.** A page of the browser tests had styles in attributes, which the check of the site's stylesheet refuses.

## 0.10.0

### Added

- **A button in a long list can be a submit only while it is pressed.** As a submit is put in the page, Chrome goes over all the fields of its form, so the rest of a list whose rows open by a button took longer to put in the more of it there was: with 7,000 rows, 0.8 s in all in the example and 3.6 s in an application. Such a button is now written with `type="button" data-press="submit"`, and the `<body>` makes it a submit as it is pressed, with the mouse or a key. It does nothing without scripts. A `type="button"` without the `data-press` is left alone, whatever its `form`.
- **An action can say what it did beside a view.** `(said("Two-step sign-in is off."), Factors { .. })` puts the view on the page and then says the words, in the event that those of a redirect come in. Before, they were dropped from an answer that had a body.
- **`AskedBy` says whether a page is opened, loaded in place or followed.** It is read from a request by a page's `Cx` or by a layer: `Browser` may be sent to a sign-in on another site, `Page` and `Stream` may not, and `Other` asks for no page. Applications read `last-event-id` and `datastar-request` for it, which are how the `<body>` works and not theirs to know.

### Changed

- **What opens in the rest of a long list is there after one round trip.** The rest is asked for beside a visit that leaves the list on the page, and no longer after it. The server loads the page once more for each such visit to the same path, also for one to another order, filter or tab, where the list is another one and nothing is gained.

### Fixed

- **What is typed while a form is on its way stays when it is answered.** An action that redirects to the page it was sent from emptied its form whatever had been typed since, so the next line of a chat was lost if it was begun before the last one was answered. Text that was typed since stays now. What was sent is taken from in front of it where the server has nothing in the field, and stays with it where the field holds what was saved.
- **A page reached by going back several at once is where it was left.** It opened at its top if a page after it had been loaded whole, as with `history.go(-2)` or a long press on Back.
- **What is kept is as it was left while a page is gone back to.** Its fields showed what the server had first drawn until the answer came, which then took away what had been typed meanwhile, and the focus. They say what they did, except where that may be private, as a password or a field with `autocomplete="off"` is, and an element that somebody is in or has typed in stays. One could also stay for good as it was stored, where the page being left had something in its place with `data-ignore-morph`.
- **An action that an attribute of your own posts leaves people where they have gone.** Somebody who had followed a link or gone back before its answer came was taken to the page that led to, or shown it under the address of another. They stay where they are now, as after a form from `form()`, and are told what was done there. Signing out while a link is loading leads to that link's page and not back to the one being left.
- **Going back breaks no Content Security Policy.** A style that a script had set, as `data-show` does, was put back as markup, which a policy without `'unsafe-inline'` refuses and reports. It is set as a script sets it, and that of `<html>` is left as it is.
- **An item that moves from one piece of a long list to another keeps its tick, its text and its focus.** So does one that moves between those and the first of the list. It is known by its `id`, and was drawn again before.
- **What is kept in the rest of a long list is up to date after going back.** A field in it showed what it was first drawn with, and stayed so although the server had something else by then. It stays as it is if somebody is in it or has typed there since.
- **An optional field of an address can be set to what a loop in a template runs over.** `at.near(Some(id))` did not compile there, where `Some` is of a reference to a reference, though `at.page(id)` did. The reference also says how such a field is cleared: with a `None` that has its type, as `at.near(None::<u32>)`.
- **`Back` works where the browser sends no `Referer`.** A form that is sent in place says itself which page it is on, in a header that a `Referrer-Policy` does not take away. Before, the answer led nowhere under `no-referrer`, and nothing told the page that the action was done.
- **Cloudflare's own errors count as a server that is not there.** It answers for an origin that is away with 520 to 524 and 530, and a visit that met one was left to the browser, which ended whatever the page had going on. It now raises `datastar-unreached`, as after a 502, a 503 or a 504.

### Internal

- **The tests ask GitHub for their tools with a token.** Without one a release failed when others had used up the runner's allowance.
- **The site's search puts a section whose heading has every word first.** A long section that has them often enough in its text could come before it.
- **The browser tests leave no Chrome behind.** Each Chrome is in a process group of its own, which is killed whole as its test ends, also by a panic or by Ctrl-C. Before, the processes that Chrome had started went on for minutes, and kept their profile on the disk.
- **The audit installs only the tools it runs.** It asked GitHub for the others without a token, and failed when that was refused.
- **What was typed in a kept field is put back only beside the buttons that it had.** Going back compared the field and its form with what the server had drawn, and not the buttons of the form, which may have become those of another record since. A form that has a style was taken for another one, so what was typed in it was lost.
- **Only `main` can publish to crates.io.** The publish job runs in a GitHub environment that no other branch may use.

## 0.9.0

### Changed

- **`$.rs` is in the reference.** It is the page at every address below its folder, and `sdo` 0.11 writes it into the router.
- **A list whose items change places is no longer sent.** The page is told which goes where, and each keeps its focus, what is typed in it and what is open.

### Fixed

- **A `<details>` that somebody opened stays open through an update.** A visit, a restart of the server and a change to the rest of a list still close it, unless it has `data-preserve-attr="open"`.

### Internal

- **`askama.toml` is read with a crate that is maintained.** The audit refuses one that is not.

## 0.8.0

### Added

- **`askama.toml` is read.** Templates can be in another folder than `templates/`.
- **An application draws the page for an address that leads nowhere.** `nowhere` takes a handler for those that no route has, and for those of a page whose path cannot be read.
- **A parameter can be all that is left of a path.** `{*path}` in `/files/{*path}` holds the slashes too.

### Changed

- **The README says why.** It begins with what a change costs, and says what is different from a page wired by hand and what the crate does not suit.
- **A `bool` in a form is `false` when its box is not ticked.** It was refused with a 422 unless it had a default. A box that is ticked needs no `value="true"`.

### Internal

- **mise asks GitHub for the releases of our own tools.** Its index of versions can be hours behind, which had CI run an `sdo` from before the one it needs.
- **The site's tests ask GitHub for their tools with a token.** Without one they failed whenever others had used up the runner's allowance.
- **The site serves a bookshop beside the to-do list.** It is an example of a website over a GraphQL API, and runs in the same process as the site.
- **The site shows the to-do list itself where the README has pictures of it.** Its first page has two more live windows further down.
- **A release moves only the site's own packages in its lockfile.** The published askamastar is there too, for the bookshop.

## 0.7.1

### Changed

- **The examples and the docs have a file for each page, and `sdo` writes the router.** `/albums/{id}` is in `routes/albums/$id.rs`, with whatever is done there or with an `-actions.rs` beside it, and sandō writes `routes.rs` from the files as TanStack Router writes its route tree. [Files](https://docs.rs/askamastar/latest/askamastar/reference/index.html#files) has the names and what a file has in it. The crate asks for none of this, so an application that is laid out otherwise stays as it is.

## 0.7.0

### Added

- **A build is told which pages it can draw ahead.** A page that is asked for with `sando-prerender: true` answers with the same if it is the same at every time and for everyone, and otherwise says why it may not be: its address has a search, it or a part of it says when it changes, its `Cx` may read who asks, or something on it posts or is asked for later. sandō writes those that can be into the program, or beside a Worker. [Prerendering](https://docs.rs/askamastar/latest/askamastar/reference/index.html#prerendering) has the rest.

### Changed

- **`askamastar-page` is the address of the first page.** The header was empty for an application at the root of its site, and a host that is told of headers in a file, as Cloudflare is in `_headers`, has none that are. A page that is served as a file can have it now, and is shown in place. A page that is open while the server is upgraded loads the next one whole.

### Internal

- **Templates are formatted with askama-analyzer 0.9.0.** What they render does not change.
- **Tests hold with the templates' new line breaks.** They matched markup within one line.
- **The site's development task runs sandō 0.6.0.** A build error stays in the open page when the page next updates itself.
- **The README and the reference point to `sdo new`.** It writes an application to start from, with what it takes to run it on Cloudflare Workers or Kubernetes.

## 0.6.0

### Added

- **An application runs on Cloudflare Workers.** On `wasm32-unknown-unknown` the clock, the timers and what is random are JavaScript's, with nothing to turn on. [Where it runs](https://docs.rs/askamastar/latest/askamastar/reference/index.html#where-it-runs) has what differs there.
- **Pages are told of changes made in another process.** [`Topics::redis`](https://docs.rs/askamastar/latest/askamastar/struct.Topics.html#method.redis), with the feature `redis`, passes the names of topics through a Redis or a Valkey, for an application that runs as several processes. [`Topics::shared`](https://docs.rs/askamastar/latest/askamastar/struct.Topics.html#method.shared) does the same over any other channel.

### Internal

- **The site's code has the colours of Monokoan.** They are those of the [theme for editors](https://github.com/radiosilence/monokoan-themes): red keywords, mint functions, yellow strings, purple literals, cyan types and orange parameters. Literals and parameters have a colour of their own now.
- **The site runs under `sdo dev`.** `mise run dev` rebuilds it as the crate, the docs, the examples or its own sources change, and shows each change in the open pages.
- **The stylesheet compiles once for each change under `sdo dev`.** Linking the web kit into `site/styles/` was itself seen as a change, so it compiled without end.

## 0.5.0

### Added

- **A search form can stay on the page.** With `data-visit="stay"` beside what `Address::form` writes, it leaves the page scrolled where it is, as a link written with `stay` does. A button in each row of a list, with a `form` attribute, opens the row by it, and is the same whatever else is open.
- **A long list stays where it is when something in it opens.** A link that stays on the page leads to another address, so the rest of a list was taken off and sent again, and the place in it was lost. The link to the rest can now say which list it is, with a `data-list` beside what `Address::rest` writes. While that is the same, the list stays, only the pieces that differ are sent, and going back over several such links has each as it was left.

### Changed

- **A button that is not in its form is `aria-busy` once it is pressed for a search, and the form is not.** After a link or a form that leaves the rest of a list on the page, what was pressed is so until that has come as well. A stylesheet that shows `a` and `form` while they are busy may want `button` too.

### Fixed

- **Pressing a link again asks again for the rest of a list that failed to come.** Only its own link did.
- **Going back to a long list is at the right place where its pieces have a padding or a border.** Each that was out of sight came back higher by as much, so what was in the middle of the list ended up further down.
- **A page with a long list that is loaded again right after a link that stays is still where it was.** The history had how far down the page was, and not how long, until somebody scrolled.

### Internal

- **The documentation of `Address::rest` says what the version of a list has to cover.** That is all that the list is ordered or narrowed by and that its address does not say, such as the plays for what was played lately. A random order needs its seed in the address.

## 0.4.0

### Added

- **The rest of a long list comes by itself.** A page draws the first of a list, and a link to all of it that is written with `Address::rest`. The rest is then asked for once the page is shown and put in piece by piece, so that a press is heard meanwhile. Only the pieces that the page does not have are sent, and going back finds the list as it was left.

### Changed

- **A field of a search can no longer be called `rest`.** It is now a method of every address, which such a field would hide, so `#[get]` refuses the struct as it compiles. Another name for the field mends it, and changes the name in the address as well.

## 0.3.5

### Fixed

- **A long list stays where it was left each time somebody goes back to it.** From 0.3.4 on, Chrome scrolled a list that was shown at once by itself as well, and some moved up a little with each visit. A page that is loaded again is still where the browser puts it.

## 0.3.4

### Fixed

- **Going back shows the page at once.** The page that was being left stayed in sight until the server had answered, and could jump to its end meanwhile. Pictures that had loaded were then drawn a moment after the rest. The last eight pages are shown as they were left now, and changed where they are different once the answer comes. A page loaded whole, as after signing out, starts with none of them, and a visit that is redirected forgets them.

## 0.3.3

### Fixed

- **A list that has grown stays as long as it is when an action leads back to it.** A button of Datastar's own, such as koan-kit-web's, that was pressed before the list grew and answered with `Back` led to the address from before, so the page became short again, at its top, with another entry in the history. An answer that leads to an address the page had while its list was shorter is now taken for the one it has, which also holds for an action that redirects to the list itself.

### Internal

- **The site and the figures have the look of kōan's web interface.** The site is drawn with koan-kit-web, its code is coloured, Askama's tags included, and the figures follow it in the dark and in the light.
- **What has just changed on the site's list can be read as easily as the rest.** Its text was at 3.5 to 1 on the ground that it is lit with, and a test now holds that moment and measures it.

## 0.3.2

### Fixed

- **A press shows at once.** The link or the search form that was pressed is `aria-busy` until its page comes, for a stylesheet to show. Only the `<body>` was, so on a slow connection a press looked as if it had not been taken.

### Internal

- **The costs in the docs are those of 0.3.1.** The `<body>`'s attributes are 15 kB, or 5 kB gzipped, which a first load has over the same page wired by hand.
- **`cargo bench --bench clicks` times a click among ten thousand rows in Chrome.** The reference's times are now those it gives, and what an open page takes in memory was weighed again at 0.3.1.
- **Git hooks shared from repo-tools.** `hk.pkl` replaces `lefthook.yml` and amends the hooks every Rust repository uses, so a fix to them reaches this one without a pull request. Commits now set unstaged changes aside while formatting, and check staged workflows and scripts with actionlint and shellcheck. Run `mise run setup:hooks` to install them.

## 0.3.1

### Fixed

- **What somebody types stays where somebody else changes the same thing.** Datastar writes a field's new value over whatever is in it, so a title that was being typed was gone as another window renamed the same thing. In an action's form the text stays now, with the caret where it was, until the form is answered. Whoever saves last has it their way.

### Internal

- **A to-do list as an example.** `examples/todo` is a list that two people share while they move house, made of parts, with a price that takes two seconds to come and holds nothing up. `examples/one_page.rs` is the same list as one page.
- **The site runs the to-do list, one for each visitor.** A list belongs to a browser, which has a number in a cookie, and is dropped an hour after it was last looked at. The first page has it open twice, in a room that `site/scene/` draws by day and in the evening.
- **The README and the docs are told with a to-do list.** It is an example application, and is said to be one before anything else. `examples/kitchen` is gone: `examples/todo` shows all that it did.
- **The name on the site's first page is in the sun.** The window that lights the room has larger panes, so that its bars fall beside the letters.

## 0.3.0

### Added

- **A view can be written inside another.** `{{ card }}` is its markup where `card` is a struct under `#[view]`, drawn as part of the page, so an application needs no trait of its own to draw it first. A handler can answer with one too, for a part that is loaded once the page is up.
- **`Back` is an answer by itself.** A handler that leaves the person where they are returns it, with no other address to name. It is a redirect to the page they were on, or a 204 if the browser did not say which that was.
- **An action can say what it did.** `(said("Banned them"), back)` answers as `back` does, and the page hears the words in a `datastar-fetch` event of the type `datastar-said` once the page the answer leads to is shown. It is for what no page shows, and used to be lost.
- **A page for what is not there.** `load` can fail with `instead(StatusCode::NOT_FOUND, view)`, and that view is drawn in place of the page, in the site's layout and at its own address. A link that leads there shows it in place, and an open page whose subject is deleted ends on it. Such an address used to answer with the browser's empty page, or with a 200.
- **A part of a page can be loaded, drawn and sent by itself.** `Part` is for a view that says which one it is, how to load that one and what it follows, and a page or another part writes it like any other value. A change to one row of a list reads that row, draws it and sends it, where it used to read, draw and compare all that the page shows. What is inside what is found as the page is drawn, through any component or filter that writes its block where it goes.
- **`Topics` tells the open pages what changed.** It goes beside the data, with a type of the application's own for what there is to say, and `changed([Topic::Job(7)])` reaches the pages and parts that follow that and no others. `every` follows the time.
- **A tutorial, and how it works.** The one builds a kitchen's screens, from a page that is loaded whole at each change to parts that each cost their own query. The other follows a change from the press to the screen, with figures.
- **A reference, and an example with its code.** What an address, a page, a part and an action can do has moved from the README to `askamastar::reference`, and `examples/albums` runs what it shows. The guide begins with one page written by hand and with askamastar.
- **A logo.** Five slips of paper on a spike make a star, and one of them is red. It is in `docs/logo.svg`.
- **A site.** askamastar.radiosilence.dev has the README, the docs and this changelog, and runs the kitchen example beside them, with what each press asks of its database and sends to the page.
- **An application can be at a path of its site.** `Router::new().page::<Album>().under("/music")` serves it there, and every address that is written while it answers begins with `/music`: in a page and what it is sent later, in a redirect, by a handler or a layer. Until now an address led to the root of the site, so an application that a proxy serves at a path could not use the crate.
- **A server stops gracefully while pages are open.** `open_until(stopping)` on the router ends their streams as the application begins to stop, where `with_graceful_shutdown` waited for each of them. A browser opens its stream again by itself.
- **How a page is tested, open pages included.** `askamastar::reference` says which headers an open page asks for its changes with and what comes back, and has a test that reads one.
- **A page can stay where nothing answers a visit.** While the server is away or a phone has no signal, a link leads to what the browser shows then, which ends whatever was playing on the page. A listener for the new `datastar-fetch` event of the type `datastar-unreached` can call `preventDefault`, and the page stays as it is, also where somebody went back.

### Changed

- **The reference says how a field finds its place.** One that the path names is in the path, and the rest are the query or the form. It also says that a value the server changes takes the place of what is being typed there.
- **A view's template has to be one that Askama escapes.** `#[view("note.txt")]` no longer compiles: a view is written into another as markup, and nothing in that one would have been escaped. `.html`, `.htm`, `.svg` and `.xml` are, with or without `.j2` and its like after them.
- **`Changes` is a type of its own.** It was a boxed stream. A stream of an application's own becomes one with `into`, and several are joined with `or`.
- **The README is an evening in a kitchen.** Each thing that happens in it is one thing that the crate does, with a picture drawn from a run of `examples/kitchen` and the code for it.
- **A page is loaded once as it opens.** Its stream goes on from what was loaded to show it, where it loaded all of it again to find what had changed since. That is kept for ten seconds, for a browser that has the same cookies and `Authorization`. `Page::Cx` is kept as long, also for a page that nobody follows, so it holds nothing that there are few of, such as a connection to the database.
- **`Page::changes` answers `Changes`, and not an `Option` of one.** `fn changes(&self, app: &State<App>) -> Option<Changes> { Some(watch(app.changed.subscribe())) }` becomes `fn changes(&self, app: &State<App>) -> Changes { watch(app.changed.subscribe()) }`, as a part has it. `None` was a second way to say that nothing changes the page, which `Changes::default()` says where only some of its addresses do.
- **What a newcomer had to search the documentation for.** The reference has the two ways to refuse a form beside each other, with what each is without scripts, and a table of the queries that `live` and `into_live` take. The tutorial shows its imports, and the site names the commit that it describes.
- **A page whose stream has lasted its minute is sent what has changed since.** The next stream began with the whole page if anything on it had changed in between. What it showed is kept for ten seconds and compared with the page as it is loaded for the new stream. A page that nothing can change any more is told so and asks for nothing more, where it was loaded again a second later and every forty seconds from then on. It and its parts are asked for their `changes` once more before that, so what waits for one thing, as with the first item of a stream, answers `Changes::default()` once it has it.

### Fixed

- **An element is not sent alone if its `id` is on the page twice, wherever the other one is.** One in a drawing, a `<pre>` or a `<template>`, or on an element whose end is left to be implied, was not counted, so the browser could change that one in place of the element that had changed.
- **A button that was pressed keeps the focus.** If the page showed what the press did before it was answered, and the form posted something else from then on, the button was replaced and somebody using the keyboard was back at the top of the page.
- **A stream of changes may begin to listen as it is first polled.** It is polled just before the page is loaded, so one made with `stream!` tells of what changes while the page loads. What it says at that moment is not a change, so one that starts with the value there is, as `WatchStream::new` does, no longer has the page loaded twice.
- **A live page stays when its server stops as an action is answered.** The page asked for itself to show what the action did, and was left as the browser's error when nothing answered. It is kept now, and its stream shows that once it is answered again.
- **A page that follows only what can no longer change shows what an action on it did.** One whose stream was over as it opened, or that followed a list of no topics, counted as one that is told of its changes, so the action was not followed by a load.
- **An action whose answer cannot be drawn says so to the application alone.** What the crate says of that, "This page could not be drawn.", was told to the person as if the handler had said it.
- **A form is another thing's wherever the field is that says so.** What was typed in a form is put back as the server wrote it once the form posts another hidden field. That was seen of fields inside the form and not of those that belong to it by `form="…"`, so what was typed for one thing could be posted for another.
- **A form with nothing ticked has an empty list.** A `Vec` in a `#[post]` that the form sent nothing for was refused with a 422, so an action could not say that something has to be ticked. It is empty, as it is in an address.
- **A form whose fields have an `id` is still the same one once the page is drawn anew around it.** Where an element around it had got another `id`, a password stayed in its field after it was saved, an action that failed did not say so on its form, and a search that was being typed was not made. What was typed for one thing could also be posted for another. A field now keeps it only in a form that posts what the one it was typed in did.
- **A choice that is left empty is `None`.** An `Option` of an application's own type in a `#[post]`, such as an enum, was refused with a 422 where its field was sent empty, so `<option value="">` could not say that nobody was chosen. A type that an empty text is a value of, as it is of a `String`, still has that. A list in a `#[post]` can have a default from serde again, of its own or of the whole struct.

### Internal

- **The browser tests wait a minute for Chrome to start.** The first ones on a CI runner could give up on it, which held up a release.
- **The site's stylesheet is in eight files.** Each is about one thing, such as what hangs from the rail or what is read, with one declaration to a line. `site/src/assets.rs` joins them, so a page still asks for one.
- **An open page of the site is sent its changes compressed.** Each event is passed on as it is sent, and one that repeats what was sent before costs a few bytes. It is gzip, which keeps little for each open page. The reference has the lines that do it, and what each encoder costs.
- **The site and the README's pictures can be read on a phone.** The story's six pictures are drawn a second time for a narrow window, with their parts under each other. What a press asked and sent is printed over the rail where the printout is out of sight, and how long a ticket has waited is no longer on it.
- **The last that a stream said before its page connected is shown.** A page goes on from what was loaded to show it, and one whose only stream spoke and ended in that moment was answered as if nothing had changed.

## 0.2.1

### Added

- **A failed action says why.** Plain text that a handler answers an error with is the value of the form's `data-failed`, and the `text` of the `error` event a component can listen for. It used to be dropped.
- **A guide to moving an application here.** `askamastar::guide` has code from séanced before its move beside the same in a small example, and what the move did and did not save.

### Changed

- **The README says what askamastar is for.** It has one live page written by hand and with askamastar, what differs between them in use, and when a part of a page needs `keep`.

### Fixed

- **What is typed stays on its page.** Text in a field of a `keep` element, or of no form, could follow a link to another page that draws the field the same, and be saved there. A kept element is now new on another page, with its `data-init` run again, and a field in no form is as the server wrote it, as those in forms were. One with a `data-bind` still says what its signal holds, and one in an element with `data-ignore-morph` is left alone.
- **A restart is not told of as a failure.** The `<body>` of a live page has the `data-reopen-url` that marks a stream which opens again by itself, so that a listener which reports failed requests, such as koan-kit-web's `Flash`, leaves it out while the server restarts.
- **A form in a part drawn before its page posts in place.** A part drawn in `load`, or by a handler for a region that loads by itself, is drawn as the page's own template would draw it. Its forms used to leave the page to post, and its links never had `aria-current`.

## 0.2.0

### Added

- **Tabs and lists that go on.** `at.days(30).stay()` writes a link that changes part of the page being read: the page stays where it is scrolled to, keeps what was typed, and Back undoes it. `at.shown(at.shown + 50).more()` writes one at the end of a list, which is followed as it comes into view and takes the place of the address in the history. A component that writes its own `href` passes on `data-visit="stay"` or `data-visit="more"`. `stay` can also be on an element around the links. `stay` and `more` can no longer be fields of a search.
- **An action can tell which page it was asked for on.** `back.at::<Album>()` is that page as an address, if it is one of those, so an action that deletes what is shown can lead to something else, and leave any other page where it is.

### Changed

- **Every link to the site is followed in place.** A plain `<a href>` or a form that searches, such as one a component library writes, no longer needs `data-visit`, which `link` and `form` have stopped writing. Links with a `target`, a `download`, a fragment or `rel="external"` are left to the browser. A link that was left out on purpose, such as one that signs somebody in, needs `rel="external"` now.

### Fixed

- **What was typed on one row is no longer posted for another.** A form without an `id` is matched by where it is on the page, so when a row above it went, or a link changed the rows, the text typed in it stayed there while its action became the next row's. A form whose action, hidden fields or buttons change is now as the server wrote it.

## 0.1.1

### Added

- **`afresh` has the browser load the page an action leads to.** It is for signing somebody in or out where a session layer sets the cookie, which askamastar cannot see: `afresh(Redirect::to("/"))`. Nothing typed, opened or kept on the page the action was sent from is left.
- **Elements that are the browser's.** `askamastar::keep("sheets")` marks an element that is left alone while its page is open, such as one holding a dialog that has been opened or a message a script raised. It is not compared, so something different each time it is drawn, such as the time, no longer has the whole page sent at every change.

### Security

- **Only a page of the site is read in place.** A link with `data-visit`, or an action's redirect, that led to a file somebody had posted gave that file to Datastar, which ran a script, took JSON for signals and took HTML or text for changes to the page. An address that redirected to another site did the same with what that site answered. A page now says that it is one in an `askamastar-page` header, which a proxy has to let through, and anything else is left to the browser with no more than its headers read. A visit no longer sends the page's signals in its query. Every application on 0.1.0 that serves what people upload, or that redirects to an address it was given, should update.

### Changed

- **An action that sets a cookie has the browser load the next page.** It was read in place, where what one person had typed or opened could stay for the next. An action that sets one for something else, such as a theme, now returns to the top of the page too, and what was typed elsewhere on it is lost.

### Fixed

- **A page is not left inert by a dialog it closed.** An update or another page that took the `open` from a modal `<dialog>` left everything else on the page unable to be pressed until it was loaded again.

### Internal

- **Browser tests.** `mise run browser` checks in Chrome what a browser does with a page: links, the history, searches, actions and reconnecting. CI runs it on every change, in place of a list to work through by hand.

## 0.1.0

### Added

- **A page's address is a struct.** `#[get]` makes a struct the address of a page: its fields are the path's parameters and the search, axum reads it as an extractor, and it writes its own links and search forms, leaving out what is at its default.
- **A page is drawn one way.** `Page` loads and draws what is at an address, and that answers a browser, a link followed in place and an open page whose data has changed. The two drawings are compared by the elements that have an `id`, so an open page is sent the row that changed, was added or was removed, and not the list.
- **A form posts to a struct.** `#[post]` makes a struct what a form says and where it goes. It works without scripts, Datastar posts it in place, and the page goes where the answer redirects, on the site or off it. `Back` leads to the page the form was sent from. A POST from another site is refused.
- **Routes are read off their handlers.** `RouterExt` puts pages and handlers on axum's `Router` with the path taken from the type, so it is written once.

### Internal

- **Benchmarks against the same pages wired by hand.** `cargo bench` measures what a load, a live update and an action send and cost beside plain Datastar, on an ordinary page and on one of ten thousand rows.
