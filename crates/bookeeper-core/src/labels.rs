//! Label sheets: formats, codes, layout and the PDF.
//!
//! `layout_sheet` computes everything (cells, codes, fitted text runs); `render_sheet`
//! draws exactly that with krilla and Inter. The PDF has no dates and no random ids, so the
//! same data always gives the same bytes.
mod draw;
mod text;

use datamatrix::{DataMatrix, SymbolList};
use serde::{Deserialize, Serialize};

pub use draw::{render_sheet, render_test_page, SCALE_MM};

pub const MM: f32 = 72.0 / 25.4;
pub const PAGE_W_MM: f32 = 210.0;
pub const PAGE_H_MM: f32 = 297.0;
/// Calibration offsets go from -OFFSET_LIMIT_MM to OFFSET_LIMIT_MM.
pub const OFFSET_LIMIT_MM: f32 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FormatId {
    Dorso,
    Striscia,
    Grande,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SheetFormat {
    pub id: FormatId,
    pub cols: u32,
    pub rows: u32,
    pub label_w_mm: f32,
    pub label_h_mm: f32,
    pub margin_left_mm: f32,
    pub margin_top_mm: f32,
    pub pitch_x_mm: f32,
    pub pitch_y_mm: f32,
}

impl SheetFormat {
    pub fn cells(&self) -> u32 {
        self.cols * self.rows
    }
}

static FORMATS: [SheetFormat; 3] = [
    SheetFormat {
        id: FormatId::Dorso,
        cols: 5,
        rows: 13,
        label_w_mm: 38.1,
        label_h_mm: 21.2,
        margin_left_mm: 4.75,
        margin_top_mm: 10.7,
        pitch_x_mm: 40.6,
        pitch_y_mm: 21.2,
    },
    SheetFormat {
        id: FormatId::Striscia,
        cols: 4,
        rows: 21,
        label_w_mm: 46.0,
        label_h_mm: 11.1,
        margin_left_mm: 5.95,
        margin_top_mm: 15.95,
        pitch_x_mm: 50.7,
        pitch_y_mm: 12.7,
    },
    SheetFormat {
        id: FormatId::Grande,
        cols: 4,
        rows: 11,
        label_w_mm: 48.0,
        label_h_mm: 25.0,
        margin_left_mm: 9.0,
        margin_top_mm: 11.0,
        pitch_x_mm: 48.0,
        pitch_y_mm: 25.0,
    },
];

pub fn sheet_format(id: FormatId) -> &'static SheetFormat {
    match id {
        FormatId::Dorso => &FORMATS[0],
        FormatId::Striscia => &FORMATS[1],
        FormatId::Grande => &FORMATS[2],
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location {
    pub label_code: i64,
    /// Shelf row, counted from 1.
    pub row: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LabelItem {
    Book {
        progressive: i64,
        title: String,
        location: Option<Location>,
    },
    Row {
        label_code: i64,
        row: i64,
        shelf_name: String,
    },
    /// The label of a whole cabinet (`SH:<n>`): number, name and, if any, room.
    Shelf {
        label_code: i64,
        shelf_name: String,
        room_name: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    It,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SheetOptions {
    pub format: FormatId,
    /// First cell used on the first page, from 1.
    pub first_cell: u32,
    pub offset_mm: (f32, f32),
    pub outlines: bool,
    pub lang: Lang,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParsedCode {
    Book { progressive: i64 },
    Row { label_code: i64, row: i64 },
    Shelf { label_code: i64 },
}

#[derive(Debug)]
pub struct LabelError(pub String);

impl std::fmt::Display for LabelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "label generation failed: {}", self.0)
    }
}

impl std::error::Error for LabelError {}

pub fn book_code(progressive: i64) -> String {
    format!("BK:{progressive}")
}

pub fn shelf_code(label_code: i64) -> String {
    format!("SH:{label_code}")
}

pub fn row_code(label_code: i64, row: i64) -> String {
    format!("SH:{label_code}.{row}")
}

fn number(s: &str, max_digits: usize) -> Option<i64> {
    let ok = !s.is_empty()
        && s.len() <= max_digits
        && !s.starts_with('0')
        && s.bytes().all(|b| b.is_ascii_digit());
    if ok {
        s.parse().ok()
    } else {
        None
    }
}

/// Accepts `BK:<n>`, `SH:<code>` and `SH:<code>.<row>` (row 1..=12), after trimming; nothing else.
pub fn parse_code(text: &str) -> Option<ParsedCode> {
    let t = text.trim();
    if let Some(rest) = t.strip_prefix("BK:") {
        return number(rest, 10).map(|progressive| ParsedCode::Book { progressive });
    }
    let rest = t.strip_prefix("SH:")?;
    let Some((code, row)) = rest.split_once('.') else {
        return number(rest, 10).map(|label_code| ParsedCode::Shelf { label_code });
    };
    let label_code = number(code, 10)?;
    let row = number(row, 2)?;
    (1..=12)
        .contains(&row)
        .then_some(ParsedCode::Row { label_code, row })
}

/// `"{label_code} · {row}"`, with U+00B7 between two plain spaces.
pub fn location_text(location: &Location) -> String {
    format!("{} \u{b7} {}", location.label_code, location.row)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    SemiBold,
    Bold,
}

/// A line of text; `x_mm` and `baseline_mm` are page coordinates (origin top left).
#[derive(Debug, Clone, PartialEq)]
pub struct TextRun {
    pub text: String,
    pub x_mm: f32,
    pub baseline_mm: f32,
    pub size_pt: f32,
    pub weight: Weight,
}

/// A label placed on a page. `page` counts from 0, `cell` from 1; `x_mm`/`y_mm` is the
/// top left corner of the cell, offset included.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedLabel {
    pub page: u32,
    pub cell: u32,
    pub x_mm: f32,
    pub y_mm: f32,
    pub code: String,
    pub runs: Vec<TextRun>,
}

struct Style {
    pad: f32,
    code: f32,
    gap: f32,
    loc_max: f32,
    loc_min: f32,
    loc_base: f32,
    num_size: f32,
    /// `None`: the number sits on the first line (striscia).
    num_base: Option<f32>,
    title_size: f32,
    title_base: f32,
}

fn style(id: FormatId) -> Style {
    match id {
        FormatId::Dorso => Style {
            pad: 1.6,
            code: 9.0,
            gap: 2.0,
            loc_max: 25.0,
            loc_min: 12.0,
            loc_base: 9.3,
            num_size: 8.0,
            num_base: Some(13.6),
            title_size: 7.0,
            title_base: 17.2,
        },
        FormatId::Striscia => Style {
            pad: 1.3,
            code: 8.4,
            gap: 1.8,
            loc_max: 15.0,
            loc_min: 9.0,
            loc_base: 6.0,
            num_size: 7.5,
            num_base: None,
            title_size: 6.5,
            title_base: 9.4,
        },
        FormatId::Grande => Style {
            pad: 2.0,
            code: 12.0,
            gap: 2.5,
            loc_max: 28.0,
            loc_min: 12.0,
            loc_base: 10.5,
            num_size: 9.0,
            num_base: Some(15.2),
            title_size: 7.5,
            title_base: 19.4,
        },
    }
}

/// Gap between the first-line text and the number on the striscia.
const INLINE_GAP_MM: f32 = 1.6;

/// (left inner margin, side of the Data Matrix box) in mm for a format.
pub fn code_box(id: FormatId) -> (f32, f32) {
    let st = style(id);
    (st.pad, st.code)
}

fn n_text(lang: Lang, n: i64) -> String {
    match lang {
        Lang::It => format!("N. {n}"),
        Lang::En => format!("No. {n}"),
    }
}

fn shelf_text(lang: Lang, row: i64) -> String {
    match lang {
        Lang::It => format!("ripiano {row}"),
        Lang::En => format!("shelf {row}"),
    }
}

struct Ctx<'a> {
    st: &'a Style,
    y: f32,
    text_x: f32,
    text_w_pt: f32,
}

impl Ctx<'_> {
    fn run(&self, text: String, x_mm: f32, base: f32, size_pt: f32, weight: Weight) -> TextRun {
        TextRun {
            text,
            x_mm,
            baseline_mm: self.y + base,
            size_pt,
            weight,
        }
    }
}

fn pt(mm: f32) -> f32 {
    mm * MM
}

fn item_code_and_runs(item: &LabelItem, lang: Lang, c: &Ctx) -> (String, Vec<TextRun>) {
    use text::{fit_size, truncate, width_pt};
    let st = c.st;
    let bold = Weight::Bold;
    let semi = Weight::SemiBold;
    let reg = Weight::Regular;
    let mut runs = Vec::new();
    // The first line: `first` in Bold, then optionally `second` inline (striscia).
    let first_line = |first: String, second: Option<(String, Weight)>, runs: &mut Vec<_>| {
        let reserve = match &second {
            Some((s, w)) => {
                let sw = width_pt(*w, s, st.num_size);
                pt(INLINE_GAP_MM) + sw
            }
            None => 0.0,
        };
        let size = fit_size(bold, &first, c.text_w_pt - reserve, st.loc_max, st.loc_min);
        let fw = width_pt(bold, &first, size);
        let second_x = c.text_x + (fw + pt(INLINE_GAP_MM)) / MM;
        runs.push(c.run(first, c.text_x, st.loc_base, size, bold));
        if let Some((s, w)) = second {
            let avail = c.text_w_pt - fw - pt(INLINE_GAP_MM);
            let s = truncate(w, &s, st.num_size, avail);
            runs.push(c.run(s, second_x, st.loc_base, st.num_size, w));
        }
    };
    let title_run = |title: &str| {
        let t = truncate(reg, title, st.title_size, c.text_w_pt);
        c.run(t, c.text_x, st.title_base, st.title_size, reg)
    };
    match item {
        LabelItem::Book {
            progressive,
            title,
            location,
        } => {
            let num = n_text(lang, *progressive);
            match location {
                Some(loc) => {
                    let lt = location_text(loc);
                    match st.num_base {
                        Some(base) => {
                            first_line(lt, None, &mut runs);
                            runs.push(c.run(num, c.text_x, base, st.num_size, semi));
                        }
                        None => first_line(lt, Some((num, semi)), &mut runs),
                    }
                }
                None => first_line(num, None, &mut runs),
            }
            runs.push(title_run(title));
            (book_code(*progressive), runs)
        }
        LabelItem::Row {
            label_code,
            row,
            shelf_name,
        } => {
            let lt = location_text(&Location {
                label_code: *label_code,
                row: *row,
            });
            match st.num_base {
                Some(base) => {
                    first_line(lt, None, &mut runs);
                    let name = truncate(semi, shelf_name, st.num_size, c.text_w_pt);
                    runs.push(c.run(name, c.text_x, base, st.num_size, semi));
                    let sh = truncate(reg, &shelf_text(lang, *row), st.title_size, c.text_w_pt);
                    runs.push(c.run(sh, c.text_x, st.title_base, st.title_size, reg));
                }
                None => {
                    let both = format!("{shelf_name} \u{b7} {}", shelf_text(lang, *row));
                    first_line(lt, Some((both, semi)), &mut runs);
                }
            }
            (row_code(*label_code, *row), runs)
        }
        LabelItem::Shelf {
            label_code,
            shelf_name,
            room_name,
        } => {
            let num = label_code.to_string();
            match st.num_base {
                Some(base) => {
                    first_line(num, None, &mut runs);
                    let name = truncate(semi, shelf_name, st.num_size, c.text_w_pt);
                    runs.push(c.run(name, c.text_x, base, st.num_size, semi));
                    if let Some(room) = room_name {
                        let room = truncate(reg, room, st.title_size, c.text_w_pt);
                        runs.push(c.run(room, c.text_x, st.title_base, st.title_size, reg));
                    }
                }
                None => {
                    let both = match room_name {
                        Some(room) => format!("{shelf_name} \u{b7} {room}"),
                        None => shelf_name.clone(),
                    };
                    first_line(num, Some((both, semi)), &mut runs);
                }
            }
            (shelf_code(*label_code), runs)
        }
    }
}

/// (page, cell) of the i-th label.
fn slot(i: u32, first_cell: u32, cells: u32) -> (u32, u32) {
    let first_page = cells - first_cell + 1;
    if i < first_page {
        (0, first_cell + i)
    } else {
        let j = i - first_page;
        (1 + j / cells, 1 + j % cells)
    }
}

/// Top-left corner (mm) of cell `cell` (from 1), offset included.
pub fn cell_origin(f: &SheetFormat, cell: u32, offset_mm: (f32, f32)) -> (f32, f32) {
    let k = cell - 1;
    let (col, row) = (k % f.cols, k / f.cols);
    (
        f.margin_left_mm + col as f32 * f.pitch_x_mm + offset_mm.0,
        f.margin_top_mm + row as f32 * f.pitch_y_mm + offset_mm.1,
    )
}

pub(crate) fn check_options(o: &SheetOptions) -> Result<&'static SheetFormat, LabelError> {
    let f = sheet_format(o.format);
    if o.first_cell < 1 || o.first_cell > f.cells() {
        return Err(LabelError(format!(
            "first cell {} out of range",
            o.first_cell
        )));
    }
    for v in [o.offset_mm.0, o.offset_mm.1] {
        if !(-OFFSET_LIMIT_MM..=OFFSET_LIMIT_MM).contains(&v) {
            return Err(LabelError(format!("offset {v} out of range")));
        }
    }
    Ok(f)
}

/// Places every item on its cell and fits its text.
pub fn layout_sheet(
    items: &[LabelItem],
    options: &SheetOptions,
) -> Result<Vec<PlacedLabel>, LabelError> {
    let f = check_options(options)?;
    let st = style(options.format);
    let mut out = Vec::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        let (page, cell) = slot(i as u32, options.first_cell, f.cells());
        let (x, y) = cell_origin(f, cell, options.offset_mm);
        let text_x = x + st.pad + st.code + st.gap;
        let text_w = f.label_w_mm - st.pad * 2.0 - st.code - st.gap;
        let ctx = Ctx {
            st: &st,
            y,
            text_x,
            text_w_pt: pt(text_w),
        };
        let (code, runs) = item_code_and_runs(item, options.lang, &ctx);
        out.push(PlacedLabel {
            page,
            cell,
            x_mm: x,
            y_mm: y,
            code,
            runs,
        });
    }
    Ok(out)
}

/// The Data Matrix of `code` as (row-major modules, side). `true` = dark. No margin.
pub fn datamatrix_bitmap(code: &str) -> Result<(Vec<bool>, usize), LabelError> {
    let dm = DataMatrix::encode(code.as_bytes(), SymbolList::default().enforce_square())
        .map_err(|e| LabelError(format!("{e:?}")))?;
    let bm = dm.bitmap();
    Ok((bm.bits().to_vec(), bm.width()))
}

/// A label for the old `/labels/pdf` address.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub progressive: i64,
    pub title: String,
    pub authors: String,
    pub shelf_name: Option<String>,
    pub shelf_code: i64,
    /// Shelf row, counted from 1; 0 = not placed.
    pub row: i64,
    /// Slot in the row, counted from 1; 0 = not placed.
    pub slot: i64,
}

/// Renders the labels with `grande` from cell 1, in Italian. An empty slice gives one blank page.
pub fn render_pdf(labels: &[Label]) -> Result<Vec<u8>, LabelError> {
    let items: Vec<LabelItem> = labels
        .iter()
        .map(|l| LabelItem::Book {
            progressive: l.progressive,
            title: l.title.clone(),
            location: (l.shelf_name.is_some() && l.row > 0 && l.slot > 0 && l.shelf_code > 0)
                .then_some(Location {
                    label_code: l.shelf_code,
                    row: l.row,
                }),
        })
        .collect();
    render_sheet(
        &items,
        &SheetOptions {
            format: FormatId::Grande,
            first_cell: 1,
            offset_mm: (0.0, 0.0),
            outlines: false,
            lang: Lang::It,
        },
    )
}
