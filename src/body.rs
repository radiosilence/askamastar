//! What the browser is given: attributes, and Datastar to read them. There is no other script.

use std::fmt::Write as _;

use askama_datastar::{Html, script};
use axum::http::HeaderName;

use crate::here::{Drawing, here};
use crate::open::Asked;
use crate::under::{first, start};

/// Where [`RouterExt::datastar`](crate::RouterExt::datastar) serves Datastar.
pub const SCRIPT: &str = "/datastar.js";

/// Datastar's script tag, for the layout's `<head>`: `{{ askamastar::head() }}`.
///
/// A page keeps the script it loaded when it is redrawn, since a second one would be a second Datastar.
#[must_use]
pub fn head() -> Html {
    let (start, url) = (start(), script::url(SCRIPT));
    Html::trusted(format!(
        r#"<script type="module" src="{start}{url}" data-ignore-morph></script>"#
    ))
}

/// The header of an answer that is a page, by which a visit knows it from anything else at an address of the site. It says
/// which application's, by the address of its [first] page.
pub const PAGE: HeaderName = HeaderName::from_static("askamastar-page");

/// The version of the page, filled in once it is drawn. Askama escapes `"` in text, so this is found only where
/// [`body`] put it.
const SEEN: &str = "data-seen=\"\"";

/// Everything after the address and the version, the same on every page. A page shown in place should be no worse than
/// the same page loaded, which is what most of this is for. No address is written into an expression.
///
/// `data-init` gives the element its functions:
///
/// - `visit` reads an address in place, after a click, going `back` in the history, or `typing`. The visit before it is
///   given up, so the last one asked for is the one shown, and the page being left is no longer followed. A visit that
///   brings no page, as when a login elsewhere or a file answers it, is left to the browser. One that an action's answer
///   led to the page shown is not, if that is live: the server may have stopped since, and the browser would have nothing
///   to show, where the stream says what the action did once it is answered again. For the same reason a page `stays` if
///   nothing answered and something on it says so.
/// - `store` keeps the last few pages that were left, as they were, and `recall` puts one on the page while a visit
///   `back` asks for it, so that going back is not a wait with the wrong page in sight. The server's answer then
///   changes what is different. A picture that had loaded is drawn with the rest, not a moment later as a lazy one is.
///   A dialog is closed, and nothing is on its way. What is kept is as the server drew it, which `note` has, and `fill`
///   notes what its fields said. A field is known by its `id` and its name, where there are as many of those in what
///   was drawn. It, its form and the buttons in that are to be as they were drawn, but for what changes as they are
///   used, since a patch may have made it another row's, whose action is in an attribute of one of them. Nothing is
///   noted of a field that may be private, as it, its form or its type says, now or as drawn, nor of one that is on its
///   way to the server. `recall` sets that as somebody typing it would, so the server's is still what the form is
///   `reset` to. Datastar does not compare what is kept, nor what the application has it ignore, so what came with the
///   stored page is `old`: it goes as the answer is put on the page, which brings its own, unless somebody is in it or
///   has typed there since. What Datastar ignores on both pages, such as a player, has been there all along. The pages
///   are in the memory of this document, so what loads another forgets them, as signing out does. So does a visit that
///   is redirected, which one that signs somebody out by a link may be.
/// - A Content Security Policy refuses a style in markup, and not one that a script sets. So a stored page has the
///   styles there were in `data-left-style`, and `recall` has them set as a script does before anything reads where
///   things are, or what has a transition would move. That needs no telling who gave an element its style: one that the
///   policy refused as the server wrote it was never there, and is not put back. Nor is one put on an element that
///   preserves the style it has. The root's is not stored, and is left as it is while the page is put back. A script
///   has it say something of the window, such as how high the keyboard is, which may be another height by then. What is
///   kept has the style that `note` found on it.
/// - `press` has what was pressed for a visit say that it is `aria-busy` until the visit ends.
/// - `read` asks for the page and hands it to Datastar as an answer to a `@get` of its own would be. Datastar is not
///   asked to read it, because it acts on whatever comes: it runs a script, takes JSON for signals and anything else for
///   events, and an address may lead to what somebody has posted. Only what says in [`PAGE`] that it is a page of this
///   application is read, and of anything else no more than its headers. Another application of the site has scripts of its
///   own, which would not run here. Its status does not matter, since a page may say that something is
///   not there, except to a list that `grow`s, whose place that page would take. An address that leads to another site
///   is not read at all, since that could say the same. Nor is one that leads back to the page shown, which a link that
///   signs somebody out may do: the page would stay as it is, with what they typed and opened, so the browser loads it.
///   It is not stored either, since going back could then load what one person was sent for the next. It brings whether
///   the server is `absent`, which a proxy in front of it may say, and Cloudflare with statuses of its own. A request that fails says nothing of the kind, since
///   it does so too where the address leads to another site, so the server is asked for the script that the page has
///   already. It is given five seconds, or as long as it takes in a browser that cannot join that limit to
///   the visit's own.
/// - `outdated` is whether the page that a visit brings is for the browser to load, since it has another version of a
///   script than the document was `loaded` with, as after a deployment. That is noted before anything is put on the page,
///   and not again when Datastar runs `data-init` anew because it has changed: a patch changes what the `<head>` names and
///   not what has run. A script is the same one, `unversioned`, whatever the `v` in its query, a query that is a value
///   alone, and the hash in its name: eight or more digits of base 16, or the eight characters that Vite writes, which are
///   told from a word by their capitals and digits. One that the document does not have in any version is only another
///   page's. It asks nothing of a visit that does not leave the page, where what was typed would be lost, nor of a stream.
///   The next that leaves finds the same. What is `left` is the page from before `recall` has put another there. `read`
///   then gives the address that a redirect ended at, or else the one that was asked for, which may name a place on the
///   page. That is what `load` has the browser ask for: as it is for a page gone back to, so
///   that it keeps its place in the history and, `whole` being so, where it was scrolled to.
/// - `random` tells one submission of a form from another. The browser may send one again by itself, with the same headers.
/// - `stays` tells of a visit that nothing answered, and is whether something that heard it has the page stay. Going back
///   has by then changed the address, also for a link that was pressed before the page came, so the browser is taken to the
///   entry that the page had, which `mark` keeps, or given another if that has gone since. Where a browser cannot say
///   which it is, there is no staying.
/// - `follow` keeps the page's stream open, saying in `Last-Event-ID` which version the page has, and with the page's
///   ticket which of those that are kept it is. Datastar opens it again when it ends, with the version the last
///   event brought, unless that said that it is `over`: nothing on the page changes any more. It returns nothing, since
///   what waits for a visit would otherwise wait for the stream.
/// - `told` is whether the page's own stream shows what an action did, so that an answer leading to the page the person is
///   on needs no visit. Not when that is told only of the page's parts, is between tries, or has been quiet for longer than
///   its heartbeat. Nor where what was sent is `ahead` of more, since that stream may say only later what the field holds.
/// - `leave` goes where an answer says. An address that the page had while its list was `shorter`, as for an action
///   sent before the list grew, is taken for the one it has now. If the answer is `afresh`, because it set a cookie or
///   was a whole page, the browser loads it. The page may have been somebody's who has just signed out, and nothing they
///   typed, opened or were sent should outlast that, which only another document is sure of. It is then `gone`: nothing
///   is read into it, and it is loaded again if the browser brings it back as it was. A person who had moved on
///   meanwhile stays where they are, loaded again.
/// - `goes` is what the answer to an action comes to: `leave`, unless the person has gone elsewhere since it was sent:
///   followed a link, gone back, typed a search, or been taken to another page. What the action said is then told of
///   where they are, or are leaving. An answer that is `afresh` has that page loaded again, or the one on its way. A
///   visit `counts` as it is made and not again as its page comes, since what was pressed in between was pressed after
///   it. An action that an attribute of the application's own posts is known by what posted it, which has `asked`. The
///   `<body>` may be that, and asks for the page's stream as well, which is no action.
/// - `say` tells of what an action [`said`](crate::said()) it did, in the event Datastar passes on from an answer that
///   says only that. `leave` does so once the page the answer leads to is shown, since what listens on this one, and
///   what that would show, may go with it. Where the browser loads the page there is nothing left to tell. The words are
///   the event's data, and are in no markup and no expression.
/// - `send` posts a form for [`Action::form`](crate::Action::form), once however the connection fares, and then goes
///   where the answer `goes`. A visit that only shows what another form did is not going elsewhere. Datastar checks the
///   form again, whatever `formnovalidate` said to the browser, and never finishes with one it will not send; the browser
///   has checked what it should by the time a form submits, so it is told not to. It would also give up a form for another
///   sent to the same address, which may be another row's. It says which page the form is on, for [`Back`](crate::Back).
/// - `next` leaves in a form whose answer led somewhere the text that was typed `since` it was sent. The rest of it is as
///   the server wrote it. Text may have been typed behind what was sent, which is then `ahead` of it in the field. If the
///   server has nothing in that field, it is for one thing after another, and what was sent is taken out. The caret stays,
///   but in a kind of field that does not say where it is. If it has something, that is what was sent, and what was typed
///   is more of it. The `input` listener notes which fields were typed `on` in, and which of them have begun with something
///   else since, so that nothing of what was sent is in them. Until the page that the answer led to has been `shown`, a
///   field may have nothing in it only because the page is as it was, so all of it stays if that never came.
///
/// - `press` marks what was pressed for a visit: a link, a button that is not in its form, or the form. The mark is taken off
///   as the page is there. Where a visit left a list on it, it is once that has come as well. A press that `comes` while any
///   does, on the same link or button or to where the page is, would only have it start again. A form that is sent again
///   may be for something else.
/// - `hold` has Datastar leave alone what is [kept](crate::keep()), which it does to an element that says so both on the
///   page and in what is sent. It would drop a patch to something inside as well, so the page says so only while
///   something that has that kept element in it is put on the page, which `guard` sees to. Another page brings its own,
///   so what this one kept is taken off before that is put on: Datastar changes a field only where the markup differs,
///   and two pages of one kind may draw it the same. A visit that is `near` stays on its page for as long as it leads
///   to the same path.
/// - `shut` finishes closing a `<dialog>` that was the modal one when an update took its `open` away. The browser still
///   has everything else on the page inert, and nothing in sight to close.
/// - `order` moves what has another place in its list, by the `id` of each and of the one it goes beside. It is the element
///   that is on the page, so it keeps its focus, what is typed in it and what is open, where the browser can move one
///   without taking it out. Nothing moves in what Datastar ignores, as it changes nothing there. The space that
///   was before it goes, and there is some between it and the other, unless they are `close`.
/// - `look` has `eye` tell when a link to [`more`](crate::Address::more) is near the window, which it does again of one
///   that was there already, and the list `grow`s. Each address is asked for once without a press: `spent` has those
///   that were and not those given up, so one that fails, or brings no further one, is where it ends. So is one that
///   leads to another path, such as a login, which is for a press to show. Nothing is asked for while a visit is on its
///   way, a search is being typed, or a form is `waiting`: its answer may name the page as it was when it was sent. A
///   press asks again, and leaves a visit that fails to the browser as any other does.
/// - `from` has a step of such a list say at which address and version the page is, for the server to send what
///   differs. Not where a link to `more` has no `id`, since all of the page would be sent anyway, where the page has
///   the rest of a list, which is by its address, or where what is kept is of a page that was gone back to and waits
///   for the server's own. `play` does what such an answer says, all of it before anything is drawn. Its last event,
///   `datastar-at`, has the address, the version and the stream that the page has with that, and from there it is a
///   page that came whole. What an action has changed on the page meanwhile is not in it, so `read` asks again then.
///
/// Where the page has a list whose [`rest`](crate::Address::rest) comes by itself, the link to that gives the element a
/// `rest`, which `src/rest.rs` describes. It is told before a patch and after it, as the page is left, scrolled or
/// followed, and when its link is pressed. Its element goes before a page of any other address is put on, since what is in
/// it was the list of the address before. It stays only where a visit is `near` and the page has the same list.
///
/// And the listeners, in order:
///
/// - A `type="button"` that says `data-press="submit"` is made a submit before the browser acts on a press of it, whatever
///   else hears that, and is a button again after it, if it still says so. So the rest is the browser's: which form it is
///   of, that a disabled one does nothing, and who the submitter is. It counts at any time for what its form `posts`, and
///   is a button in what the page `store`s.
/// - Links and searches become visits, whoever wrote them, where the address is `ours` and nothing about them asks for
///   the browser. An address with a fragment is not one, since a visit does not go down to it. Nor is a link that is
///   being written, or one with a control in it that was what was pressed. A letter typed into a live form gives up the
///   visit under way at once, so an answer never puts back what the field held before it; `typing` is that form until
///   its search is sent, and a visit anywhere else forgets it.
/// - Going back shows the page as it was left, at once where that is `store`d, `y` down it, which is kept in the history
///   as the page scrolls. The browser is not to scroll as well, which Chrome does once the page is there, to a place of
///   its own in it. That is said of each entry as it is left, and taken back as the document goes or while it is out of
///   sight, since a page that is loaded again is the browser's to scroll. An entry that was left in place still says so if
///   another document loads it, as a jump past a page that was loaded whole does, so `data-init` scrolls to its `y`. Going
///   back from a fragment is scrolled here too; pressing one has no `y` yet. Going back and forward again before the page
///   came is staying. A page that is `gone` is not shown as it was left.
/// - Before Datastar acts on an answer: an error that came in an event, for the `text` it has to say, is made the one
///   Datastar would have told of, so that whatever listens for those hears both. What an answer to a form says is noted
///   for `send`, with the words beside it, a whole page being what a login in front of the action answers with, which
///   the page's own address leads to as well. Where an action posted by an attribute of the application's own says to
///   go, the page goes at once. A visit's page that is not one of these is dropped, for the browser to load.
/// - After it has: a whole page brings its address in `data-at`. If that is another, the history and the scroll go
///   there, no popover is open, and every form, and every field that is in none, is as the server wrote it, not as the
///   page before left the same element, unless the visit `stays`: it was typed, or is `near`, to the same path with
///   something else searched for. One still waiting for its answer gives its place, and what is in it, to a copy, so that
///   the answer is not taken for the copy's. A field bound to a signal is left to say what that holds. One in something
///   the application has Datastar ignore, such as a player that goes on from page to page, is not the page's. A live
///   search is as the server wrote it after any visit to where a link leads, the address being all that is searched for.
///   Part of a page leaves it at no version `data-seen` can name. Datastar knows the version for the stream it has open;
///   one opened afresh asks for the whole page. A page that is no longer live ends the stream that brought it, which
///   Datastar would open again.
/// - Whatever is put on the page, what was typed in a form stays only in one that `posts` the same: by its action, its
///   hidden fields and its buttons that have a name, wherever those are. Datastar matches what has no `id` by where it
///   is, so the form of one row can become the form of another. It also takes a field that has an `id` to wherever that
///   is now, out of its form if need be. What was typed for the one would then be sent for the other. So the forms are
///   `settle`d. A field stays as it is where the form around it now posts what the one before did. Anywhere else it is as
///   the server wrote it: by the browser's own `reset` of the whole form, or by itself where the rest of that form is to
///   stay. The first form that posts the same is the form from then on. That it is being typed in, is on its way or has
///   failed is told of it, unless it has that of its own, and the element it had is `free` of it. Only what was `touched`
///   is compared: typed in, sent, or failed. A page may have a form in each of thousands of rows.
/// - What the page's stream or a visit says in a field of an action's form is not written over text that somebody `typed`
///   there and has not sent, so whoever saves last has it their way. The field is `deaf` while the page is patched: a
///   `value` of its own hides the element's, so Datastar writes nothing, and the caret stays. It is the same field as
///   before by its `id`, or by a name that no other of its form has, in a form of the same names: they may say its place.
///   One that has come to be another, or that nobody can type in any more, `hear`s what the server says in it, if its name
///   or that is something else than before. Otherwise a signal it is bound to is told again what it holds, which another field of
///   that signal may have changed. What answers a press is written, as by a button that fills in the field. What was sent
///   is the server's to say once that is answered, if it did not fail. So is what a form holds as an attribute of the
///   application's own asks for something from inside it, which may have sent it. A choice always is.
/// - A stream that has said nothing for 40 seconds, against a heartbeat every 15, is taken for lost.
///
/// A form's fields hide its own properties of the same names, and a field may be called `dataset` or `reset`. So nothing
/// is read from a form by a name that a field in Rust could have.
const ATTRIBUTES: &str = concat!(
    r#" data-init="el.moves = el.waiting = 0; el.sent = new WeakMap(); el.spent = new Set(); el.touched = new Set(); el.typed = new Set(); el.shorter = new Set(); el.here = () => location.pathname + location.search;"#,
    r#" el.tell = field => field.dispatchEvent(new Event('datastar-prop-change', {bubbles: true}));"#,
    r#" el.reset = form => (HTMLFormElement.prototype.reset.call(form), el.typed.forEach(field => el.of(field) == form && el.typed.delete(field) && el.tell(field)));"#,
    r#" el.free = form => {"#,
    r#" el.touched.delete(form); form.ariaBusy = null; form.removeAttribute('data-failed');"#,
    r#" if (!el.sent.has(form)) return form;"#,
    r#" const copy = form.cloneNode(false), focused = document.activeElement;"#,
    r#" copy.append(...form.childNodes); form.replaceWith(copy); el.drawn.has(form) && el.drawn.set(copy, el.drawn.get(form));"#,
    r#" focused?.closest('form') == copy && focused.focus({preventScroll: true});"#,
    r#" return copy; };"#,
    r#" el.renew = form => (el.reset(form), el.free(form));"#,
    r#" el.clear = field => {"#,
    r#" if (field.formResetCallback) field.formResetCallback();"#,
    r#" else if (field.options) Array.from(field.options).forEach(option => option.selected = option.defaultSelected);"#,
    r#" else if (['checkbox', 'radio'].includes(field.type)) field.checked = field.defaultChecked;"#,
    r#" else if (field.type == 'file') field.value = '';"#,
    r#" else if ('defaultValue' in field && (field.value != field.defaultValue || field.validity?.badInput)) field.value = field.defaultValue;"#,
    r#" if (el.typed.delete(field)) el.tell(field); };"#,
    r#" el.blank = field => field.form || field.closest('[data-ignore-morph]')"#,
    r#" || Array.from(field.attributes).some(({name}) => name.startsWith('data-bind')) || el.clear(field);"#,
    r#" el.fields = form => Array.from(Reflect.get(HTMLFormElement.prototype, 'elements', form));"#,
    r#" el.posts = form => [form.getAttribute('action'), ...el.fields(form)"#,
    r#".filter(field => field.name && (['hidden', 'submit'].includes(field.type) || field.dataset.press == 'submit')).map(field => [field.name, field.value])].join('\n');"#,
    r#" el.of = field => field.form ?? field.closest('form');"#,
    r#" el.touch = field => (form => form && el.touched.add(form))(el.of(field));"#,
    r#" el.is_typed = field => field.matches('input, textarea') && !['checkbox', 'radio'].includes(field.type)"#,
    r#" && (field.value != field.defaultValue || field.validity?.badInput) && el.of(field)?.hasAttribute('data-preserve-attr');"#,
    r#" el.which = (forms = new Map()) => field => {"#,
    r#" const form = el.of(field);"#,
    r#" if (!form || field.id) return form && field.id;"#,
    r#" if (!forms.has(form)) forms.set(form, el.fields(form).reduce((names, {name}) => names.set(name, !names.has(name)), new Map()));"#,
    r#" const names = forms.get(form);"#,
    r#" return names.get(field.name) && [field.name, ...names.keys()].join('\n'); };"#,
    r#" el.deafen = () => { el.typed.forEach(field => el.contains(field) && el.is_typed(field) || el.typed.delete(field));"#,
    r#" const which = el.which();"#,
    r#" el.deaf = Array.from(el.typed, field => [field, which(field), field.name, field.defaultValue]).filter(([, was]) => was);"#,
    r#" el.deaf.forEach(([field]) => Object.defineProperty(field, 'value',"#,
    r#" {configurable: true, get: () => Reflect.get(Object.getPrototypeOf(field), 'value', field), set() {}})); };"#,
    r#" el.hear = () => { const which = el.which(), deaf = el.deaf?.filter(([field, , name, drawn]) =>"#,
    r#" (delete field.value, el.contains(field) && (field.name != name || field.defaultValue != drawn))); el.deaf = null;"#,
    r#" deaf?.forEach(([field, was]) => (which(field) == was && !field.readOnly && !field.matches(':disabled') ? el.tell : el.clear)(field)); };"#,
    r#" el.since = sent => el.fields(sent.form).filter(field => el.is_typed(field) && field.value != sent.held.get(field));"#,
    r#" el.ahead = sent => el.since(sent).filter(field => sent.on.has(field) && !field.defaultValue && field.type != 'file');"#,
    r#" el.next = sent => {"#,
    r#" const since = el.since(sent), ahead = sent.shown ? el.ahead(sent) : [];"#,
    r#" if (!since.length) return el.reset(sent.form), el.touched.delete(sent.form);"#,
    r#" el.fields(sent.form).forEach(field => since.includes(field) || el.clear(field));"#,
    r#" ahead.forEach(field => { const {length} = sent.held.get(field);"#,
    r#" field.selectionStart == null ? field.value = field.value.slice(length) : field.setRangeText('', 0, length, 'preserve'); });"#,
    r#" ahead.forEach(el.tell); };"#,
    r#" el.known = form => [form, el.posts(form), el.fields(form), el.typing == form, el.sent.get(form),"#,
    r#" form.hasAttribute('data-preserve-attr') ? form.getAttribute('data-failed') : null];"#,
    r#" el.settle = forms => {"#,
    r#" const now = forms.map(([form, , fields]) => [...new Set([form, ...fields.map(el.of)])].filter(form => form && el.contains(form)));"#,
    r#" const same = now.map((all, nth) => all.filter(form => el.posts(form) == forms[nth][1]));"#,
    r#" const ours = new Set(same.flat()), others = new Set(now.flat().filter(form => !ours.has(form)));"#,
    r#" others.forEach(el.reset);"#,
    r#" forms.forEach(([, , fields], nth) => fields.filter(field => el.contains(field) && !others.has(el.of(field))"#,
    r#" && !same[nth].includes(el.of(field))).forEach(el.clear));"#,
    r#" const freed = new Map(forms.filter(([form], nth) => same[nth][0] != form && el.contains(form)).map(([form]) => [form, el.free(form)]));"#,
    r#" const place = form => freed.get(form) ?? form;"#,
    r#" forms.forEach(([form, , , typing, sent, failed], nth) => {"#,
    r#" const heir = place(same[nth][0]);"#,
    r#" if (heir == form) return;"#,
    r#" if (typing) el.typing = heir;"#,
    r#" if (!heir) return;"#,
    r#" if (sent && !el.sent.has(heir)) sent.form = heir, el.sent.set(heir, sent), heir.ariaBusy = true;"#,
    r#" if (failed != null && !heir.hasAttribute('data-failed')) heir.setAttribute('data-failed', failed); });"#,
    r#" ours.forEach(form => el.touched.add(place(form))); };"#,
    r#" el.hold = elements => document.querySelectorAll('[data-keep]').forEach(kept => kept.toggleAttribute('data-ignore-morph',"#,
    r#" !!elements?.includes(' id=&quot;' + kept.getAttribute('id').replaceAll('&amp;', '&amp;' + '#38;')"#,
    r#".replaceAll('&quot;', '&amp;' + '#34;') + '&quot; data-keep=')));"#,
    r#" el.hold();"#,
    r#" el.order = lines => lines.split('\n').forEach(line => {"#,
    r#" const [beside, id, by, close] = line.split(' '), one = document.getElementById(id), other = document.getElementById(by);"#,
    r#" if (!one || !other || other.parentNode.closest('[data-ignore-morph]')) return;"#,
    r#" const isSpace = node => node?.nodeType == 3 && !node.data.trim(); if (!close) while (isSpace(one.previousSibling)) one.previousSibling.remove();"#,
    r#" const to = beside == 'after' ? other.nextSibling : other;"#,
    r#" try { other.parentNode.moveBefore(one, to); } catch { other.parentNode.insertBefore(one, to); }"#,
    r#" close || (beside == 'after' ? one : other).before(' '); });"#,
    r#" el.shut = () => document.querySelectorAll('dialog:modal:not([open])').forEach(shut => (shut.open = true, shut.close()));"#,
    r#" el.near = () => ['typing', 'stay', 'more', 'grow'].includes(el.by);"#,
    r#" el.path = at => el.near() ? at.split('?')[0] : at;"#,
    r#" el.eye = new IntersectionObserver(seen => seen.forEach(({isIntersecting, target: a}) => isIntersecting && !el.ariaBusy"#,
    r#" && !el.typing && !el.waiting && !el.spent.has(a.href) && el.visit(a.href, 'grow')), {rootMargin: '50%'});"#,
    r#" el.look = () => (el.eye.disconnect(), el.querySelectorAll('a[data-visit=more]').forEach(a => el.eye.observe(a)), el.rest?.look());"#,
    r#" el.guard = (elements, page, to = page ? elements.split(' data-at=&quot;')[1].split('&quot;')[0].replaceAll('&amp;' + '#38;', '&amp;') : el.dataset.at) =>"#,
    r#" (is_near => (el.rest?.before(page, to == el.dataset.at && elements), to == el.dataset.at || document.querySelectorAll('[data-pieces]').forEach(list =>"#,
    r#" is_near && el.rest?.same(list, elements) || list.remove()), is_near))(el.path(el.dataset.at) == el.path(to))"#,
    r#" ? (page && el.old.splice(0).forEach(one => one.contains(document.activeElement) || one.remove()), elements?.includes(' data-keep=') && el.hold(elements)) : (el.old = [], document.querySelectorAll('[data-keep]').forEach(kept => kept.remove()));"#,
    r#" el.ours = to => to.origin == location.origin && !to.href.includes('#');"#,
    r#" el.query = (form, by) => (to => (to.search = new URLSearchParams(new FormData(form, by)), to))"#,
    r#"(new URL(form.getAttribute('action') || location, document.baseURI));"#,
    r#" el.scrolls = () => history.scrollRestoration = document.hidden && !el.whole ? 'auto' : 'manual';"#,
    r#" el.keep = () => el.here() == el.dataset.at && (el.scrolls(), history.replaceState({...history.state, y: scrollY, ...el.rest?.high()}, ''));"#,
    r#" el.absent = answer => [502, 503, 504, 520, 521, 522, 523, 524, 530].includes(answer.status) && !answer.headers.has('askamastar-page');"#,
    r#" el.scripts = page => Array.from(page.querySelectorAll('head script[src]'), script => script.getAttribute('src')); el.loaded ??= el.scripts(document);"#,
    r#" el.unversioned = src => src.replace(/\?[^=&]*$|([?&])v=[^&]*/, (_, start) => start ?? '').replace(/[.-](?=[a-f]*\d)[\da-f]{8,}(?=\.)/, '')"#,
    r#".replace(/[.-](?=[\w-]{8}\.)(?=(?:[^.A-Z]*[A-Z]){3}|[^.A-Z]*[A-Z][^.\d]*\d|[^.\d]*\d[^.A-Z]*[A-Z])[\w-]{8}/, '');"#,
    r#" el.renews = elements => el.scripts(new DOMParser().parseFromString(elements.split(/<\/head|<body/i)[0], 'text/html'))"#,
    r#".some(src => !el.loaded.includes(src) && el.loaded.some(old => el.unversioned(old) == el.unversioned(src)));"#,
    r#" el.leaves = to => to.href != el.left.href && !['typing', 'grow'].includes(el.by) && !(el.near() && to.pathname == el.left.pathname);"#,
    r#" el.outdated = (elements, to) => el.leaves(new URL(to)) && el.renews(elements)"#,
    r#" && document.dispatchEvent(new CustomEvent('datastar-fetch', {cancelable: true, detail: {type: 'datastar-outdated', el, argsRaw: {to}}}));"#,
    r#" el.load = (to, by) => by == 'back' ? (el.whole = true, el.scrolls(), location.reload()) : location.assign(to);"#,
    r#" el.from = () => ['more', 'grow'].includes(el.by) && el.dataset.seen && !el.old.length && !el.querySelector('a[data-visit=more]:not([id]), [data-pieces]')"#,
    r#" ? {'askamastar-from': el.dataset.at, 'askamastar-seen': el.dataset.seen} : {};"#,
    r#" el.play = events => events.split('\n\n').forEach(event => { const said = {}; let type; event.split('\n').forEach(line => {"#,
    r#" const [field, name, ...rest] = line.split(' '); if (field == 'event:') type = name; else if (field == 'data:') (said[name] ??= []).push(rest.join(' ')); });"#,
    r#" type && document.dispatchEvent(new CustomEvent('datastar-fetch', {detail: {type, el,"#,
    r#" argsRaw: Object.fromEntries(Object.entries(said).map(([name, lines]) => [name, lines.join('\n')]))}})); });"#,
    r#" el.read = (url, signal, from = el.from()) => fetch(url, {mode: 'same-origin', cache: 'no-store', headers: {'datastar-request': 'true', ...from}, signal})"#,
    r#".then(answer => (answer.redirected && (el.pages.clear(), el.rest?.clear()), answer.headers.get('askamastar-page') == el.dataset.under && (el.by != 'grow' || answer.ok && new URL(answer.url).pathname == location.pathname)"#,
    r#" && !(answer.redirected && answer.url == new URL(el.dataset.at, location))"#,
    r#" ? answer.text().then(said => signal.aborted ? undefined : answer.headers.get('content-type')?.startsWith('text/event-stream')"#,
    r#" ? from['askamastar-seen'] == el.dataset.seen ? void el.play(said) : el.read(url, signal)"#,
    r#" : el.outdated(said, answer.url) ? answer.redirected ? answer.url : url : void el.put(said)) : (answer.body?.cancel(), el.absent(answer))))"#,
    r#".catch(() => signal.aborted || fetch(location.origin + el.dataset.under + 'datastar.js', {method: 'HEAD', redirect: 'manual',"#,
    r#" cache: 'no-store', signal: AbortSignal.any?.([signal, AbortSignal.timeout(5000)]) ?? signal})"#,
    r#".then(el.absent, () => true));"#,
    r#" el.mark = () => el.here() == el.dataset.at && (el.entry = window.navigation?.currentEntry?.key);"#,
    r#" el.stays = (to, from) => (has_gone => !document.dispatchEvent(new CustomEvent('datastar-fetch',"#,
    r#" {cancelable: !has_gone || !!el.entry, detail: {type: 'datastar-unreached', el: from, argsRaw: {to: new URL(to, location).href}}}))"#,
    r#" && (!has_gone || (navigation.entries().some(({key}) => key == el.entry)"#,
    r#" ? Object.values(navigation.traverseTo(el.entry)).forEach(done => done.catch(() => {}))"#,
    r#" : history.pushState({y: scrollY, ...el.rest?.high()}, '', el.dataset.at)), true))(el.here() != el.dataset.at);"#,
    r#" el.pages = new Map(); el.drawn = new WeakMap(); el.asked = new WeakMap(); el.old = [];"#,
    r#" el.note = () => document.querySelectorAll('[data-keep]').forEach(kept => el.drawn.has(kept) || el.drawn.set(kept, kept.outerHTML));"#,
    r#" el.note();"#,
    r#" el.fill = (to, from) => { const what = 'input:not([type=hidden], [type=file], [type=submit], [type=button], [type=reset], [type=image]), textarea, select';"#,
    r#" const is_box = ({type}) => ['checkbox', 'radio'].includes(type), changing = ['checked', 'class', 'style', 'disabled', 'data-failed', 'data-left-style'];"#,
    r#" const is_private = field => field.type == 'password' || [field, el.of(field)].some(one => /\boff\b|password|one-time-code|\bcc-/i.test(one?.getAttribute('autocomplete')));"#,
    r#" const has = (one, but) => one.getAttributeNames().filter(name => name != but && !changing.includes(name) && !name.startsWith('aria-'))"#,
    r#".sort().map(name => [name, one.getAttribute(name)]);"#,
    r#" const written = field => JSON.stringify([has(field, 'value'), (form => form && [has(form), el.posts(form), el.fields(form)"#,
    r#".filter(one => form.contains(one) && one.matches('button, [type=submit], [type=button], [type=reset]')).map(one => has(one, 'type'))])(el.of(field))]);"#,
    r#" const kinds = one => [one, ...one.querySelectorAll(what)].filter(field => field.matches(what)).reduce((kinds, field) =>"#,
    r#" ((kinds[[field.id, field.name, is_box(field) && field.value].join('\n')] ??= []).push(field), kinds), {});"#,
    r#" const says = field => is_box(field) ? field.checked : field.options ? Array.from(field.selectedOptions, ({value}) => value) : field.value;"#,
    r#" const drawn = Object.entries(kinds(to)), shown = drawn.length ? kinds(from) : {};"#,
    r#" drawn.forEach(([kind, fields]) => shown[kind]?.length == fields.length && fields.forEach((field, nth) => {"#,
    r#" const was = shown[kind][nth], said = says(was), text = JSON.stringify(said);"#,
    r#" if (text != JSON.stringify(says(field)) && !is_private(was) && !el.sent.has(el.of(was)) && written(field) == written(was)"#,
    r#" && (!field.options || said.every(value => Array.from(field.options).some(option => option.value == value)))) field.setAttribute('data-left-said', text); })); };"#,
    r#" el.store = () => {"#,
    r#" const page = document.documentElement, to = document.implementation.createHTMLDocument('');"#,
    r#" const bare = one => { const is_kept = one.matches?.('[data-keep]'), is_all = !is_kept && !one.querySelector?.('[data-keep]'), copy = to.importNode(one, is_all);"#,
    r#" is_kept || is_all || copy.append(...Array.from(one.childNodes, bare)); return copy; };"#,
    r#" const copy = bare(page), each = (what, change) => { const shown = page.querySelectorAll(':is(' + what + '):not([data-keep] *)');"#,
    r#" copy.querySelectorAll(what).forEach((one, nth) => change(one, shown[nth])); };"#,
    r#" each('img', (img, shown) => shown.complete && shown.naturalWidth && (img.removeAttribute('loading'), img.setAttribute('decoding', 'sync')));"#,
    r#" each('button[data-press=submit]', late => late.type = 'button');"#,
    r#" each('body, a, form', one => (one.removeAttribute('aria-busy'), one.removeAttribute('data-failed')));"#,
    r#" each('dialog[open]', dialog => dialog.removeAttribute('open'));"#,
    r#" copy.removeAttribute('style'); copy.setAttribute('data-preserve-attr', [copy.dataset.preserveAttr, 'style'].join(' '));"#,
    r#" each('[style]', (one, shown) => (one.setAttribute('data-left-style', shown.style?.cssText ?? ''), one.removeAttribute('style')));"#,
    r#" const filled = []; each('[data-keep]', (kept, shown) => { const {previousSibling: before, parentNode: around} = kept, drawn = el.drawn.get(shown);"#,
    r#" kept.outerHTML = drawn ?? ''; drawn && filled.push([before ? before.nextSibling : around.firstChild, shown]); });"#,
    r#" filled.forEach(([to, from]) => el.fill(to, from));"#,
    r#" el.pages.delete(el.dataset.at); el.pages.set(el.dataset.at, copy.outerHTML);"#,
    r#" if (el.pages.size > 8) el.pages.delete(el.pages.keys().next().value); };"#,
    r#" el.put = elements => document.dispatchEvent(new CustomEvent('datastar-fetch',"#,
    r#" {detail: {type: 'datastar-patch-elements', el, argsRaw: {elements}}}));"#,
    r#" el.apart = () => Array.from(document.querySelectorAll('[data-keep], [data-ignore-morph]'));"#,
    r#" el.recall = at => { if (!el.pages.has(at)) return;"#,
    r#" const before = new Set(el.apart()); let last, said;"#,
    r#" el.dress = () => { document.querySelectorAll('[data-left-style]').forEach(one =>"#,
    r#" (one.hasAttribute('style') && one.dataset.preserveAttr?.split(' ').includes('style') || (one.style.cssText = one.dataset.leftStyle), one.removeAttribute('data-left-style')));"#,
    r#" said = Array.from(document.querySelectorAll('[data-left-said]'), field => [field, JSON.parse(field.dataset.leftSaid)]);"#,
    r#" said.forEach(([field]) => field.removeAttribute('data-left-said')); };"#,
    r#" el.put(el.pages.get(at)); el.dress = null; el.at = el.dataset.at;"#,
    r#" el.old = el.apart().filter(one => (one.hasAttribute('data-keep') || !before.has(one)) && !one.list && !last?.contains(one) && (last = one)); el.mark();"#,
    r#" said?.forEach(([field, said]) => { if (field.options) Array.from(field.options).forEach(option => option.selected = said.includes(option.value));"#,
    r#" else if (typeof said == 'boolean') field.checked = said; else field.value = said; el.touch(field); el.typed.add(field); }); };"#,
    r#" el.press = on => { if (el.pressed) el.pressed.ariaBusy = null; el.pressed = on; if (on) on.ariaBusy = true; };"#,
    r#" el.visit = (url, by, from = el) => el.gone ? location.assign(url) : (el.press(), ['typing', 'more', 'grow'].includes(by) || url == new URL(el.dataset.at, location) || el.store(),"#,
    r#" el.visiting?.abort(), el.following?.abort(), el.rest?.stop(), el.visiting = new AbortController(),"#,
    r#" by == 'grow' ? el.spent.add(url) : el.spent.clear(), by == 'grow' || by == 'answer' || (el.typing = null),"#,
    r#" (el.counts = !['grow', 'answer', 'typing'].includes(by)) && el.moves++, el.by = by, el.going = url, el.left = new URL(el.dataset.at, location), by == 'back' && el.recall(url), el.shown = false, el.ariaBusy = true, by == 'back' || el.keep(),"#,
    r#" (visiting => [el.read(url, visiting.signal), by == 'stay' && el.rest?.beside(url)][0].then(missing => (visiting.signal.aborted && el.spent.delete(url), visiting == el.visiting && el.shown && el.sent.has(from) && (el.sent.get(from).shown = true),"#,
    r#" visiting == el.visiting && (el.ariaBusy = null, el.counts = false, by == 'stay' && el.shown || el.press(),"#,
    r#" el.shown || visiting.signal.aborted || (missing?.length ? (el.load(missing, by), true) : by == 'answer' && 'live' in el.dataset && url == new URL(el.dataset.at, location))"#,
    r#" || missing && el.stays(url, from) || by == 'typing' || by == 'grow' || location.assign(url), el.shown = true, el.follow(), el.rest?.waits(true) || el.press()))))(el.visiting));"#,
    r#" el.comes = (by, to, on) => by == 'stay' && !el.ariaBusy && el.rest?.waits() && (on?.ariaBusy == 'true' && on.localName != 'form' || to == new URL(el.dataset.at, location));"#,
    r#" el.follow = (asked = el.asked.get(el)) => (el.mark(), el.look(), el.following?.abort(), el.following = new AbortController(), el.at = el.dataset.at,"#,
    r#" el.heard = Date.now(), el.lost = false, 'live' in el.dataset && void @get(el.at, {headers: {'last-event-id': el.dataset.seen, 'askamastar-ticket': el.dataset.ticket || ''},"#,
    r#" retry: 'always', retryMaxCount: Infinity, requestCancellation: el.following}), void el.asked.set(el, asked));"#,
    r#" el.say = (from, text) => text && document.dispatchEvent(new CustomEvent('datastar-fetch',"#,
    r#" {detail: {type: 'datastar-said', el: from, argsRaw: {text}}}));"#,
    r#" el.leave = (to, afresh, from, text) => to.origin == location.origin && !afresh"#,
    r#" ? (to => Promise.resolve(el.told(to) && !(el.sent.has(from) && el.ahead(el.sent.get(from)).length) || el.visit(to.href, 'answer', from)).then(() => el.say(from, text)))"#,
    r#"(el.shorter.has(to.href) ? new URL(el.dataset.at, location) : to)"#,
    r#" : to.protocol == 'javascript:' || (el.visiting?.abort(), el.gone = afresh,"#,
    r#" to.origin == location.origin && (to.hash = ''), location.assign(to.href));"#,
    r#" el.goes = (moves, to, afresh, from, text) => moves == el.moves ? el.leave(to, afresh, from, text)"#,
    r#" : afresh ? el.leave(new URL(el.ariaBusy && el.by != 'grow' ? el.going : location, location), true) : el.say(from, text);"#,
    r#" el.told = to => to.href == new URL(el.dataset.at, location) && el.here() == el.dataset.at"#,
    r#" && el.dataset.live == 'page' && !el.ariaBusy && !el.lost && Date.now() - el.heard < 20000;"#,
    r#" el.random = () => Array.from(crypto.getRandomValues(new Uint8Array(16)), byte => byte.toString(16).padStart(2, '0')).join('');"#,
    r#" el.send = (form, post) => form.ariaBusy == 'true' || ((sent, checks) => (el.visiting?.abort(), el.waiting++,"#,
    r#" el.sent.set(form, sent), el.touched.add(form), form.ariaBusy = true, form.removeAttribute('data-failed'),"#,
    r#" form.noValidate = true, post({contentType: 'form', headers: {'askamastar-from': el.here(), 'askamastar-submission': el.random()}, retry: 'never', requestCancellation: 'disabled'})"#,
    r#".catch(() => sent.failed ??= '')"#,
    r#".then(() => sent.to && el.goes(sent.moves, new URL(sent.to, sent.from), sent.afresh, form, sent.text))"#,
    r#".then(() => (el.sent.get(sent.form) == sent && (form => (el.sent.delete(form), form.ariaBusy = null,"#,
    r#" sent.failed != null ? form.setAttribute('data-failed', sent.failed) : sent.to ? el.next(sent)"#,
    r#" : sent.typed.forEach(([field, value, drawn]) => el.of(field) == form && field.value == value"#,
    r#" && (field.defaultValue == drawn ? el.typed.delete(field) : el.clear(field)))))(sent.form),"#,
    r#" --el.waiting || el.look())), form.noValidate = checks))"#,
    r#"({form, on: new Set(), held: new Map(el.fields(form).map(field => [field, field.value])), typed: el.fields(form).filter(field => el.typed.has(field)).map(field => [field, field.value, field.defaultValue]),"#,
    r#" moves: el.moves, from: new URL(form.getAttribute('action'), location)}, form.noValidate);"#,
    r#" history.replaceState(history.state, '', el.dataset.at + location.hash);"#,
    r#" history.scrollRestoration == 'manual' && history.state?.y >= 0 && scrollTo(0, history.state.y); el.follow()""#,
    r#" data-on:click__capture="(late => late && (late.type = 'submit', setTimeout(() => late.dataset.press == 'submit' && (late.type = 'button'))))"#,
    r#"(evt.target.closest('button[type=button][data-press=submit]'))""#,
    r#" data-on:click="(a => a?.href && el.ours(a) && !evt.defaultPrevented"#,
    r#" && !(evt.button || evt.metaKey || evt.ctrlKey || evt.shiftKey || evt.altKey)"#,
    r#" && a.matches('a[href]:not([target], [download], [rel~=external])') && !a.isContentEditable"#,
    r#" && (by => (evt.preventDefault(), a.dataset.visit == 'rest' && el.rest?.press(a) || el.comes(by, a.href, a) || (el.visit(a.href, by), el.press(a))))"#,
    r#"(a.dataset.visit == 'more' ? 'more' : a.closest('[data-visit=stay]') && 'stay'))(evt.target.closest('a[href], button, input, select, textarea, label, summary'))""#,
    r#" data-on:submit="((form, by) => !evt.defaultPrevented && (form.getAttribute('method') || 'get').toLowerCase() == 'get'"#,
    r#" && Element.prototype.matches.call(form, ':not([target], [rel~=external])')"#,
    r#" && !by?.matches('[formaction], [formmethod], [formtarget]') && (to => el.ours(to)"#,
    r#" && ((how, on) => (evt.preventDefault(), el.comes(how, to.href, on) || (el.visit(to.href, how), el.press(on))))"#,
    r#"(form.getAttribute('data-visit') == 'stay' && 'stay', by && by.closest('form') != form ? by : form))(el.query(form, by)))(evt.target, evt.submitter)""#,
    r#" data-on:change="el.touch(evt.target)""#,
    r#" data-on:input__capture="el.old = el.old.filter(one => !one.contains(evt.target))""#,
    r#" data-on:input="el.touch(evt.target), el.typed.add(evt.target),"#,
    r#" (sent => sent && (sent.held.has(evt.target) && String(evt.target.value).startsWith(sent.held.get(evt.target)) ? sent.on.add(evt.target) : (sent.held.delete(evt.target), sent.on.delete(evt.target))))(el.sent.get(el.of(evt.target))), (form => form && (el.visiting?.abort(), el.moves++, el.typing = form))"#,
    r#"(evt.target.closest('form[data-visit=live]'))""#,
    r#" data-on:input__debounce.200ms="el.typing?.isConnected && el.visit(el.query(el.typing).href, 'typing')""#,
    r#" data-on:popstate__window="el.here() == el.dataset.at ? (el.visiting?.abort(), el.mark(), evt.state?.y >= 0 && scrollTo(0, evt.state.y))"#,
    r#" : (el.y = evt.state?.y, el.visit(el.here(), 'back'))""#,
    r#" data-on:pagehide__window="el.whole || (history.scrollRestoration = 'auto')""#,
    r#" data-on:visibilitychange__window="el.scrolls()""#,
    r#" data-on:pageshow__window="evt.persisted && el.gone && location.reload()""#,
    r#" data-on:scroll__window__debounce.200ms="el.keep()""#,
    r#" data-on:datastar-fetch__capture="evt.detail.type == 'datastar-failed' && (evt.detail.type = 'error'), (({type, argsRaw}, sent, page) => (type == 'datastar-patch-elements'"#,
    r#" && (el.touched.forEach(form => el.contains(form) || el.touched.delete(form)), el.forms = Array.from(el.touched, el.known)), sent)"#,
    r#" ? type == 'error' ? sent.failed = argsRaw.text ?? '' : type == 'datastar-go' ? (sent.to = argsRaw.to, sent.afresh = argsRaw.afresh, sent.text = argsRaw.text)"#,
    r#" : page ? (sent.to = el.dataset.at, sent.afresh = true, evt.stopImmediatePropagation()) : el.guard(argsRaw.elements)"#,
    r#" : type == 'datastar-go' ? el.goes(el.asked.get(evt.detail.el), new URL(argsRaw.to, location), argsRaw.afresh, evt.detail.el, argsRaw.text)"#,
    r#" : page && !argsRaw.elements.includes(' data-at=') ? evt.stopImmediatePropagation()"#,
    r#" : type == 'datastar-patch-elements' && (el.guard(argsRaw.elements, page), evt.detail.el == el && el.deafen()))"#,
    r#"(evt.detail, el.sent.get(evt.detail.el), evt.detail.type == 'datastar-patch-elements'"#,
    r#" && evt.detail.argsRaw.elements?.includes('</body>'))""#,
    r#" data-on:datastar-fetch="(({type, el: from, argsRaw}) => (from == el && (type == 'datastar-over' ? (delete el.dataset.live, el.following.abort()) : type.startsWith('datastar-')"#,
    r#" ? (el.heard = Date.now(), el.lost = false) : type == 'retrying' && (el.lost = true)),"#,
    r#" type == 'datastar-order' && (el.rest?.before(), el.order(argsRaw.order), el.rest?.after(), el.look(), el.dataset.seen = ''),"#,
    r#" type == 'started' && el.asked.set(from, el.moves),"#,
    r#" type == 'started' && !el.sent.has(from) && el.typed.forEach(field => el.of(field) == el.of(from) && el.typed.delete(field)),"#,
    r#" type == 'datastar-patch-elements' && (el.dress?.(), el.rest?.after(), el.hear(), el.hold(), el.note(), el.shut(), el.look(),"#,
    r#" el.forms && el.settle(el.forms)),"#,
    r#" type == 'datastar-at' && (delete el.dataset.live, delete el.dataset.reopenUrl, delete el.dataset.ticket, Object.assign(el.dataset, argsRaw)),"#,
    r#" type == 'datastar-patch-elements' && !argsRaw.elements?.includes('</body>') ? el.dataset.seen = '' :"#,
    r#" ['datastar-patch-elements', 'datastar-at'].includes(type) && (('live' in el.dataset || el.following?.abort(), el.shown === false && !['typing', 'grow', 'answer'].includes(el.by)"#,
    r#" && el.querySelectorAll('form[data-visit=live]').forEach(el.renew), el.shown = true, el.dataset.at == el.at ||"#,
    r#" (stays => (stays && ['more', 'grow'].includes(el.by) ? el.shorter.add(new URL(el.at, location).href) : el.shorter.clear(), stays || (el.counts ? el.counts = false : el.moves++, el.typing = null, el.querySelectorAll('form').forEach(el.renew),"#,
    r#" el.querySelectorAll('input, select, textarea').forEach(el.blank),"#,
    r#" el.querySelectorAll(':popover-open').forEach(open => open.hidePopover())),"#,
    r#" el.dataset.at == el.here() || (el.by == 'back' || el.by == 'typing' || stays && el.near() && el.by != 'stay'"#,
    r#" ? history.replaceState(history.state, '', el.dataset.at) : history.pushState(stays ? {y: scrollY, ...el.rest?.high()} : null, '', el.dataset.at)),"#,
    r#" stays || scrollTo(0, el.by == 'back' && el.y || 0)))"#,
    r#"(el.by == 'typing' || el.near() && el.path(el.dataset.at) == el.path(el.at))))))(evt.detail)""#,
    r#" data-on-interval__duration.10s="'live' in el.dataset && !document.hidden && Date.now() - el.heard > 40000"#,
    r#" && el.follow()""#,
);

/// The attributes of the layout's `<body>`: `<body{{ askamastar::body() }}>`. They load links and forms in place, keep
/// the address bar and the history on the page shown, and follow the page's changes. A layout that has [`head`] needs
/// them, since the forms of its actions are sent by the `<body>`.
///
/// While a page is on its way, the `<body>` is `aria-busy`, and so is the link or the search form that was pressed for it,
/// or the button where that is not in its form. After a link or a form that [stays](crate::Address::stay) on a page and
/// leaves the [`rest`](crate::Address::rest) of a list there, what was pressed is so until that has come too.
/// A stylesheet can show that one where a page may be slow to come, since nothing else says that the press was taken. One
/// that shows it at once has every quick page drawn twice, so it is better after a moment, as with a `transition-delay`.
///
/// Going back shows the page as it was left at once, if it is one of the last few, and then what has changed on it.
///
/// The `<body>` of a live page has the `data-reopen-url` that [`askama_datastar`] marks a stream with which opens again by
/// itself. A listener that tells people of requests that failed should leave out an element that has it, or it does so
/// each time the server restarts. That goes for a request made by an attribute of the application's own on the `<body>`,
/// too, so one that should be told of belongs on another element.
///
/// # Links
///
/// Any `<a href>` to an address of the site is followed in place, and so is any form that searches one, whether
/// [`link`](crate::Address::link) and [`form`](crate::Address::form) wrote it or a component did. These are left to
/// the browser:
///
/// - One with a `target`, a `download` or `rel="external"`, and a button with a `formaction`, `formmethod` or
///   `formtarget`.
/// - A click with a modifier or another button, and one a handler of its own has called `preventDefault` for.
/// - An address on another site, or with a fragment. One of another application on this site is left to it once that has
///   answered, since its page needs its own scripts.
/// - A link in something `contenteditable`, and a press on a button or a field inside a link.
///
/// `data-visit="stay"` and `data-visit="more"` on an `<a href>` are what [`stay`](crate::Address::stay) and
/// [`more`](crate::Address::more) write, for a component to pass on. `stay` can be on an element around the links
/// instead, such as the row a component draws tabs in. A form that searches has it on itself.
///
/// What turns out not to be a page is asked for again by the browser. `rel="external"` is for what should be asked for
/// once, such as a link that signs somebody in or works one time. An address that redirects to the page being shown is
/// asked for again too, so that one that signs somebody out leaves nothing of theirs on it.
///
/// # A server that is away
///
/// Where nothing answers a visit, or a proxy does with a 502, a 503 or a 504, or Cloudflare with one of its own for an
/// origin that is away, 520 to 524 and 530, the browser loads the address and shows
/// what it shows then. A page that should stay as it is, with what is playing or was typed on it, has something that
/// tells people so. It hears a `datastar-fetch` event on `document` and calls its `preventDefault`:
///
/// ```html
/// <output{{ askamastar::keep("away") }} data-on:datastar-fetch="evt.detail.type == 'datastar-unreached' && (evt.preventDefault(), el.textContent = 'That page cannot be reached just now.')"></output>
/// ```
///
/// `detail.type` is `datastar-unreached` and `detail.argsRaw.to` the address. `detail.el` is the `<body>`, or the form,
/// or whatever else posted it, of an action that was done and whose answer led there. So the words are not to ask anybody
/// to try again. What an application says itself with one of those statuses, as an error from
/// [`load`](crate::Page::load), is shown by the browser as before. After a search that was typed, and
/// where a list with [`more`](crate::Address::more) grows by itself, the page stays whatever is called. Going back to one
/// of the last few pages stays there. To any other it is undone, so that the page has its address and its place in the
/// history. The event cannot be cancelled then where a browser lacks the Navigation API that this needs.
///
/// # A new version of the application
///
/// A page that is open while the application is deployed keeps the scripts that it was loaded with, and what it is sent from
/// then on was drawn for the new ones. So where a visit leads to a page with another version of one of them in its
/// `<head>`, the browser loads that page whole. A version is the `v` in the query of the address, as in
/// `/app.js?v=3aab60d6`, a query that is a value alone, as in `/app.js?3aab60d6`, or a hash in the name, as in
/// `/app.3aab60d6.js` or `/app-DkWb3xzA.js`. Of a script whose address stays the same nothing is known, and nothing is done.
///
/// A page that should not be left like that, as while music plays, calls `preventDefault` on the event that comes first, of
/// the type `datastar-outdated`, with the address in `detail.argsRaw.to`. The page is then shown in place, as it is without
/// a new version, and the event comes again at the next visit. The reference has an example.
///
/// What is changed on an open page, a search that is typed and a link that [stays](crate::Address::stay) load nothing whole,
/// so nothing that was typed is lost. The next visit to another page does, and so does going back to one. What was written
/// there is shown until the server answers, as it is without a new version. What an action [`said`](crate::said()) is lost
/// where the page that it leads to is loaded whole. A stylesheet needs none of this: a new one applies as it comes.
///
/// Without scripts, the same page works by loading each address whole.
#[must_use]
pub fn body() -> Html {
    let Some(here) = here().filter(|here| here.drawing == Drawing::Whole) else {
        // Drawn by something other than its route, such as a test of the template.
        return Html::new();
    };
    let (at, under) = (said_at(&here.address), first());
    Html::trusted(format!(r#"{at}"{under}" {SEEN}{ATTRIBUTES}"#))
}

fn escaped(address: &str) -> String {
    address.replace('&', "&#38;")
}

/// Where an open page asks for what changes on it.
#[derive(Clone)]
pub struct Stream {
    pub asked: Asked,
    /// Whether that is all that changes, by the page's own [`changes`](crate::Page::changes), or only what its parts show.
    pub is_whole: bool,
}

impl Stream {
    /// What the `<body>` says of it.
    pub const fn live(&self) -> &'static str {
        if self.is_whole { "page" } else { "parts" }
    }
}

/// Where the `<body>` says that the page is `at`.
pub fn said_at(at: &str) -> String {
    format!(" data-at=\"{}\" data-under=", escaped(at))
}

/// `page` with what is only known once it is drawn: its version and, if what it shows can change, its stream.
pub fn versioned(page: &str, version: &str, stream: Option<&Stream>) -> Html {
    let mut seen = format!("data-seen=\"{version}\"");
    if let Some(stream) = stream {
        let (asked, live) = (&stream.asked, stream.live());
        // The second is `askama_datastar`'s mark of what opens its own stream again, so that a failure of it is not told
        // of.
        write!(
            seen,
            " data-live=\"{live}\" data-reopen-url=\"{}\"",
            escaped(&asked.address)
        )
        .expect("a string takes it");
        if let Some(ticket) = asked.ticket {
            write!(seen, " data-ticket=\"{ticket}\"").expect("a string takes it");
        }
    }
    Html::trusted(page.replacen(SEEN, &seen, 1))
}
