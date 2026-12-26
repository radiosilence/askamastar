//! Elements that are the browser's once they are on the page.

use std::fmt::Display;

use askama_datastar::Html;

/// What [`keep`] writes. Askama escapes `"` in text, so this is found only where that put it.
pub(crate) const KEEP: &str = " data-keep=\"\" data-ignore-morph=\"\"";

/// The attributes of an element that is left alone while its page is open: `<div{{ askamastar::keep("sheets") }}>`,
/// where `sheets` becomes its `id`, by which it is known from one drawing to the next. No other element has the same.
///
/// Everything else on a page is made what the server last drew, so what the browser alone knows of it is lost when the
/// page is drawn again: that a dialog is open, what was read into it, a message raised by a script. An element with
/// these is as the server drew it when the page is opened, and after that is changed only by what is patched into it by
/// name. Another page has its own, and so has the same page once it is loaded [`afresh`](crate::afresh()), as after signing out.
///
/// Going back shows it as the server first drew it, with what its fields said as the page was left. The server's own
/// takes its place with the answer, unless somebody is in it or has typed there by then. A field is as it was drawn if
/// what it said may be private: a password, a one-time code, something of a payment card, or whatever has
/// `autocomplete="off"`, on the field or on its form. So is one whose form was still being sent, one that a `form`
/// attribute ties to a form it is not in, and one whose attributes, or those of its form or of a button in that, have
/// changed since, as those of another row have. What says how they look or what state they are in may change.
///
/// Two things are not seen by that. An action on an element around the field may have become another row's while the
/// field did not change, so it goes on the field, its form or a button in the form. And only a form from
/// [`form`](crate::Action::form) is known to be on its way, so the text of one that a `@post` of your own sends is
/// there again if the page is left before the answer.
///
/// A page is its address, the search included, so following a link to `?page=2` leaves it for another. The exceptions are
/// a search that is being typed, and a link written with [`stay`](crate::Address::stay) or
/// [`more`](crate::Address::more): what is kept stays for as long as the path is the same. So nothing in it should be
/// drawn from the address, such as a link that exports what was searched for. An element that moves from one list to
/// another is put there as the server drew it, but for one that moves within the [`rest`](crate::rest()) of a list.
///
/// What is inside stays, so an `id` in there belongs to nothing outside, then or later: what is sent for that would be put
/// in here if this comes first.
///
/// It is not compared, so what is different each time it is drawn, such as the time, belongs in one too. The same goes
/// for the attributes written after these. For that its end tag has to be written, not left to be implied as a `<li>`'s
/// can be.
#[must_use]
pub fn keep(id: impl Display) -> Html {
    let id = id.to_string().replace('&', "&#38;").replace('"', "&#34;");
    Html::trusted(format!(" id=\"{id}\"{KEEP}"))
}

#[cfg(test)]
mod tests {
    use super::keep;

    #[test]
    fn an_id_stays_in_its_attribute() {
        let html = keep("a\" onclick=\"b&quot;").to_string();
        assert!(html.starts_with(" id=\"a&#34; onclick=&#34;b&#38;quot;\" data-keep"));
    }
}
