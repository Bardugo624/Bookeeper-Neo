//! Inter, loaded once per weight, and text measuring with the glyph advances.
use std::sync::OnceLock;

use krilla::text::Font;
use ttf_parser::{Face, GlyphId};

use super::Weight;

pub const ELLIPSIS: char = '\u{2026}';

static REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
static SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");
static BOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-Bold.ttf");

pub struct Loaded {
    pub face: Face<'static>,
    pub font: Font,
}

fn load(bytes: &'static [u8]) -> Loaded {
    Loaded {
        face: Face::parse(bytes, 0).expect("Inter parses"),
        font: Font::new(bytes.to_vec().into(), 0).expect("Inter loads in krilla"),
    }
}

pub fn bytes(weight: Weight) -> &'static [u8] {
    match weight {
        Weight::Regular => REGULAR,
        Weight::SemiBold => SEMIBOLD,
        Weight::Bold => BOLD,
    }
}

pub fn loaded(weight: Weight) -> &'static Loaded {
    static R: OnceLock<Loaded> = OnceLock::new();
    static S: OnceLock<Loaded> = OnceLock::new();
    static B: OnceLock<Loaded> = OnceLock::new();
    let cell = match weight {
        Weight::Regular => &R,
        Weight::SemiBold => &S,
        Weight::Bold => &B,
    };
    cell.get_or_init(|| load(bytes(weight)))
}

fn advance(l: &Loaded, c: char) -> f32 {
    let gid = l.face.glyph_index(c).unwrap_or(GlyphId(0));
    let adv = l.face.glyph_hor_advance(gid).unwrap_or(0);
    f32::from(adv) / f32::from(l.face.units_per_em())
}

/// Width of `text` in points at `size_pt`.
pub fn width_pt(weight: Weight, text: &str, size_pt: f32) -> f32 {
    let l = loaded(weight);
    text.chars().map(|c| advance(l, c)).sum::<f32>() * size_pt
}

/// `text` cut to at most `max_pt` points, ending with an ellipsis when something was cut.
pub fn truncate(weight: Weight, text: &str, size_pt: f32, max_pt: f32) -> String {
    if width_pt(weight, text, size_pt) <= max_pt {
        return text.to_string();
    }
    let l = loaded(weight);
    let mut w = advance(l, ELLIPSIS) * size_pt;
    let mut out = String::new();
    for c in text.chars() {
        w += advance(l, c) * size_pt;
        if w > max_pt {
            break;
        }
        out.push(c);
    }
    let trimmed = out.trim_end().len();
    out.truncate(trimmed);
    out.push(ELLIPSIS);
    out
}

/// The largest size in `min..=max` (steps of 0.1 pt) at which `text` fits `avail_pt`;
/// `min` when nothing larger fits.
pub fn fit_size(weight: Weight, text: &str, avail_pt: f32, max: f32, min: f32) -> f32 {
    let at_one = width_pt(weight, text, 1.0);
    if at_one <= 0.0 {
        return max;
    }
    let raw = (avail_pt / at_one).min(max);
    ((raw * 10.0).floor() / 10.0).max(min)
}
