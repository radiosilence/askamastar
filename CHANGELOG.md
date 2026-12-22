# Changelog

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
