//! What the site shows is built into it: the figures, the code that the docs are cut from, and a font of the letters that
//! the figures are lettered with.

use std::fmt::Write as _;
use std::fs::{read_dir, read_to_string, write};
use std::path::{Path, PathBuf};

use kurbo::{BezPath, Point};
use write_fonts::tables::cmap::Cmap;
use write_fonts::tables::glyf::{
    Anchor, Bbox, Component, ComponentFlags, CompositeGlyph, GlyfLocaBuilder, Glyph, SimpleGlyph,
    Transform,
};
use write_fonts::tables::head::Head;
use write_fonts::tables::hhea::Hhea;
use write_fonts::tables::hmtx::{Hmtx, LongMetric};
use write_fonts::tables::maxp::Maxp;
use write_fonts::tables::name::{Name, NameRecord};
use write_fonts::tables::os2::Os2;
use write_fonts::tables::post::Post;
use write_fonts::types::{FWord, GlyphId, NameId, UfWord};
use write_fonts::{FontBuilder, OffsetMarker};

const LETTERS: &str = "../tests/figures/letters.txt";

fn main() {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for path in [
        LETTERS,
        "../docs",
        "../examples",
        "../templates",
        "../Cargo.toml",
        "../changelog.d/unreleased",
        "assets/scene",
        "assets/ring",
        "build.rs",
        "src",
    ] {
        println!("cargo::rerun-if-changed={path}");
    }
    write(
        out.join("dots.ttf"),
        font(&read_to_string(LETTERS).unwrap()),
    )
    .unwrap();

    let mut figures = Vec::new();
    files(Path::new("../docs"), "svg", &mut figures);
    let mut examples = Vec::new();
    files(Path::new("../examples"), "rs", &mut examples);
    files(Path::new("../examples"), "css", &mut examples);
    files(Path::new("../templates"), "html", &mut examples);
    files(Path::new("../site/src"), "rs", &mut examples);
    let embedded = [("FIGURES", figures), ("EXAMPLES", examples)].map(|(name, files)| {
        let mut list = format!("pub const {name}: &[(&str, &str)] = &[\n");
        for file in files {
            let name = file.strip_prefix("..").unwrap().display().to_string();
            let path = file.canonicalize().unwrap().display().to_string();
            writeln!(list, "    ({name:?}, include_str!({path:?})),").unwrap();
        }
        list + "];\n"
    });
    let scenes = [("SCENE", "assets/scene"), ("RING", "assets/ring")].map(|(name, folder)| {
        let mut pictures = Vec::new();
        files(Path::new(folder), "webp", &mut pictures);
        let mut list = format!("pub const {name}: &[(&str, &[u8])] = &[\n");
        for picture in pictures {
            let name = picture.file_name().unwrap().display().to_string();
            let path = picture.canonicalize().unwrap().display().to_string();
            writeln!(list, "    ({name:?}, include_bytes!({path:?})),").unwrap();
        }
        list + "];\n"
    });
    // GitHub names the commit that it builds. Anywhere else what is built may be in none.
    println!("cargo::rerun-if-env-changed=GITHUB_SHA");
    let built = format!(
        "pub const AHEAD_OF: Option<&str> = {:?};\npub const COMMIT: Option<&str> = {:?};\n",
        ahead_of(),
        std::env::var("GITHUB_SHA").ok()
    );
    write(
        out.join("embedded.rs"),
        embedded.concat() + &scenes.concat() + &built,
    )
    .unwrap();
}

/// The version that crates.io has, while there are changes in the repository that wait for the next one.
fn ahead_of() -> Option<String> {
    let folder = Path::new("../changelog.d/unreleased");
    let mut waiting = Vec::new();
    if folder.is_dir() {
        files(folder, "md", &mut waiting);
    }
    let manifest = read_to_string("../Cargo.toml").unwrap();
    let mut lines = manifest.lines();
    let version = lines.find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'));
    let version = version.expect("the crates have a version");
    (!waiting.is_empty()).then(|| version.to_owned())
}

/// Every file of a kind in a folder, in an order that is always the same.
fn files(folder: &Path, kind: &str, all: &mut Vec<PathBuf>) {
    let entries = read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    let mut entries: Vec<_> = entries.collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            files(&path, kind, all);
        } else if path.extension().is_some_and(|is| is == kind) {
            all.push(path);
        }
    }
}

/// From one dot to the next, of the thousand units that the font's size is.
const DOT: i16 = 100;
const ADVANCE: u16 = 600;
/// Seven dots stand on the line, and two hang under it.
const ABOVE: i16 = 700;
const BELOW: i16 = -200;

/// The letters as a font. There is one dot in it, and a letter says where it goes.
fn font(letters: &str) -> Vec<u8> {
    let mut letters: Vec<(char, Vec<(i16, i16)>)> = letters.split("\n\n").flat_map(block).collect();
    letters.push((' ', Vec::new()));
    letters.sort();

    let mut glyphs = GlyfLocaBuilder::new();
    glyphs.add_glyph(&Glyph::Empty).unwrap();
    glyphs.add_glyph(&dot()).unwrap();
    let mut metrics = vec![LongMetric::new(ADVANCE, 0); 2];
    let mut places = Vec::new();
    for (letter, dots) in &letters {
        glyphs.add_glyph(&placed(dots)).unwrap();
        places.push((*letter, GlyphId::new(u32::try_from(metrics.len()).unwrap())));
        let left = dots.iter().map(|(x, _)| *x).min().unwrap_or(0);
        metrics.push(LongMetric::new(ADVANCE, left));
    }
    let (glyf, loca, format) = glyphs.build();
    let count = u16::try_from(metrics.len()).unwrap();
    let most = letters.iter().map(|(_, dots)| dots.len()).max().unwrap();
    let most = u16::try_from(most).unwrap();

    let head = Head {
        units_per_em: 1000,
        x_max: 500,
        y_min: BELOW,
        y_max: ABOVE,
        lowest_rec_ppem: 10,
        index_to_loc_format: format as i16,
        ..Head::default()
    };
    let hhea = Hhea {
        ascender: FWord::new(ABOVE + DOT),
        descender: FWord::new(BELOW),
        advance_width_max: UfWord::new(ADVANCE),
        number_of_h_metrics: count,
        ..Hhea::default()
    };
    let maxp = Maxp {
        num_glyphs: count,
        max_points: Some(16),
        max_contours: Some(1),
        max_composite_points: Some(most * 16),
        max_composite_contours: Some(most),
        max_zones: Some(2),
        max_twilight_points: Some(0),
        max_storage: Some(0),
        max_function_defs: Some(0),
        max_instruction_defs: Some(0),
        max_stack_elements: Some(0),
        max_size_of_instructions: Some(0),
        max_component_elements: Some(most),
        max_component_depth: Some(1),
    };
    let os2 = Os2 {
        x_avg_char_width: 600,
        us_weight_class: 400,
        us_width_class: 5,
        s_typo_ascender: ABOVE + DOT,
        s_typo_descender: BELOW,
        us_win_ascent: 800,
        us_win_descent: 200,
        us_first_char_index: 32,
        us_last_char_index: u16::MAX,
        sx_height: Some(500),
        s_cap_height: Some(700),
        // Latin, in Windows' first page of it.
        ul_unicode_range_1: 1,
        ul_code_page_range_1: Some(1),
        ul_code_page_range_2: Some(0),
        us_default_char: Some(0),
        us_break_char: Some(32),
        us_max_context: Some(0),
        ..Os2::default()
    };
    let named = [(1, "Dots"), (2, "Regular"), (4, "Dots"), (6, "Dots")];
    let named = named.map(|(id, name)| {
        let name = OffsetMarker::new(name.to_owned());
        NameRecord::new(3, 1, 0x809, NameId::new(id), name)
    });
    let mut font = FontBuilder::new();
    font.add_table(&head).unwrap();
    font.add_table(&hhea).unwrap();
    font.add_table(&maxp).unwrap();
    font.add_table(&os2).unwrap();
    font.add_table(&Hmtx::new(metrics, Vec::new())).unwrap();
    font.add_table(&Cmap::from_mappings(places).unwrap())
        .unwrap();
    font.add_table(&loca).unwrap();
    font.add_table(&glyf).unwrap();
    font.add_table(&Name::new(named.to_vec())).unwrap();
    font.add_table(&Post::default()).unwrap();
    font.build()
}

/// The one dot, wherever a letter has one.
fn placed(dots: &[(i16, i16)]) -> Glyph {
    let mut drawn: Option<CompositeGlyph> = None;
    for &(x, y) in dots {
        let flags = ComponentFlags {
            round_xy_to_grid: false,
            ..ComponentFlags::default()
        };
        let anchor = Anchor::Offset { x, y };
        let part = Component::new(GlyphId::new(1), anchor, Transform::default(), flags);
        let around = Bbox {
            x_min: x,
            y_min: y,
            x_max: x + DOT,
            y_max: y + DOT,
        };
        match &mut drawn {
            Some(drawn) => drawn.add_component(part, around),
            None => drawn = Some(CompositeGlyph::new(part, around)),
        }
    }
    drawn.map_or(Glyph::Empty, Glyph::Composite)
}

/// The letters that a line names, each with where its dots are.
fn block(block: &str) -> Vec<(char, Vec<(i16, i16)>)> {
    let mut lines = block.lines();
    let names = lines.next().unwrap().chars().enumerate();
    let lines: Vec<&str> = lines.collect();
    let letters = names.filter(|(_, letter)| *letter != ' ');
    let dots_at = |column: usize| {
        let rows = lines.iter().zip((-2..7).rev());
        rows.flat_map(move |(line, y)| {
            let dots = line.chars().skip(column).zip(0..5);
            dots.filter(|(dot, _)| *dot == '#')
                .map(move |(_, x)| (x * DOT, y * DOT))
        })
        .collect()
    };
    letters
        .map(|(column, letter)| (letter, dots_at(column)))
        .collect()
}

/// A circle, of eight curves.
fn dot() -> SimpleGlyph {
    let middle = f64::from(DOT) / 2.0;
    let radius = middle * 0.94;
    let at = |eighths: f64, far: f64| {
        let turn = -eighths * std::f64::consts::FRAC_PI_4;
        Point::new(
            (middle + turn.cos() * far).round(),
            (middle + turn.sin() * far).round(),
        )
    };
    let corner = radius / (std::f64::consts::FRAC_PI_8).cos();
    let mut path = BezPath::new();
    path.move_to(at(0.0, radius));
    for eighth in 0..8 {
        let eighth = f64::from(eighth);
        path.quad_to(at(eighth + 0.5, corner), at(eighth + 1.0, radius));
    }
    path.close_path();
    SimpleGlyph::from_bezpath(&path).unwrap()
}
