//! What the browser is given: attributes, and Datastar to read them. There is no other script.

use askama_datastar::{Html, script};
use axum::http::HeaderName;

use crate::here::here;

/// Where [`RouterExt::datastar`](crate::RouterExt::datastar) serves Datastar.
pub const SCRIPT: &str = "/datastar.js";

/// Datastar's script tag, for the layout's `<head>`: `{{ askamastar::head() }}`.
///
/// A page keeps the script it loaded when it is redrawn, since a second one would be a second Datastar.
#[must_use]
pub fn head() -> Html {
    let url = script::url(SCRIPT);
    Html::trusted(format!(
        r#"<script type="module" src="{url}" data-ignore-morph></script>"#
    ))
}

/// The header of an answer that is a page, by which a visit knows it from anything else at an address of the site.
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
///   brings no page, as when a login elsewhere or a file answers it, is left to the browser.
/// - `read` asks for the page and hands it to Datastar as an answer to a `@get` of its own would be. Datastar is not
///   asked to read it, because it acts on whatever comes: it runs a script, takes JSON for signals and anything else for
///   events, and an address may lead to what somebody has posted. Only what says in [`PAGE`] that it is a page is read,
///   and of anything else no more than its headers. An address that leads to another site is not read at all, since
///   that could say the same.
/// - `follow` keeps the page's stream open, saying in `Last-Event-ID` which version the page has. Datastar opens it
///   again when it ends, with the version the last event brought. It returns nothing, since what waits for a visit
///   would otherwise wait for the stream.
/// - `told` is whether the page's own stream shows what an action did, so that an answer leading to the page the person is
///   on needs no visit. Not when the stream is between tries, or has been quiet for longer than its heartbeat. Nor is it
///   asked when the page has to be read `afresh`: the answer set a cookie, which the stream was opened without, or was
///   a whole page.
/// - `send` posts a form for [`Action::form`](crate::Action::form), once however the connection fares, and then goes
///   where the `answer` says, unless the person has gone elsewhere since: followed a link, gone back, typed a search,
///   or been taken to another page by another form. A visit that only shows what another form did is not that. Datastar checks the form again, whatever
///   `formnovalidate` said to the browser, and never finishes with one it will not send; the browser has checked what
///   it should by the time a form submits, so it is told not to. It would also give up a form for another sent to the
///   same address, which may be another row's.
///
/// - `hold` has Datastar leave alone what is [kept](crate::keep()), which it does to an element that says so both on the
///   page and in what is sent. It would drop a patch to something inside as well, so the page says so only while
///   something that has a kept element in it is put on the page, which `guard` sees to. Another page brings its own, and
///   a visit that is `near` stays on its page for as long as it leads to the same path. So does a page that is read
///   `afresh`, since what is kept may be somebody's who has just signed out.
///
/// - `look` has `eye` tell when a link to [`more`](crate::Address::more) is near the window, which it does again of one
///   that was there already, and the list `grow`s. Each address is asked for once without a press: `spent` has those
///   that were and not those given up, so one that fails, or brings no further one, is where it ends. So is one that
///   leads to another path, such as a login, which is for a press to show. Nothing is asked for while a visit is on its
///   way, a search is being typed, or a form is `waiting`: its answer may name the page as it was when it was sent. A
///   press asks again, and leaves a visit that fails to the browser as any other does.
///
/// And the listeners, in order:
///
/// - Links and searches become visits, whoever wrote them, where the address is `ours` and nothing about them asks for
///   the browser. An address with a fragment is not one, since a visit does not go down to it. A letter typed into a
///   live form gives up the visit under way at once, so an answer never puts back what the field held before it;
///   `typing` is that form until its search is sent, and a visit anywhere else forgets it.
/// - Going back shows the page as it was left, `y` down it, which is kept in the history as the page scrolls. Going
///   back and forward again before the page came is staying.
/// - Before Datastar acts on an answer: what one to a form says is noted for `send`, a whole page being what a login in
///   front of the action answers with, which the page's own address leads to as well. Where an action posted by an
///   attribute of the application's own says to go, the page goes at once. A visit's page that is not one of
///   these is dropped, for the browser to load.
/// - After it has: a whole page brings its address in `data-at`. If that is another, the history and the scroll go
///   there, and every form is as the server wrote it, not as the page before left the same element, unless the visit
///   `stays`: it was typed, or is `near`, to the same path with something else searched for. One still waiting
///   for its answer gives its place to a copy, so that the answer is not taken for the copy's. A live search is as the
///   server wrote it after any visit to where a link leads, the address being all that is searched for. Part of a page
///   leaves it at no version `data-seen` can name. Datastar knows the version for the stream it has open; one opened
///   afresh asks for the whole page.
/// - Whatever is put on the page, a form that `posts` something else than before, by its action or a hidden field, is as
///   the server wrote it. Datastar matches what has no `id` by where it is, so the form of one row can become the form
///   of another, and what was typed for the first would be sent for the second.
/// - A stream that has said nothing for 40 seconds, against a heartbeat every 15, is taken for lost.
///
/// A form's fields hide its own properties of the same names, and a field may be called `dataset` or `reset`. So nothing
/// is read from a form by a name that a field in Rust could have.
const ATTRIBUTES: &str = concat!(
    r#" data-init="el.moves = el.waiting = 0; el.sent = new WeakMap(); el.spent = new Set(); el.here = () => location.pathname + location.search;"#,
    r#" el.reset = form => HTMLFormElement.prototype.reset.call(form);"#,
    r#" el.renew = form => (el.reset(form), form.ariaBusy = null, form.removeAttribute('data-failed'),"#,
    r#" el.sent.has(form) && form.replaceWith(form.cloneNode(true)));"#,
    r#" el.posts = form => [form.getAttribute('action'), ...Array.from(form.querySelectorAll('[type=hidden]'), field => [field.name, field.value])].join('\n');"#,
    r#" el.hold = on => document.querySelectorAll('[data-keep]').forEach(kept => kept.toggleAttribute('data-ignore-morph', on));"#,
    r#" el.hold(false);"#,
    r#" el.near = () => ['typing', 'stay', 'more', 'grow'].includes(el.by);"#,
    r#" el.path = at => el.near() ? at.split('?')[0] : at;"#,
    r#" el.eye = new IntersectionObserver(seen => seen.forEach(({isIntersecting, target: a}) => isIntersecting && !el.ariaBusy"#,
    r#" && !el.typing && !el.waiting && !el.spent.has(a.href) && el.visit(a.href, 'grow')), {rootMargin: '50%'});"#,
    r#" el.look = () => (el.eye.disconnect(), el.querySelectorAll('a[data-visit=more]').forEach(a => el.eye.observe(a)));"#,
    r#" el.guard = (elements, page) => elements?.includes(' data-keep=') && (!page || !el.afresh && el.path(el.dataset.at)"#,
    r#" == el.path(elements.split(' data-at=&quot;')[1].split('&quot;')[0].replaceAll('&amp;' + '#38;', '&amp;'))) && el.hold(true);"#,
    r#" el.ours = to => to.origin == location.origin && !to.href.includes('#');"#,
    r#" el.query = (form, by) => (to => (to.search = new URLSearchParams(new FormData(form, by)), to))"#,
    r#"(new URL(form.getAttribute('action') || location, document.baseURI));"#,
    r#" el.keep = () => el.here() == el.dataset.at && history.replaceState({...history.state, y: scrollY}, '');"#,
    r#" el.read = (url, signal) => fetch(url, {mode: 'same-origin', headers: {'datastar-request': 'true'}, signal})"#,
    r#".then(answer => answer.ok && answer.headers.has('askamastar-page') && (el.by != 'grow' || new URL(answer.url).pathname == location.pathname)"#,
    r#" ? answer.text() : answer.body?.cancel())"#,
    r#".then(elements => elements && !signal.aborted && document.dispatchEvent(new CustomEvent('datastar-fetch',"#,
    r#" {detail: {type: 'datastar-patch-elements', el, argsRaw: {elements}}})));"#,
    r#" el.visit = (url, by, afresh) => (el.visiting?.abort(), el.following?.abort(), el.visiting = new AbortController(),"#,
    r#" by == 'grow' ? el.spent.add(url) : el.spent.clear(), by == 'grow' || by == 'answer' || (el.typing = null),"#,
    r#" ['grow', 'answer', 'typing'].includes(by) || el.moves++, el.by = by, el.afresh = afresh, el.shown = false, el.ariaBusy = true, by == 'back' || el.keep(),"#,
    r#" (visiting => el.read(url, visiting.signal).catch(() => {}).then(() => (visiting.signal.aborted && el.spent.delete(url),"#,
    r#" visiting == el.visiting && (el.ariaBusy = null,"#,
    r#" el.shown || visiting.signal.aborted || by == 'typing' || by == 'grow' || location.assign(url), el.follow()))))(el.visiting));"#,
    r#" el.follow = () => (el.look(), el.following?.abort(), el.afresh = false, el.following = new AbortController(), el.at = el.dataset.at,"#,
    r#" el.heard = Date.now(), el.lost = false, 'live' in el.dataset && void @get(el.at, {headers: {'last-event-id': el.dataset.seen},"#,
    r#" retry: 'always', retryMaxCount: Infinity, requestCancellation: el.following}));"#,
    r#" el.leave = (to, afresh) => to.origin == location.origin ? !afresh && el.told(to) || el.visit(to.href, 'answer', afresh)"#,
    r#" : to.protocol == 'javascript:' || location.assign(to.href);"#,
    r#" el.told = to => to.href == new URL(el.dataset.at, location) && el.here() == el.dataset.at"#,
    r#" && 'live' in el.dataset && !el.ariaBusy && !el.lost && Date.now() - el.heard < 20000;"#,
    r#" el.send = (form, post) => form.ariaBusy == 'true' || ((sent, checks) => (el.visiting?.abort(), el.waiting++,"#,
    r#" el.sent.set(form, sent), form.ariaBusy = true, form.removeAttribute('data-failed'),"#,
    r#" form.noValidate = true, post({contentType: 'form', retry: 'never', requestCancellation: 'disabled'})"#,
    r#".catch(() => sent.failed = true)"#,
    r#".then(() => sent.to && sent.moves == el.moves && el.leave(new URL(sent.to, sent.from), sent.afresh))"#,
    r#".then(() => (el.sent.get(form) == sent && (el.sent.delete(form), form.ariaBusy = null,"#,
    r#" sent.failed ? form.setAttribute('data-failed', '') : sent.to && el.reset(form)), --el.waiting || el.look())),"#,
    r#" form.noValidate = checks))"#,
    r#"({moves: el.moves, from: new URL(form.getAttribute('action'), location)}, form.noValidate);"#,
    r#" history.replaceState(history.state, '', el.dataset.at + location.hash); el.follow()""#,
    r#" data-on:click="(a => a && el.ours(a) && !evt.defaultPrevented"#,
    r#" && !(evt.button || evt.metaKey || evt.ctrlKey || evt.shiftKey || evt.altKey)"#,
    r#" && (evt.preventDefault(), el.visit(a.href, a.dataset.visit == 'more' ? 'more' : a.closest('[data-visit=stay]') && 'stay')))(evt.target.closest('a[href]:not([target], [download], [rel~=external])'))""#,
    r#" data-on:submit="((form, by) => !evt.defaultPrevented && (form.getAttribute('method') || 'get').toLowerCase() == 'get'"#,
    r#" && Element.prototype.matches.call(form, ':not([target], [rel~=external])')"#,
    r#" && !by?.matches('[formaction], [formmethod], [formtarget]') && (to => el.ours(to)"#,
    r#" && (evt.preventDefault(), el.visit(to.href)))(el.query(form, by)))(evt.target, evt.submitter)""#,
    r#" data-on:input="(form => form && (el.visiting?.abort(), el.moves++, el.typing = form))"#,
    r#"(evt.target.closest('form[data-visit=live]'))""#,
    r#" data-on:input__debounce.200ms="el.typing?.isConnected && el.visit(el.query(el.typing).href, 'typing')""#,
    r#" data-on:popstate__window="el.here() == el.dataset.at ? el.visiting?.abort()"#,
    r#" : (el.y = evt.state?.y, el.visit(el.here(), 'back'))""#,
    r#" data-on:scroll__window__debounce.200ms="el.keep()""#,
    r#" data-on:datastar-fetch__capture="(({type, argsRaw}, sent, page) => (type == 'datastar-patch-elements'"#,
    r#" && (el.forms = Array.from(el.querySelectorAll('form'), form => [form, el.posts(form)])), sent)"#,
    r#" ? type == 'error' ? sent.failed = true : type == 'datastar-go' ? (sent.to = argsRaw.to, sent.afresh = argsRaw.afresh)"#,
    r#" : page ? (sent.to = el.dataset.at, sent.afresh = true, evt.stopImmediatePropagation()) : el.guard(argsRaw.elements)"#,
    r#" : type == 'datastar-go' ? el.leave(new URL(argsRaw.to, location), argsRaw.afresh)"#,
    r#" : page && !argsRaw.elements.includes(' data-at=') ? evt.stopImmediatePropagation()"#,
    r#" : type == 'datastar-patch-elements' && el.guard(argsRaw.elements, page))"#,
    r#"(evt.detail, el.sent.get(evt.detail.el), evt.detail.type == 'datastar-patch-elements'"#,
    r#" && evt.detail.argsRaw.elements?.includes('</body>'))""#,
    r#" data-on:datastar-fetch="(({type, el: from, argsRaw}) => (from == el && (type.startsWith('datastar-')"#,
    r#" ? (el.heard = Date.now(), el.lost = false) : type == 'retrying' && (el.lost = true)), type == 'datastar-patch-elements' && (el.hold(false), el.look(),"#,
    r#" el.forms?.forEach(([form, posts]) => posts == el.posts(form) || el.renew(form)), !argsRaw.elements?.includes('</body>')"#,
    r#" ? el.dataset.seen = '' : (el.shown === false && !['typing', 'grow', 'answer'].includes(el.by)"#,
    r#" && el.querySelectorAll('form[data-visit=live]').forEach(el.renew), el.shown = true, el.dataset.at == el.at ||"#,
    r#" (stays => (stays || (el.moves++, el.typing = null, el.querySelectorAll('form').forEach(el.renew)),"#,
    r#" el.dataset.at == el.here() || (el.by == 'back' || el.by == 'typing' || stays && el.near() && el.by != 'stay'"#,
    r#" ? history.replaceState(history.state, '', el.dataset.at) : history.pushState(stays ? {y: scrollY} : null, '', el.dataset.at)),"#,
    r#" stays || scrollTo(0, el.by == 'back' && el.y || 0)))"#,
    r#"(el.by == 'typing' || el.near() && el.path(el.dataset.at) == el.path(el.at))))))(evt.detail)""#,
    r#" data-on-interval__duration.10s="'live' in el.dataset && !document.hidden && Date.now() - el.heard > 40000"#,
    r#" && el.follow()""#,
);

/// The attributes of the layout's `<body>`: `<body{{ askamastar::body() }}>`. They load links and forms in place, keep
/// the address bar and the history on the page shown, and follow the page's changes. A layout that has [`head`] needs
/// them, since the forms of its actions are sent by the `<body>`.
///
/// While a page is on its way, the `<body>` is `aria-busy`.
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
/// - An address on another site, or with a fragment.
///
/// `data-visit="stay"` and `data-visit="more"` on an `<a href>` are what [`stay`](crate::Address::stay) and
/// [`more`](crate::Address::more) write, for a component to pass on. `stay` can be on an element around the links
/// instead, such as the row a component draws tabs in.
///
/// What turns out not to be a page is asked for again by the browser. `rel="external"` is for what should be asked for
/// once, such as a link that signs somebody in or works one time.
///
/// Without scripts, the same page works by loading each address whole.
#[must_use]
pub fn body() -> Html {
    let Some(here) = here() else {
        // Drawn by something other than its route, such as a test of the template.
        return Html::new();
    };
    let at = here.address.replace('&', "&#38;");
    let live = if here.live { " data-live" } else { "" };
    Html::trusted(format!(r#" data-at="{at}" {SEEN}{live}{ATTRIBUTES}"#))
}

/// `page` with its version written in.
pub fn versioned(page: &str, version: &str) -> Html {
    Html::trusted(page.replacen(SEEN, &format!("data-seen=\"{version}\""), 1))
}
