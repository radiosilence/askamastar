//! The rest of a long list, which a page asks for by itself once it is shown.

use std::fmt::Display;
use std::hash::BuildHasher as _;

use askama_datastar::Html;
use axum::extract::OriginalUri;
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse as _, Response};
use foldhash::fast::FixedState;
use percent_encoding::{NON_ALPHANUMERIC, percent_decode, utf8_percent_encode};

use crate::body::PAGE;
use crate::drawn::{attribute, elements, kept, tag, tag_around};
use crate::keep::keep;
use crate::under::first;

/// The header that asks for what is inside an element of a page, and has its `id`.
const REST: HeaderName = HeaderName::from_static("askamastar-rest");

/// The header that says which pieces of it the browser has.
const HAS: HeaderName = HeaderName::from_static("askamastar-has");

/// The header of a request that goes beside a visit, to the address of that: which list it is that the browser has.
const BESIDE: HeaderName = HeaderName::from_static("askamastar-beside");

/// The header that says which link such an answer is of, by where that leads and its version.
const OF: HeaderName = HeaderName::from_static("askamastar-of");

/// What [`rest`] writes after what [`keep()`](crate::keep()) does.
pub const PIECES: &str = " data-pieces=\"\"";

/// What comes after each thing that the answer says. In HTML it is a space, and as such it is written in what is drawn.
const END: char = '\u{c}';

/// The attributes of the element that the rest of a long list is put in: `<div{{ askamastar::rest("rest") }}>`, where
/// `rest` becomes its `id`. [`Address::rest`](crate::Address::rest) has what it is for.
///
/// Each element that is directly in it is a piece of the list. It is [kept](crate::keep()), but for no longer than the
/// page has the same address. A search that is typed or a link that stays on the page has it drawn again, unless the page
/// that comes says that the list is the same.
///
/// Something in a piece can be kept as well, but not the piece itself, which would not be brought up to date then.
/// After going back it is the server's own, if that has changed by then, unless somebody is in it or has typed there.
#[must_use]
pub fn rest(id: impl Display) -> Html {
    Html::trusted(format!("{}{PIECES}", keep(id)))
}

/// What the link to a page with all of its list has, once it says where that is. The address, the `id` and the version are
/// data, which this reads.
///
/// It gives the `<body>` its `rest`, which has what follows. A page without such a link never does.
///
/// - A list is `held` by the address of its page and the `id` of its element: its pieces in order, each with its height
///   and that without its padding and border, and the version that it was all there at. `it` is the element of a piece
///   and the hash that it was sent with, and may be in several lists. There is only `room` for as many of those as two
///   lists have, since thousands of elements each is a lot for a phone, and the list that was on the page longest ago
///   goes first. Short ones count as forty. Lists that have the same pieces are of no more addresses than there are
///   pages to go back to, and the one shown.
/// - An element stays on the page as a visit is made that `stay`s, where the link that comes names the `same` list. At
///   the new address it has a list of its own, of the same pieces and of no version. One that is to be patched is copied
///   first for the lists of other addresses that have it, so going back finds each as it was left. What is kept in a copy
///   is as it was `drawn`, as in a page, since a script has only the one that stays.
/// - `look` is called after each patch and as a visit ends, and may be at any other time. It finds the elements, and
///   everything else goes by those that were `shown` then, since looking through a page this long takes a while. A list
///   that the page has no link to any more is taken off it. An element that is new to the page has what is held put in
///   it, an empty element for each piece as high as that was, before the page is scrolled to where it was left. Those in
///   sight are put in place of theirs before anything is drawn. A page that comes without what was in it, as one that is
///   loaded again does, is as high as it was at once. The link says how the list stands, whatever it was drawn with.
/// - `work` puts the others back, the nearest first, and then asks for what there is of a version that the page has not
///   had. It does one thing at a time. What is asked for is not given up for a newer version, which may come faster than
///   the answer does; that is asked for next, a while later. A visit has it `stop`, since the connection is wanted for
///   that, but for a visit back: somebody who scrolls would see the empty copies.
/// - `ask` says which pieces are held. The answer begins with the hash of every piece in order, and then has those that
///   are not. So one that was cut short is known from one that is whole, and a piece that is still wanted further down is
///   not written over. One that is not is given to Datastar with what takes its place, for what is focused and typed in it
///   to stay. Any other is put in as it is, and compared with nothing. The hashes that count are those that were `sent`:
///   one that is patched meanwhile stays where the answer has it as it was, and is asked for once more after that, since
///   the answer may be older than the patch. What is in the element and no piece, as something that an action put
///   there, is taken out first: the answer has it, if it is of the list. A piece that something took out while the answer
///   comes has all of it asked for once more.
/// - A row that is in another piece than before, which its `id` says, is the element that it was, and so is one that is
///   a piece by itself. Datastar looks for one only inside what it patches, so each is put in the piece before that is
///   patched, and a piece that there was none of begins as an empty one if it has any. It comes out of a piece that is
///   not `wanted` as it was sent, or is one that was `lost`: a patch took it off the page, which has the piece before and
///   the head of the list lose a row before the piece comes that has it now. A piece is made the list's `own` before a
///   row is taken out of it: the lists of other addresses have a copy.
/// - Those that were `lost` are in no page, so that nothing finds or starts them there. They are forgotten ten seconds
///   later, or a minute if the list is still asked for by then, and as a list is `put` on the page. What was in a list
///   that is taken off the page is none of them, since it is held for its address, and neither is what was `old`.
/// - The page and the list are told of a change by different answers, and either may come first. A row that goes from one to
///   the other may so be there already, drawn anew, as the one that it was is `lost`, or come later without Datastar having
///   found that. They `meet` as soon as only the new one is on the page: the other takes its place, and Datastar makes it
///   what the new one says. If somebody is in the new one, or has `used` a field or a form of it, that stays, and what is
///   in the other is forgotten with it. That is noted apart from what is `typed`, which has no ticks after a patch. Nor do
///   they meet within the page or within the list, where one that was taken off and comes again may be meant to be another.
/// - A row that somebody is writing in goes on having the focus. It is `move`d and not taken out, and has a `seat` in the
///   list, out of sight, until its piece comes or the answer ends. Where the browser cannot move it, or it was in the head
///   of the list, it is given the focus back once it is there, unless something else has it by then or somebody has
///   pressed anything since, as to close a phone's keyboard. So is one that a patch moves out of the rest. One inside
///   something kept stays where it is: the server does not know what a script put there.
/// - An `id` that a piece has twice, as of an icon that is in each of its rows, says nothing of where any of them was.
/// - One that did not come waits for a press, or for the page to be in sight or connected `again`: a phone that is locked
///   breaks what is on its way. The browser may say so only after that, so one that is on its way then is tried once more
///   if it fails. Where the answer `leads` elsewhere, as to sign in, or is a refusal, asking again would have the same
///   answer, so a press is a visit like any other.
/// - What is asked for goes `beside` a visit that leaves the list on the page, so that what opens in it is there as soon
///   as the page is. Only the new page has the link to all of it, so the request is for the page, and the server draws
///   that, reads the link in it and then what that leads to. It answers with nothing if the list is another one. What
///   comes counts only if the link on the page says the same by then, its version included, and if the pieces are those
///   that the request said. Otherwise it is asked for as any other. It ends with the `work` that it is for, or that has
///   no use for it, as a next visit begins, and as this one is given up before its page is there. Something typed may end
///   the visit after that, which leaves it alone.
/// - `turn` is waited for before each, for as many to be put in between two frames as leave those short. What a piece
///   takes is mostly the browser's to do after it is there, so the frames are timed and not this.
/// - `waits` is whether something is still to come. What was pressed is marked until then where the list `stays`, since it
///   may be only the rest that shows what the press did. Of any other list the page shows that.
/// - A piece that something was patched in is not as it was sent, so its hash is dropped, and so is the version of a list
///   of another address that has it, which is asked for again there. That is also the one before, as a page comes that
///   takes an element out of it. Datastar writes in it as well,
///   by its attributes, and that is no such change. So what is `seen` counts only if it is from `before` a patch to
///   `after` it, which are in one task.
/// - What was typed or opened in a piece is not there as it comes `back`, as with a page.
/// - What is kept in a piece is left as it is while the page is open, though the server may draw it otherwise by then. The
///   piece is `stale` if it does, and all of it is asked for again as the list is `put` on the page once more. What was
///   kept in it as it was put there is `old` until the list is what the server has, and makes room for the server's own if
///   that `differs`, unless somebody is in it or has typed there since. So it is as in the rest of a page gone back to.
///   A page that is `stored` says the version that the list had, so it is no word of the server's. Where the page that
///   comes has a row of the rest among the first, its patch takes the row there, so what is kept in it goes before that.
const ATTRIBUTES: &str = concat!(
    r#" data-init="document.body.rest ??= ((body, rest, held, seen) => {"#,
    r#" rest.held = held; let shown = []; const boxes = () => shown.filter(box => box.isConnected), at = box => body.dataset.at + ' ' + box.id;"#,
    r#" const left = new MutationObserver(() => {}), lost = new Map(), used = new WeakSet(), seat = document.createElement('div'); let focus = null, old = [], patched = null;"#,
    r#" left.observe(body, {childList: true, subtree: true}); seat.style.cssText = 'position: absolute; height: 0; overflow: clip';"#,
    r#" const name = one => one.getAttribute('id');"#,
    r#" const move = (to, one, before) => { const had = document.activeElement; try { to.moveBefore(one, before); } catch { to.insertBefore(one, before); }"#,
    r#" if (had != document.activeElement && one.contains(had)) had.focus({preventScroll: true}); };"#,
    r#" const lose = (gone, had, in_rest = false, give = null) => { const noted = [body.typed, body.touched].flatMap(all => Array.from(all).filter(one => gone.some(row => row.contains(one))).map(one => [all, one]));"#,
    r#" const rows = gone.flatMap(one => [one, ...one.querySelectorAll('[id]')]).filter(one => name(one) && !one.closest('[data-pieces]')).map(row => ({row, noted, had, in_rest, give}));"#,
    r#" rows.forEach(one => lost.set(name(one.row), one)); const forget = (times = 5) => setTimeout(() => times && rest.waits() ? forget(times - 1)"#,
    r#" : rows.forEach(one => lost.get(name(one.row)) == one && lost.delete(name(one.row))), 10000); rows.length && forget();"#,
    r#" const all = patched ? rows : Array.from(lost.values()); all.length && Promise.resolve().then(() => all.forEach(meet)); };"#,
    r#" const drop = row => [row, ...row.querySelectorAll('[id]')].forEach(one => lost.delete(name(one)));"#,
    r#" const found = row => { const was = lost.get(name(row)); was?.give?.(row); was?.noted.forEach(([all, one]) => all.add(one)); drop(row); return was; };"#,
    r#" const tell = argsRaw => { const version = body.dataset.seen; body.deafen();"#,
    r#" document.dispatchEvent(new CustomEvent('datastar-fetch', {detail: {type: 'datastar-patch-elements', el: shown[0], argsRaw}})); body.dataset.seen = version; };"#,
    r#" const meet = was => { const {row, had, in_rest} = was, [one, other] = document.querySelectorAll('#' + CSS.escape(name(row)));"#,
    r#" if (!one || other || lost.get(name(row)) != was || !boxes().some(({list}) => list) || !one.closest('[data-pieces]') != in_rest || one.localName != row.localName) return;"#,
    r#" if (one.contains(document.activeElement) || Array.from(one.querySelectorAll('*')).some(at => used.has(at))) return drop(row);"#,
    r#" boxes().forEach(({list}) => list?.pieces.forEach(piece => { if (!piece.it.at.contains(one)) return; const it = own(list, piece); if (it.at == one) it.at = row; }));"#,
    r#" one.querySelectorAll('[data-keep]').forEach(kept => kept.setAttribute('data-ignore-morph', '')); const elements = one.outerHTML;"#,
    r#" found(row); one.replaceWith(row); tell({elements});"#,
    r#" if (had && document.activeElement == body && row.contains(had)) had.focus({preventScroll: true}); };"#,
    r#" const paced = (many = 1, left = 1, last = 0) => async () => { if (--left > 0) return;"#,
    r#" const now = await new Promise(requestAnimationFrame), took = now - last;"#,
    r#" left = many = last && took > 60 ? Math.ceil(many / 2) : took < 40 ? Math.min(20, many + 1) : many; last = now; };"#,
    r#" const outer = at => Array.from(at.querySelectorAll('[data-keep]')).filter(kept => !at.contains(kept.parentElement.closest('[data-keep]')));"#,
    r#" const back = (list, piece) => {"#,
    r#" const {at} = piece.it; at.querySelectorAll('form').forEach(body.renew); at.querySelectorAll('input, select, textarea').forEach(body.blank);"#,
    r#" at.querySelectorAll('dialog[open]').forEach(dialog => dialog.removeAttribute('open'));"#,
    r#" outer(at).forEach(kept => list.old?.add(kept));"#,
    r#" at.style.containIntrinsicBlockSize = 'auto ' + piece.inner + 'px'; piece.copy.replaceWith(at); piece.copy = null; };"#,
    r#" const away = list => list.pieces.filter(piece => piece.copy).map(piece => (({top, bottom}) =>"#,
    r#" [Math.max(0, top - innerHeight, -bottom), piece])(piece.copy.getBoundingClientRect())).sort(([a], [b]) => a - b);"#,
    r#" const halt = list => { list?.stop?.abort(); list?.beside?.stop.abort(); if (list) list.stop = list.asking = list.beside = null; };"#,
    r#" const room = () => { for (const [key, list] of [...held]) { const lists = [...held.values()].map(({pieces}) => pieces);"#,
    r#" if (new Set(lists.flat().map(({it}) => it)).size <= 2 * Math.max(40, ...lists.map(({length}) => length))"#,
    r#" && new Set([...held.keys()].map(key => key.split(' ')[0])).size < 10) return;"#,
    r#" shown.some(box => box.list == list) || held.delete(key); } };"#,
    r#" const put = (box, list) => { halt(list); lost.clear(); box.list = list;"#,
    r#" list.old = new Set(); list.stored = !!body.dress; list.pieces.forEach(({it}) => { if (it.stale) it.hash = '', list.version = null; });"#,
    r#" box.replaceChildren(...list.pieces.map(piece => { const {at} = piece.it, copy = piece.copy = document.createElement(at.localName);"#,
    r#" copy.className = at.className; copy.style.cssText = at.style.cssText; copy.style.boxSizing = 'border-box'; copy.style.height = piece.high + 'px'; return copy; }));"#,
    r#" const was = (!body.by || body.by == 'back') && !list.is_whole && history.state?.rest?.[box.id];"#,
    r#" if (was) { box.style.minHeight = was + 'px'; body.by || scrollTo(0, history.state.y); }"#,
    r#" seen.observe(box, {subtree: true, childList: true, attributes: true, characterData: true});"#,
    r#" Promise.resolve().then(() => away(list).forEach(([far, piece]) => far || back(list, piece))); };"#,
    r#" const says = (box, {link, is_whole, asking, failed}) => { const has_failed = failed == link.dataset.version;"#,
    r#" link.hidden = !!is_whole && !has_failed; link.ariaBusy = asking ? true : null; link.toggleAttribute('data-failed', has_failed);"#,
    r#" if (is_whole || has_failed) box.style.minHeight = ''; };"#,
    r#" const copy = at => { const one = at.cloneNode(true), [from, to] = [at, one].map(one => Array.from(one.querySelectorAll('[data-keep]')));"#,
    r#" to.forEach((kept, nth) => { const html = body.drawn.get(from[nth]); if (html) kept.insertAdjacentHTML('beforebegin', html), body.drawn.set(kept.previousElementSibling, html); kept.remove(); });"#,
    r#" return one; };"#,
    r#" const own = (list, piece) => { const {it} = piece; it.at.contains(body.pressed) && body.press();"#,
    r#" if ([...held.values()].some(other => other != list && other.pieces.some(one => one.it == it))) { piece.it = {...it}; it.at = copy(it.at); }"#,
    r#" return piece.it; };"#,
    r#" const has = ({pieces}) => pieces.map(({it}, nth) => nth < 600 ? it.hash : '').join(' ');"#,
    r#" const get = (box, href, has, signal, more) => fetch(href, {mode: 'same-origin', cache: 'no-store', priority: 'low', signal,"#,
    r#" headers: {'datastar-request': 'true', 'askamastar-rest': encodeURIComponent(box.id), 'askamastar-has': has, ...more}});"#,
    r#" const comes = () => body.ariaBusy || rest.waits(true) || body.press();"#,
    r#" const ask = async (box, list, signal, turn) => {"#,
    r#" list.retry = list.leads = false; const pieces = list.pieces = list.pieces.filter(({it}) => it.at.parentNode == box); let text = '';"#,
    r#" const known = new Set(pieces.map(({it}) => it.at)); Array.from(box.children).forEach(one => known.has(one) || one.remove());"#,
    r#" pieces.slice(600).forEach(({it}) => it.hash = ''); pieces.forEach(({it}) => it.sent = it.hash);"#,
    r#" const {link, beside} = list, of = link.getAttribute('href') + ' ' + link.dataset.version, had = has(list); list.beside = null;"#,
    r#" signal.addEventListener('abort', () => beside?.stop.abort()); let answer = beside?.had == had && await beside.answer; signal.throwIfAborted();"#,
    r#" if (!answer || !answer.ok || answer.redirected || decodeURIComponent(answer.headers.get('askamastar-of') ?? '') != of)"#,
    r#" { beside?.stop.abort(); answer = await get(box, link.href, had, signal); }"#,
    r#" if (answer.redirected) { body.pages.clear(); rest.clear(); }"#,
    r#" if (answer.redirected || !answer.ok || answer.headers.get('askamastar-page') != body.dataset.under) {"#,
    r#" list.leads = answer.redirected || answer.status < 500; throw 0; }"#,
    r#" const reader = answer.body.pipeThrough(new TextDecoderStream()).getReader();"#,
    r#" const next = async () => { for (;;) { const end = text.indexOf('\f');"#,
    r#" if (end >= 0) { const one = text.slice(0, end); text = text.slice(end + 1); return one; }"#,
    r#" const {done, value} = await reader.read(); if (done) throw 0; text += value; } };"#,
    r#" const all = (await next()).split(' ').filter(Boolean), wanted = new Set(all); list.version = null;"#,
    r#" for (const [nth, hash] of all.entries()) { const now = pieces[nth], was = now?.it; if (was && was.at.parentNode != box) { list.retry = true; throw 0; }"#,
    r#" if (was?.sent == hash) continue;"#,
    r#" const from = pieces.findIndex(({it}, at) => at > nth && it.sent == hash);"#,
    r#" if (from > 0) { const [piece] = pieces.splice(from, 1); pieces.splice(nth, 0, piece); move(box, piece.it.at, was.at); continue; }"#,
    r#" const html = await next(); await turn(); signal.throwIfAborted();"#,
    r#" if (was && was.at.parentNode != box) { list.retry = true; throw 0; } room();"#,
    r#" const template = document.createElement('template'); template.innerHTML = html; const one = template.content.firstElementChild;"#,
    r#" const news = new Map(Array.from(template.content.querySelectorAll('[data-keep]'), kept =>"#,
    r#" { kept.removeAttribute('data-ignore-morph'); const html = kept.outerHTML; body.drawn.set(kept, html); return [name(kept), html]; }));"#,
    r#" const differs = kept => news.has(name(kept)) && news.get(name(kept)) != body.drawn.get(kept);"#,
    r#" const ids = 'keep' in one.dataset ? null : Array.from(one.querySelectorAll('[id]'), name);"#,
    r#" const of = row => { const at = row.closest('[data-pieces] > *'); return pieces.find(({it}) => it.at == at); };"#,
    r#" const find = id => { const row = document.getElementById(id) ?? lost.get(id)?.row, from = row && of(row);"#,
    r#" return row && (!row.isConnected || seat.contains(row) || from && !wanted.has(from.it.sent)) ? row : null; };"#,
    r#" const rows = (ids ?? []).filter(id => ids.indexOf(id) == ids.lastIndexOf(id)).map(find).filter(Boolean), same = ids && name(one) && find(name(one));"#,
    r#" let piece = now, had = null; const take = row => { const from = of(row); if (from && from != piece) own(list, from).hash = '';"#,
    r#" const was = found(row); if (was && row.contains(was.had)) had = was.had; };"#,
    r#" if (!was || wanted.has(was.sent) || same && same != was.at) { const from = same && pieces.findIndex(({it}) => it.at == same);"#,
    r#" piece = from >= 0 && same ? pieces.splice(from, 1)[0] : {it: {at: same ?? (rows.length ? one.cloneNode(false) : one), hash: '', sent: hash}};"#,
    r#" if (same) take(same); const {at} = piece.it; move(box, at, now?.it.at ?? null); pieces.splice(nth, 0, piece); if (at == one) { piece.it.hash = hash; continue; } }"#,
    r#" const {at} = own(list, piece), writes = document.activeElement; let goes = null;"#,
    r#" if (ids && at.contains(writes)) for (let one = writes; one != at; one = one.parentNode)"#,
    r#" if (name(one)) goes = !ids.includes(name(one)) ? one : one.hasAttribute('data-keep') ? null : goes;"#,
    r#" if (goes) { move(box, seat, at.nextSibling); move(seat, goes, null); }"#,
    r#" rows.forEach(row => { if (!at.contains(row)) take(row), move(at, row, null); });"#,
    r#" outer(at).forEach(kept => list.old?.has(kept) && differs(kept) && !kept.contains(document.activeElement) && kept.remove());"#,
    r#" const keeps = new Set(outer(at));"#,
    r#" const place = Array.from(box.children).indexOf(at); patched = at;"#,
    r#" tell({elements: html, selector: '#' + CSS.escape(box.id) + ' > :nth-child(' + (place + 1) + ')'});"#,
    r#" patched = null; const patch = box.children[place], kept = outer(patch);"#,
    r#" kept.forEach(one => keeps.has(one) || news.has(name(one)) && body.drawn.set(one, news.get(name(one))));"#,
    r#" piece.it = {at: patch, hash, sent: hash, stale: kept.some(differs)};"#,
    r#" const last = writes == body ? had : writes; if (last && document.activeElement == body && last != body && body.contains(last)) last.focus({preventScroll: true}); }"#,
    r#" const off = pieces.splice(all.length), gone = off.map(({it}) => it.at), last = document.activeElement; gone.forEach(at => at.remove());"#,
    r#" lose(gone, last, true, row => off.forEach(piece => piece.it.at.contains(row) && own(list, piece))); };"#,
    r#" const rise = box => { if (seat.parentNode && seat.parentNode != box) return; const gone = Array.from(seat.children), had = document.activeElement;"#,
    r#" seat.remove(); seat.replaceChildren(); if (box.isConnected && box.list) lose(gone, had, true); };"#,
    r#" const work = async (box, list) => { if (list.stop) return;"#,
    r#" const stop = list.stop = new AbortController(), {signal} = stop, turn = paced(); let version;"#,
    r#" try { await null; for (const [, piece] of away(list)) { await turn(); if (signal.aborted || box.list != list) return; piece.copy && back(list, piece); }"#,
    r#" for (;;) { if (signal.aborted || box.list != list || body.ariaBusy) return; if (!list.stored && list.version == list.link.dataset.version) list.old = null;"#,
    r#" if ([list.version, list.failed].includes(list.link.dataset.version)) { list.beside?.stop.abort(); list.beside = null; return; }"#,
    r#" if (version != null) { version = null; await new Promise(done => setTimeout(done, 2000)); continue; }"#,
    r#" version = list.link.dataset.version; list.asking = true; says(box, list); await ask(box, list, signal, turn).finally(() => rise(box));"#,
    r#" list.version = list.pieces.every(({it}) => it.hash) ? version : null; list.is_whole = true; list.asking = list.stays = false; says(box, list); comes(); } }"#,
    r#" catch { if (!signal.aborted) stop.abort(), list.retry || (list.failed = version), setTimeout(rest.look); }"#,
    r#" finally { if (list.stop == stop) { list.stop = null; list.asking = false; box.list == list && says(box, list); comes(); } } };"#,
    r#" rest.waits = stays => boxes().some(({list}) => list && (!stays || list.stays) && ![list.version, list.failed].includes(list.link.dataset.version));"#,
    r#" rest.same = (box, page) => { const of = box.list?.link.dataset.list; return of != null && Array.from(new DOMParser().parseFromString(page, 'text/html')"#,
    r#".querySelectorAll('a[data-visit=rest]')).some(({dataset}) => dataset.rest == box.id && dataset.list == of); };"#,
    r#" rest.stop = () => boxes().forEach(({list}) => { halt(list); if (list) list.failed = null; });"#,
    r#" rest.beside = url => { const [to, is] = [url, body.dataset.at].map(at => new URL(at, location));"#,
    r#" if (to.pathname == is.pathname && to.search != is.search) boxes().forEach(box => { const {list} = box, of = list?.link.dataset.list; if (of == null) return;"#,
    r#" const had = has(list), stop = new AbortController(); body.visiting.signal.addEventListener('abort', () => body.shown || stop.abort()); list.beside = {had, stop,"#,
    r#" answer: get(box, to, had, stop.signal, {'askamastar-beside': encodeURIComponent(of)}).catch(() => null)}; }); };"#,
    r#" rest.clear = () => (held.clear(), lost.clear());"#,
    r#" rest.high = () => { const high = boxes().filter(box => box.list).map(box => [box.id, box.offsetHeight]); return high.length ? {rest: Object.fromEntries(high)} : {}; };"#,
    r#" rest.before = (page, elements) => { seen.takeRecords(); page && elements && !body.dress && boxes().forEach(({list}) => { if (!list) return;"#,
    r#" list.stored = false; if (!list.old?.size) return; const to = new DOMParser().parseFromString(elements, 'text/html');"#,
    r#" list.old.forEach(kept => { const one = to.getElementById(name(kept)); if (!one || one.closest('[data-pieces]')) return; one.removeAttribute('data-ignore-morph');"#,
    r#" one.outerHTML == body.drawn.get(kept) || kept.contains(document.activeElement) || kept.remove(); }); });"#,
    r#" left.takeRecords(); focus = document.activeElement; old = Array.from(body.old); page && boxes().forEach(({list}) => list?.pieces.forEach(piece =>"#,
    r#" { if (piece.copy) return; const {at} = piece.it, style = getComputedStyle(at); piece.high = at.getBoundingClientRect().height;"#,
    r#" piece.inner = ['paddingTop', 'paddingBottom', 'borderTopWidth', 'borderBottomWidth'].reduce((high, side) => high - parseFloat(style[side]), piece.high); })); };"#,
    r#" rest.after = () => { const changed = seen.takeRecords(), gone = left.takeRecords();"#,
    r#" if (boxes().some(({list}) => list)) [true, false].forEach(in_rest => lose(gone.flatMap(({target, removedNodes}) => !target.closest('[data-pieces]') == in_rest ? []"#,
    r#" : Array.from(removedNodes).filter(one => one.nodeType == 1 && !one.isConnected && !old.includes(one) && (one == patched || !shown.includes(target)))), focus, in_rest));"#,
    r#" if (focus?.isConnected && document.activeElement == body && gone.some(({removedNodes}) => Array.from(removedNodes).some(one => one.contains(focus))))"#,
    r#" focus.focus({preventScroll: true}); if (!changed.length) return;"#,
    r#" const ours = boxes().filter(box => box.list?.key == at(box)).map(({list}) => list);"#,
    r#" boxes().flatMap(({list}) => list?.pieces ?? []).filter(({it}) => changed.some(({target}) => it.at.contains(target))).forEach(({it}) => { it.hash = '';"#,
    r#" held.forEach(list => ours.includes(list) || list.pieces.some(piece => piece.it == it) && (list.version = null)); }); };"#,
    r#" rest.press = link => { const list = document.getElementById(link.dataset.rest)?.list; if (!list || list.leads) return false;"#,
    r#" list.failed = null; rest.look(); return true; };"#,
    r#" rest.look = () => { const found = Array.from(body.querySelectorAll('[data-pieces], a[data-visit=rest]'));"#,
    r#" shown = found.filter(one => 'pieces' in one.dataset); const links = new Map(found.filter(one => one.dataset.rest).map(link => [link.dataset.rest, link]));"#,
    r#" shown.forEach(box => { const link = links.get(box.id);"#,
    r#" if (!link) { if (box.list) halt(box.list), box.list = null, box.style.minHeight = '', 'keep' in box.dataset && box.replaceChildren(); return; }"#,
    r#" const key = at(box), was = box.list, list = !was ? held.get(key) ?? {key, pieces: []} : was.key == key ? was"#,
    r#" : {key, stays: true, is_whole: was.is_whole, old: was.old, pieces: was.pieces.map(piece => ({...piece}))}; list.link = link; held.delete(key); held.set(key, list);"#,
    r#" if (!was) list.failed = null, put(box, list); if (was != list) was && ([list.beside, was.beside] = [was.beside]), halt(was), box.list = list; says(box, list); work(box, list); }); room(); };"#,
    r#" const again = () => { if (document.hidden) return; boxes().forEach(({list}) => list && (list.failed = null, list.retry = !!list.stop)); rest.look(); };"#,
    r#" ['input', 'submit'].forEach(type => addEventListener(type, ({target}) => used.add(target), true));"#,
    r#" addEventListener('pointerdown', () => lost.forEach(one => one.had = null), true);"#,
    r#" addEventListener('input', ({target}) => boxes().forEach(({list}) => list?.old?.forEach(kept => kept.contains(target) && list.old.delete(kept))), true);"#,
    r#" addEventListener('online', again); document.addEventListener('visibilitychange', again);"#,
    r#" return rest; })(document.body, {}, new Map(), new MutationObserver(() => {})); document.body.rest.look()""#,
);

fn quoted(text: &str) -> String {
    text.replace('&', "&#38;").replace('"', "&#34;")
}

/// What an attribute says, which was written as `text`. An entity that has a name other than these five is left as it is, so
/// a list that says one is taken for another, and its rest is asked for once the page is there.
fn unquoted(text: &str) -> String {
    let (first, parts) = text
        .split_once('&')
        .map_or((text, None), |(first, rest)| (first, Some(rest)));
    let mut said = first.to_owned();
    for part in parts.into_iter().flat_map(|rest| rest.split('&')) {
        let one = part.split_once(';').and_then(|(name, after)| {
            let c = match name {
                "amp" => '&',
                "quot" => '"',
                "apos" => '\'',
                "lt" => '<',
                "gt" => '>',
                _ => {
                    let number = name.strip_prefix('#')?;
                    let number = match number.strip_prefix(['x', 'X']) {
                        Some(number) => u32::from_str_radix(number, 16),
                        None => number.parse(),
                    };
                    char::from_u32(number.ok()?)?
                }
            };
            Some((c, after))
        });
        if let Some((c, after)) = one {
            said.push(c);
            said.push_str(after);
        } else {
            said.push('&');
            said.push_str(part);
        }
    }
    said
}

/// The attributes of a link to a page with all of its list, for the rest of that to be put in the element `id`.
pub fn link(to: &str, id: impl Display, version: impl Display) -> Html {
    let (to, id) = (to.replace('&', "&#38;"), quoted(&id.to_string()));
    let version = quoted(&version.to_string());
    Html::trusted(format!(
        r#" href="{to}" data-visit="rest" data-rest="{id}" data-version="{version}"{ATTRIBUTES}"#
    ))
}

/// What a page is asked for in place of all of it.
pub struct Asked {
    /// The `id` of the element.
    id: String,
    /// The hash of each piece that the browser has.
    has: Vec<String>,
    /// Which list it is that the browser has, as the link to all of it says, if it is asked for beside a visit.
    pub beside: Option<String>,
}

impl Asked {
    /// `None` if it is asked for all of it.
    pub fn of(headers: &HeaderMap) -> Option<Self> {
        let said = |name| {
            let said = percent_decode(headers.get(name)?.as_bytes());
            Some(said.decode_utf8_lossy().into_owned())
        };
        let id = said(REST)?;
        let has = headers.get(HAS).and_then(|has| has.to_str().ok());
        let has = has.unwrap_or_default().split_ascii_whitespace();
        Some(Self {
            id,
            has: has.map(str::to_owned).collect(),
            beside: said(BESIDE),
        })
    }

    /// The link to all of the `list`, in the page of a visit that was drawn as `html`. `None` if that has another list, or
    /// none.
    pub fn link(&self, html: &str, list: &str) -> Option<Link> {
        let said = format!(
            r#" data-visit="rest" data-rest="{}" data-version=""#,
            quoted(&self.id)
        );
        let at = html.find(&said)?;
        let around = tag(html, tag_around(html, at)?)?.at;
        let of = attribute(&html[around.clone()], "data-list")?;
        let (_, to) = html[around.start..at]
            .strip_suffix('"')?
            .rsplit_once(" href=\"")?;
        let (version, _) = html[at + said.len()..].split_once('"')?;
        (unquoted(of) == list).then(|| Link {
            to: unquoted(to),
            version: unquoted(version),
        })
    }

    /// Answers with that, of the page that was drawn as `html`.
    pub fn answer(mut self, html: &str) -> Response {
        let Some(inside) = kept(html, &self.id) else {
            let nowhere = "This page keeps no such list.";
            return (StatusCode::NOT_FOUND, nowhere).into_response();
        };
        let pieces: Vec<_> = elements(inside).map(|piece| (hash(piece), piece)).collect();
        let hashes: Vec<_> = pieces.iter().map(|(hash, _)| hash.as_str()).collect();
        let mut answer = hashes.join(" ");
        answer.push(END);
        for (hash, piece) in &pieces {
            // Two that are the same are two that the browser has.
            if let Some(had) = self.has.iter().position(|has| has == hash) {
                self.has.swap_remove(had);
                continue;
            }
            answer.extend(piece.chars().map(|c| if c == END { ' ' } else { c }));
            answer.push(END);
        }
        ([(PAGE, first())], Html::trusted(answer)).into_response()
    }
}

/// Has `parts` ask for the address `to`. Not if that has another path, which may be of another page, or of something that the
/// request was not let in for.
pub fn search(parts: &mut Parts, to: &str) -> Option<()> {
    let to: Uri = to.parse().ok()?;
    let asked = parts.extensions.get().map(|OriginalUri(uri)| uri);
    let asked = asked.unwrap_or(&parts.uri).clone();
    if asked.path() != to.path() {
        return None;
    }
    let searching = |uri: &Uri| {
        let query = to.query().unwrap_or_default();
        let mut parts = uri.clone().into_parts();
        parts.path_and_query = Some(format!("{}?{query}", uri.path()).parse().ok()?);
        Uri::from_parts(parts).ok()
    };
    // An application under a path of the site is asked for what comes after that.
    let (within, asked) = (searching(&parts.uri)?, searching(&asked)?);
    parts.uri = within;
    parts.extensions.insert(OriginalUri(asked));
    Some(())
}

/// `answer`, which no cache may take for the page at whose address it is.
pub fn unstored(mut answer: Response) -> Response {
    let no_store = HeaderValue::from_static("no-store");
    answer.headers_mut().insert(header::CACHE_CONTROL, no_store);
    answer
}

/// A link to a page with all of a list.
pub struct Link {
    to: String,
    version: String,
}

impl Link {
    /// Has `parts` ask for what it leads to.
    pub fn follow(&self, parts: &mut Parts) -> Option<()> {
        search(parts, &self.to)
    }

    /// `answer`, which says that it is of this link.
    pub fn answered(&self, mut answer: Response) -> Response {
        let of = format!("{} {}", self.to, self.version);
        let of = utf8_percent_encode(&of, NON_ALPHANUMERIC).to_string();
        if let Ok(of) = of.try_into() {
            answer.headers_mut().insert(OF, of);
        }
        answer
    }
}

/// Eight letters for what `piece` says, since the browser sends those of a long list back in one header.
fn hash(piece: &str) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let hash = FixedState::default().hash_one(piece).to_le_bytes();
    let six = |bits: u32| char::from(LETTERS[(bits & 63) as usize]);
    let three = |of: &[u8]| of.iter().fold(0, |bits, &byte| bits << 8 | u32::from(byte));
    let four = |bits: u32| [bits, bits >> 6, bits >> 12, bits >> 18].map(six);
    let halves = [three(&hash[..3]), three(&hash[3..6])];
    halves.into_iter().flat_map(four).collect()
}

#[cfg(test)]
mod tests {
    use super::{quoted, unquoted};

    #[test]
    fn what_an_attribute_says_is_read_as_a_browser_does() {
        let said = "/a?b=\"c\"&d='<e>'&amp;";
        assert_eq!(unquoted(&quoted(said)), said);
        let written = "/a?b=&quot;c&#x22;&amp;d=&#39;&lt;e&gt;&apos;&amp;amp;";
        assert_eq!(unquoted(written), said);
        assert_eq!(unquoted("a&b;c&"), "a&b;c&");
    }
}
