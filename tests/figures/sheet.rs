//! What the figures are drawn with: the colours and the typeface of the site, which are kōan's, on a ground of their own.
//! The accent is only ever what changed.

use std::fmt::Write as _;

/// How far it is from one letter to the next, of those that are ten high.
pub const STEP: f32 = 6.0;

/// Geist Mono, with the letters that the figures use. An image is drawn without whatever is not in it.
const LETTERS: &[u8] = include_bytes!("font/letters.woff2");

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Plain,
    /// A name over other things.
    Strong,
    /// This changed.
    Changed,
    /// What is less to the point.
    Quiet,
    /// Something that is there and says nothing.
    Faint,
    /// What a card is made of, and the line around one.
    Card,
    Rule,
    /// What the cards are on.
    Ground,
}

impl Ink {
    /// Each with its class, and its colour in the dark and in the light.
    const ALL: [(Self, &str, [&str; 2]); 8] = [
        (Self::Plain, "k", ["#ccc", "#333"]),
        (Self::Strong, "s", STRONG),
        (Self::Changed, "n", CHANGED),
        (Self::Quiet, "q", ["#919191", "#666"]),
        (Self::Faint, "f", ["#4d4d4d", "#c4c4c4"]),
        (Self::Card, "c", ["#2a2a2a", "#f2f2f2"]),
        (Self::Rule, "r", ["#383838", "#e0e0e0"]),
        (Self::Ground, "g", GROUND),
    ];

    fn class(self) -> &'static str {
        let (_, class, _) = Self::ALL[self as usize];
        class
    }
}

pub const CHANGED: [&str; 2] = ["#7dd3a7", "#1f7a50"];
pub const STRONG: [&str; 2] = ["#fff", "#111"];
pub const GROUND: [&str; 2] = ["#1e1e1e", "#fff"];

/// What each ink fills and draws in the scheme that is `nth`.
fn colours(nth: usize) -> String {
    Ink::ALL
        .map(|(_, class, colours)| {
            let colour = colours[nth];
            format!(".f{class}{{fill:{colour}}}.n{class}{{stroke:{colour}}}")
        })
        .concat()
}

/// Bytes as text, as a file has another within it.
fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for three in bytes.chunks(3) {
        let at = |nth: usize| u32::from(three.get(nth).copied().unwrap_or_default());
        let bits = at(0) << 16 | at(1) << 8 | at(2);
        for nth in 0..4 {
            if nth > three.len() {
                text.push('=');
            } else {
                let letter = bits >> (18 - 6 * nth) & 63;
                text.push(char::from(LETTERS[letter as usize]));
            }
        }
    }
    text
}

/// A figure being drawn.
pub struct Sheet {
    width: f32,
    height: f32,
    style: String,
    body: String,
}

/// A number as short as it can be written.
pub fn n(value: f32) -> String {
    let value = (value * 10.0).round() / 10.0;
    let text = format!("{value}");
    match text.strip_prefix("0.") {
        Some(rest) => format!(".{rest}"),
        None => match text.strip_prefix("-0.") {
            Some(rest) => format!("-.{rest}"),
            None => text,
        },
    }
}

pub fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

/// How wide `text` is in letters that are ten times `tenth` high.
pub fn width(text: &str, tenth: f32) -> f32 {
    let letters = u16::try_from(text.chars().count()).unwrap();
    (f32::from(letters) * STEP - 1.0) * tenth
}

impl Sheet {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            style: String::new(),
            body: String::new(),
        }
    }

    /// Rules for this figure alone.
    pub fn style(&mut self, css: &str) {
        self.style.push_str(css);
        self.style.push('\n');
    }

    /// A group with these attributes, and what is drawn by `inside` in it.
    pub fn group(&mut self, attributes: &str, inside: impl FnOnce(&mut Self)) {
        writeln!(self.body, "<g {attributes}>").unwrap();
        inside(self);
        self.body.push_str("</g>\n");
    }

    /// `text` with the top of its capitals at `y`, in letters that are all as wide as one another whatever font there is.
    pub fn text(&mut self, x: f32, y: f32, tenth: f32, ink: Ink, text: &str) {
        let (long, high) = (n(width(text, tenth)), n(tenth * 10.0));
        let (x, y) = (n(x), n(y + tenth * 7.0));
        let (class, text) = (ink.class(), escaped(text));
        writeln!(
            self.body,
            "<text class=\"f{class}\" x=\"{x}\" y=\"{y}\" font-size=\"{high}\" textLength=\"{long}\">{text}</text>"
        )
        .unwrap();
    }

    /// `text` on the line at `y`, in letters that are `size` high.
    pub fn words(&mut self, (x, y): (f32, f32), size: f32, ink: Ink, more: &str, text: &str) {
        let (x, y, size) = (n(x), n(y), n(size));
        let (class, text) = (ink.class(), escaped(text));
        writeln!(
            self.body,
            "<text class=\"f{class}\" x=\"{x}\" y=\"{y}\" font-size=\"{size}\"{more}>{text}</text>"
        )
        .unwrap();
    }

    pub fn text_end(&mut self, x: f32, y: f32, tenth: f32, ink: Ink, text: &str) {
        self.text(x - width(text, tenth), y, tenth, ink, text);
    }

    pub fn text_mid(&mut self, x: f32, y: f32, tenth: f32, ink: Ink, text: &str) {
        self.text(x - width(text, tenth) / 2.0, y, tenth, ink, text);
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, ink: Ink) {
        let (x, y, w, h) = (n(x), n(y), n(w), n(h));
        let class = ink.class();
        writeln!(
            self.body,
            "<path class=\"f{class}\" d=\"M{x} {y}h{w}v{h}h-{w}z\"/>"
        )
        .unwrap();
    }

    /// A square of one ink in a line of another.
    pub fn framed(&mut self, (x, y): (f32, f32), (w, h): (f32, f32), ink: Ink, line: Ink) {
        let (x, y, w, h) = (n(x + 0.5), n(y + 0.5), n(w - 1.0), n(h - 1.0));
        let (ink, line) = (ink.class(), line.class());
        writeln!(
            self.body,
            "<path class=\"f{ink} n{line}\" d=\"M{x} {y}h{w}v{h}h-{w}z\"/>"
        )
        .unwrap();
    }

    pub fn rule(&mut self, x: f32, y: f32, w: f32, ink: Ink) {
        self.line(&[(x, y), (x + w, y)], 1.0, ink);
    }

    /// A line through `points` that is `thick`.
    pub fn line(&mut self, points: &[(f32, f32)], thick: f32, ink: Ink) {
        let class = ink.class();
        let path = path(points);
        let thick = n(thick);
        writeln!(
            self.body,
            "<path fill=\"none\" class=\"n{class}\" stroke-width=\"{thick}\" d=\"{path}\"/>"
        )
        .unwrap();
    }

    pub fn shape(&mut self, points: &[(f32, f32)], ink: Ink) {
        let class = ink.class();
        let path = path(points);
        writeln!(self.body, "<path class=\"f{class}\" d=\"{path}z\"/>").unwrap();
    }

    /// The head of an arrow whose point is at `x`, `y`.
    pub fn arrow(&mut self, (x, y): (f32, f32), to: Side, ink: Ink) {
        let (l, h) = (11.0, 7.0);
        let points = match to {
            Side::Right => [(x, y), (x - l, y - h), (x - l, y + h)],
            Side::Left => [(x, y), (x + l, y - h), (x + l, y + h)],
            Side::Up => [(x, y), (x - h, y + l), (x + h, y + l)],
        };
        self.shape(&points, ink);
    }

    /// A card, and what is on it, whose `0, 0` is its corner.
    pub fn card(&mut self, at: (f32, f32), size: (f32, f32), inside: impl FnOnce(&mut Self)) {
        let place = format!("transform=\"translate({} {})\"", n(at.0), n(at.1));
        self.group(&place, |sheet| {
            sheet.framed((0.0, 0.0), size, Ink::Card, Ink::Rule);
            inside(sheet);
        });
    }

    /// The figure as a file, with what it says for somebody who cannot see it.
    pub fn file(self, says: &str) -> String {
        let (w, h) = (n(self.width), n(self.height));
        let (style, body, says) = (&self.style, &self.body, escaped(says));
        let (dark, light, font) = (colours(0), colours(1), base64(LETTERS));
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img">
<title>{says}</title>
<style>
@font-face{{font-family:letters;src:url(data:font/woff2;base64,{font})}}
text{{font-family:letters,ui-monospace,Menlo,Consolas,monospace;white-space:pre}}
{dark}
@media(prefers-color-scheme:light){{{light}}}
{style}</style>
<rect width="{w}" height="{h}" class="fg"/>
{body}</svg>
"#
        )
    }
}

#[derive(Clone, Copy)]
pub enum Side {
    Right,
    Left,
    Up,
}

fn path(points: &[(f32, f32)]) -> String {
    let mut path = String::new();
    for (nth, (x, y)) in points.iter().enumerate() {
        let to = if nth == 0 { 'M' } else { 'L' };
        write!(path, "{to}{} {}", n(*x), n(*y)).unwrap();
    }
    path
}
