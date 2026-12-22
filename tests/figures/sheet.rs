//! What the figures are drawn with: paper, lettering made of dots, and one red, which is only ever what changed.

use std::collections::BTreeSet;
use std::fmt::Write as _;

/// Every letter as it is drawn: a line that names them, and nine of dots, two of them under the line it stands on.
const LETTERS: &str = include_str!("letters.txt");

/// How far it is from one letter to the next, in dots.
pub const STEP: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Black,
    White,
    /// This changed.
    Red,
}

impl Ink {
    fn class(self) -> &'static str {
        match self {
            Self::Black => "k",
            Self::White => "w",
            Self::Red => "r",
        }
    }
}

/// A figure being drawn.
pub struct Sheet {
    width: f32,
    height: f32,
    letters: BTreeSet<char>,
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

/// How wide `text` is at `dot` from one dot to the next.
pub fn width(text: &str, dot: f32) -> f32 {
    let letters = u16::try_from(text.chars().count()).unwrap();
    (f32::from(letters) * STEP - 1.0) * dot
}

impl Sheet {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            letters: BTreeSet::new(),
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

    /// `text` with the top of its capitals at `y`, and `dot` from one dot to the next.
    pub fn text(&mut self, x: f32, y: f32, dot: f32, ink: Ink, text: &str) {
        let mut line = String::new();
        let mut at = 0.0;
        for letter in text.chars() {
            if letter != ' ' {
                self.letters.insert(letter);
                let id = u32::from(letter);
                if at == 0.0 {
                    write!(line, "<use href=\"#l{id}\"/>").unwrap();
                } else {
                    write!(line, "<use href=\"#l{id}\" x=\"{at}\"/>").unwrap();
                }
            }
            at += STEP;
        }
        let (x, y) = (n(x + dot / 2.0), n(y + dot / 2.0));
        let class = ink.class();
        writeln!(
            self.body,
            "<g class=\"{class}\" transform=\"translate({x} {y}) scale({dot})\">{line}</g>"
        )
        .unwrap();
    }

    pub fn text_end(&mut self, x: f32, y: f32, dot: f32, ink: Ink, text: &str) {
        self.text(x - width(text, dot), y, dot, ink, text);
    }

    pub fn text_mid(&mut self, x: f32, y: f32, dot: f32, ink: Ink, text: &str) {
        self.text(x - width(text, dot) / 2.0, y, dot, ink, text);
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

    /// A row of dots across a paper, as a printer rules a line.
    pub fn rule(&mut self, x: f32, y: f32, w: f32, dot: f32, ink: Ink) {
        let (x, y, w) = (n(x + dot / 2.0), n(y + dot / 2.0), n(w - dot));
        let class = ink.class();
        let (thick, gap) = (n(dot * 0.92), n(dot * 2.0));
        writeln!(self.body, "<path class=\"l{class}\" stroke-width=\"{thick}\" stroke-dasharray=\"0 {gap}\" d=\"M{x} {y}h{w}\"/>").unwrap();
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

    /// A paper torn off at the bottom, and what is printed on it, whose `0, 0` is its corner. It hangs from the middle
    /// of its top, turned by `tilt` degrees.
    pub fn paper(&mut self, paper: Paper, inside: impl FnOnce(&mut Self)) {
        let Paper {
            at: (x, y),
            size: (w, h),
            tilt,
            ink,
            attributes,
        } = paper;
        let turn = if tilt == 0.0 {
            String::new()
        } else {
            format!(" rotate({} {} 0)", n(tilt), n(w / 2.0))
        };
        let place = format!("translate({} {}){turn}", n(x), n(y));
        // The teeth of the bar that it was torn on.
        let teeth = (w / 7.0).round();
        let half = w / teeth / 2.0;
        let mut torn = format!("M0 0h{}v{}", n(w), n(h - 5.0));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "some tens"
        )]
        for tooth in 0..teeth as usize {
            let _ = tooth;
            write!(torn, "l-{half:.2} 5l-{half:.2} -5").unwrap();
        }
        let class = ink.class();
        let open = format!("transform=\"{place}\"");
        self.group(&open, |sheet| {
            if attributes.is_empty() {
                sheet.raw(&format!("<path class=\"p f{class}\" d=\"{torn}z\"/>"));
                inside(sheet);
            } else {
                sheet.group(attributes, |sheet| {
                    sheet.raw(&format!("<path class=\"p f{class}\" d=\"{torn}z\"/>"));
                    inside(sheet);
                });
            }
        });
    }

    /// The steel rail that the tickets hang from, from one side to the other. What is under it is drawn first.
    pub fn rail(&mut self, x: f32, y: f32, w: f32) {
        self.rect(x, y - 2.0, w, 26.0, Ink::Black);
        for (at, thick) in [(0.0, 9.0), (11.5, 5.0), (18.5, 2.5), (22.5, 1.0)] {
            self.rect(x, y + at, w, thick, Ink::White);
        }
    }

    /// The figure as a file, with what it says for somebody who cannot see it.
    pub fn file(&self, says: &str) -> String {
        let (w, h) = (n(self.width), n(self.height));
        let mut letters = String::new();
        for &letter in &self.letters {
            let id = u32::from(letter);
            write!(letters, "<path id=\"l{id}\" d=\"{}\"/>", dots(letter)).unwrap();
        }
        let (style, body) = (&self.style, &self.body);
        // What hangs out of the picture stops short of its edge, whatever colour the page around it is.
        let (across, down) = (n(self.width - 16.0), n(self.height - 16.0));
        let says = escaped(says);
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img">
<title>{says}</title>
<style>
.fk{{fill:#000}}.fw{{fill:#fff}}.fr{{fill:#e8001c}}
.k,.w,.r{{stroke-linecap:round;stroke-width:.94}}
.k,.lk,.nk{{stroke:#000}}.w,.lw,.nw{{stroke:#fff}}.r,.lr,.nr{{stroke:#e8001c}}
.lk,.lw,.lr{{stroke-linecap:round}}.nk,.nw,.nr{{fill:none}}
.p{{stroke:#000;stroke-width:2.5}}
@media (prefers-reduced-motion:no-preference){{.r,.fr,.nr,.lr{{animation:print .5s steps(9) .7s backwards}}@keyframes print{{from{{clip-path:inset(-9px 100% -9px -9px)}}to{{clip-path:inset(-9px)}}}}}}
{style}</style>
<defs>{letters}</defs>
<path d="M0 0h{w}v{h}H0z"/>
{body}<path fill-rule="evenodd" d="M0 0h{w}v{h}H0zM8 8v{down}h{across}V8z"/>
</svg>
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

#[derive(Clone, Copy)]
pub struct Paper<'a> {
    pub at: (f32, f32),
    pub size: (f32, f32),
    pub tilt: f32,
    pub ink: Ink,
    /// Of a group around it, for what moves.
    pub attributes: &'a str,
}

fn path(points: &[(f32, f32)]) -> String {
    let mut path = String::new();
    for (nth, (x, y)) in points.iter().enumerate() {
        let to = if nth == 0 { 'M' } else { 'L' };
        write!(path, "{to}{} {}", n(*x), n(*y)).unwrap();
    }
    path
}

/// Where the dots of a letter are, each a line of no length with round ends.
fn dots(letter: char) -> String {
    for block in LETTERS.split("\n\n") {
        let mut lines = block.lines();
        let names = lines.next().unwrap();
        let Some(column) = names.chars().position(|name| name == letter) else {
            continue;
        };
        let mut path = String::new();
        for (y, line) in lines.enumerate() {
            for (x, dot) in line.chars().skip(column).take(5).enumerate() {
                if dot == '#' {
                    write!(path, "M{x} {y}h0").unwrap();
                }
            }
        }
        return path;
    }
    panic!("there is no {letter} in letters.txt");
}
