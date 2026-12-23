//! What the figures are drawn with: white cards on a dark ground, and one red, which is only ever what changed.

use std::fmt::Write as _;

/// How far it is from one letter to the next, of those that are ten high.
pub const STEP: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Black,
    White,
    /// This changed.
    Red,
    /// The same, on the ground and not on a card.
    Bright,
    /// What is less to the point.
    Quiet,
}

impl Ink {
    fn class(self) -> &'static str {
        match self {
            Self::Black => "k",
            Self::White => "w",
            Self::Red => "r",
            Self::Bright => "b",
            Self::Quiet => "q",
        }
    }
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

    pub fn raw(&mut self, svg: &str) {
        self.body.push_str(svg);
        self.body.push('\n');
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

    /// `text` as an application has it, on the line at `y`. How wide it comes out is the font's to say.
    pub fn words(&mut self, (x, y): (f32, f32), size: f32, ink: Ink, more: &str, text: &str) {
        let (x, y, size) = (n(x), n(y), n(size));
        let (class, text) = (ink.class(), escaped(text));
        writeln!(
            self.body,
            "<text class=\"a f{class}\" x=\"{x}\" y=\"{y}\" font-size=\"{size}\"{more}>{text}</text>"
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

    pub fn rounded(&mut self, (x, y): (f32, f32), (w, h): (f32, f32), round: f32, ink: Ink) {
        let (x, y, w, h, round) = (n(x), n(y), n(w), n(h), n(round));
        let class = ink.class();
        writeln!(
            self.body,
            "<rect class=\"f{class}\" x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{round}\"/>"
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
            "<path class=\"n{class}\" stroke-width=\"{thick}\" d=\"{path}\"/>"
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

    /// A white card, and what is on it, whose `0, 0` is its corner.
    pub fn card(&mut self, at: (f32, f32), size: (f32, f32), inside: impl FnOnce(&mut Self)) {
        let place = format!("transform=\"translate({} {})\"", n(at.0), n(at.1));
        self.group(&place, |sheet| {
            sheet.rounded((0.0, 0.0), size, 6.0, Ink::White);
            inside(sheet);
        });
    }

    /// The figure as a file, with what it says for somebody who cannot see it.
    pub fn file(self, says: &str) -> String {
        let (w, h) = (n(self.width), n(self.height));
        let (style, body, says) = (&self.style, &self.body, escaped(says));
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img">
<title>{says}</title>
<style>
text{{font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,"DejaVu Sans Mono",monospace;font-weight:500;white-space:pre}}
.a{{font-family:system-ui,"Helvetica Neue",Helvetica,Arial,sans-serif;font-weight:400}}
.fk{{fill:#101d27}}.fw{{fill:#fff}}.fr{{fill:#d8001a}}.fb{{fill:#ff5c6b}}.fq{{fill:#5d6b76}}
.nk{{stroke:#101d27}}.nw{{stroke:#fff}}.nr{{stroke:#d8001a}}.nb{{stroke:#ff5c6b}}.nq{{stroke:#c9d2d9}}
.nk,.nw,.nr,.nb,.nq{{fill:none}}
{style}</style>
<rect width="{w}" height="{h}" rx="12" fill="#0b2436"/>
{body}</svg>
"##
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
