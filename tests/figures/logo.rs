//! The logo: five slips of paper, each laid over the next with room for a spike in the middle, which make a star. One of
//! them has changed.

use std::f32::consts::TAU;
use std::fmt::Write as _;

use crate::sheet::{CHANGED, GROUND, STRONG};

type Point = (f32, f32);

pub struct Star {
    /// From the middle to a tip.
    pub reach: f32,
    /// Where two slips meet, as a part of that.
    pub waist: f32,
    /// The room in the middle.
    pub hole: f32,
    /// Between two slips.
    pub gap: f32,
    pub middle: Point,
}

/// As it is shown wherever there is room for it.
const LOGO: Star = Star {
    reach: 31.0,
    waist: 0.43,
    hole: 4.0,
    gap: 2.0,
    middle: (32.0, 34.6),
};

/// As it is in a tab, where one dot is four of these.
const ICON: Star = Star {
    reach: 32.5,
    waist: 0.47,
    hole: 4.0,
    gap: 3.0,
    middle: (32.0, 35.0),
};

/// A line through a point.
#[derive(Clone, Copy)]
struct Line {
    from: Point,
    way: Point,
}

impl Line {
    fn between(from: Point, to: Point) -> Self {
        let way = (to.0 - from.0, to.1 - from.1);
        Self { from, way }
    }

    /// The same line, moved to its side. Its way is one long.
    fn aside(self, far: f32) -> Self {
        let from = (
            self.from.0 - self.way.1 * far,
            self.from.1 + self.way.0 * far,
        );
        Self { from, ..self }
    }

    fn meets(self, other: Self) -> Point {
        let across = |a: Point, b: Point| a.0 * b.1 - a.1 * b.0;
        let to = (other.from.0 - self.from.0, other.from.1 - self.from.1);
        let far = across(to, other.way) / across(self.way, other.way);
        (
            self.from.0 + self.way.0 * far,
            self.from.1 + self.way.1 * far,
        )
    }
}

impl Star {
    /// Clockwise from the one at the top, the corners of each slip.
    fn slips(&self) -> [[Point; 4]; 5] {
        let at = |far: f32, fifths: f32| {
            let (sin, cos) = (fifths * TAU / 5.0).sin_cos();
            (far * sin, -far * cos)
        };
        let fifths = [0.0_f32, 1.0, 2.0, 3.0, 4.0];
        let waists = fifths.map(|nth| at(self.reach * self.waist, nth + 0.5));
        // Each slip is cut along a line from a waist that goes past the middle, as far from it as the hole is wide.
        let cuts = waists.map(|from| {
            let far = from.0.hypot(from.1);
            let (sin, cos) = ((-from.1).atan2(-from.0) + (self.hole / far).asin()).sin_cos();
            Line {
                from,
                way: (cos, sin),
            }
        });
        let half = self.gap / 2.0;
        [0, 1, 2, 3, 4].map(|nth| {
            let before = (nth + 4) % 5;
            let tip = at(self.reach, fifths[nth]);
            let (over, under) = (cuts[nth].aside(half), cuts[before].aside(-half));
            let corners = [
                tip,
                Line::between(tip, waists[nth]).meets(over),
                over.meets(under),
                under.meets(Line::between(tip, waists[before])),
            ];
            corners.map(|(x, y)| (x + self.middle.0, y + self.middle.1))
        })
    }

    fn drawn(&self) -> String {
        let mut slips = String::new();
        for (nth, corners) in self.slips().iter().enumerate() {
            let class = if nth == 1 { " class=\"r\"" } else { "" };
            let [a, b, c, d] = corners.map(|(x, y)| format!("{x:.2} {y:.2}"));
            writeln!(slips, "<path{class} d=\"M{a}L{b}L{c}L{d}Z\"/>").unwrap();
        }
        slips
    }
}

pub const SAYS: &str = "A star of five slips of paper, one of them green.";

/// What the slips are filled with, in the dark and in the light.
fn colours() -> String {
    let [dark, light] = [0, 1].map(|nth| {
        let (slip, changed) = (STRONG[nth], CHANGED[nth]);
        format!("path{{fill:{slip}}}path.r{{fill:{changed}}}")
    });
    format!("{dark}@media(prefers-color-scheme:light){{{light}}}")
}

/// On a ground of its own, as the figures are, so that it is seen on a page of any colour.
pub fn logo() -> String {
    let (slips, colours, [dark, light]) = (LOGO.drawn(), colours(), GROUND);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-10 -10 84 84" width="84" height="84" role="img">
<title>{SAYS}</title>
<style>rect{{fill:{dark}}}@media(prefers-color-scheme:light){{rect{{fill:{light}}}}}{colours}</style>
<rect x="-10" y="-10" width="84" height="84"/>
{slips}</svg>
"#
    )
}

/// In a browser's tab there is no room for a ground, and the browser says what colour the tab is.
pub fn icon() -> String {
    let (slips, colours) = (ICON.drawn(), colours());
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
<title>{SAYS}</title>
<style>{colours}</style>
{slips}</svg>
"#
    )
}
