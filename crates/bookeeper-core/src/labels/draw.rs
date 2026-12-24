//! Drawing with krilla: what `layout_sheet` computed, nothing more.
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect};
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke, StrokeDash};
use krilla::surface::Surface;
use krilla::text::TextDirection;
use krilla::Document;

use super::text::loaded;
use super::{
    cell_origin, check_options, code_box, datamatrix_bitmap, layout_sheet, sheet_format, FormatId,
    LabelError, LabelItem, Lang, PlacedLabel, SheetOptions, MM, PAGE_H_MM, PAGE_W_MM,
};
use super::{text, Weight};

fn err<E: std::fmt::Debug>(e: E) -> LabelError {
    LabelError(format!("{e:?}"))
}

fn black() -> Fill {
    Fill {
        paint: rgb::Color::new(0, 0, 0).into(),
        ..Default::default()
    }
}

fn rect(x_mm: f32, y_mm: f32, w_mm: f32, h_mm: f32) -> Result<Rect, LabelError> {
    Rect::from_xywh(x_mm * MM, y_mm * MM, w_mm * MM, h_mm * MM)
        .ok_or_else(|| LabelError("empty rectangle".into()))
}

fn draw_code(s: &mut Surface, l: &PlacedLabel, format: FormatId) -> Result<(), LabelError> {
    let f = sheet_format(format);
    let (pad, st_code) = code_box(format);
    let (bits, side) = datamatrix_bitmap(&l.code)?;
    let module = st_code / (side + 2) as f32; // one module of margin inside the box
    let x0 = l.x_mm + pad + module;
    let y0 = l.y_mm + (f.label_h_mm - st_code) / 2.0 + module;
    let mut pb = PathBuilder::new();
    for r in 0..side {
        let mut c = 0;
        while c < side {
            if !bits[r * side + c] {
                c += 1;
                continue;
            }
            let start = c;
            while c < side && bits[r * side + c] {
                c += 1;
            }
            pb.push_rect(rect(
                x0 + start as f32 * module,
                y0 + r as f32 * module,
                (c - start) as f32 * module,
                module,
            )?);
        }
    }
    let path = pb.finish().ok_or_else(|| LabelError("empty code".into()))?;
    s.set_fill(Some(black()));
    s.set_stroke(None);
    s.draw_path(&path);
    Ok(())
}

fn draw_run(s: &mut Surface, r: &super::TextRun) {
    s.set_fill(Some(black()));
    s.set_stroke(None);
    s.draw_text(
        Point::from_xy(r.x_mm * MM, r.baseline_mm * MM),
        loaded(r.weight).font.clone(),
        r.size_pt,
        &r.text,
        false,
        TextDirection::Auto,
    );
}

fn grey(width_pt: f32, dash: bool) -> Stroke {
    Stroke {
        paint: rgb::Color::new(0x9a, 0x9a, 0x9a).into(),
        width: width_pt,
        dash: dash.then(|| StrokeDash {
            array: vec![2.0, 2.0],
            offset: 0.0,
        }),
        ..Default::default()
    }
}

fn stroke_rect(s: &mut Surface, r: Rect, stroke: Stroke) {
    let mut pb = PathBuilder::new();
    pb.push_rect(r);
    if let Some(p) = pb.finish() {
        s.set_fill(None);
        s.set_stroke(Some(stroke));
        s.draw_path(&p);
    }
}

fn page_settings() -> Result<PageSettings, LabelError> {
    PageSettings::from_wh(PAGE_W_MM * MM, PAGE_H_MM * MM)
        .ok_or_else(|| LabelError("bad page size".into()))
}

pub fn render_sheet(items: &[LabelItem], options: &SheetOptions) -> Result<Vec<u8>, LabelError> {
    let f = check_options(options)?;
    let placed = layout_sheet(items, options)?;
    let pages = placed.iter().map(|l| l.page + 1).max().unwrap_or(1);
    let mut doc = Document::new();
    for p in 0..pages {
        let mut page = doc.start_page_with(page_settings()?);
        let mut s = page.surface();
        for l in placed.iter().filter(|l| l.page == p) {
            draw_code(&mut s, l, options.format)?;
            for r in &l.runs {
                draw_run(&mut s, r);
            }
            if options.outlines {
                stroke_rect(
                    &mut s,
                    rect(l.x_mm, l.y_mm, f.label_w_mm, f.label_h_mm)?,
                    grey(0.25, true),
                );
            }
        }
        s.finish();
        page.finish();
    }
    doc.finish().map_err(err)
}

fn num(v: f32, lang: Lang) -> String {
    let s = format!("{v}");
    match lang {
        Lang::It => s.replace('.', ","),
        Lang::En => s,
    }
}

fn format_name(id: FormatId) -> &'static str {
    match id {
        FormatId::Dorso => "dorso",
        FormatId::Striscia => "striscia",
        FormatId::Grande => "grande",
    }
}

pub fn render_test_page(
    format: FormatId,
    offset_mm: (f32, f32),
    lang: Lang,
) -> Result<Vec<u8>, LabelError> {
    let opts = SheetOptions {
        format,
        first_cell: 1,
        offset_mm,
        outlines: false,
        lang,
    };
    let f = check_options(&opts)?;
    let (x, y) = (num(offset_mm.0, lang), num(offset_mm.1, lang));
    let title = match lang {
        Lang::It => format!(
            "Pagina di prova \u{b7} {} \u{b7} spostamento {x} / {y} mm \u{b7} stampa al 100%",
            format_name(format)
        ),
        Lang::En => format!(
            "Test page \u{b7} {} \u{b7} offset {x} / {y} mm \u{b7} print at 100%",
            format_name(format)
        ),
    };
    let mut doc = Document::new();
    let mut page = doc.start_page_with(page_settings()?);
    let mut s = page.surface();
    let w = text::width_pt(Weight::Regular, &title, 8.0);
    draw_run(
        &mut s,
        &super::TextRun {
            text: title,
            x_mm: PAGE_W_MM / 2.0 + offset_mm.0 - w / MM / 2.0,
            baseline_mm: f.margin_top_mm / 2.0 + offset_mm.1,
            size_pt: 8.0,
            weight: Weight::Regular,
        },
    );
    for cell in 1..=f.cells() {
        let (cx, cy) = cell_origin(f, cell, offset_mm);
        stroke_rect(
            &mut s,
            rect(cx, cy, f.label_w_mm, f.label_h_mm)?,
            grey(0.25, false),
        );
        let (mx, my) = (cx + f.label_w_mm / 2.0, cy + f.label_h_mm / 2.0);
        let mut pb = PathBuilder::new();
        pb.move_to((mx - 1.5) * MM, my * MM);
        pb.line_to((mx + 1.5) * MM, my * MM);
        pb.move_to(mx * MM, (my - 1.5) * MM);
        pb.line_to(mx * MM, (my + 1.5) * MM);
        if let Some(p) = pb.finish() {
            s.set_fill(None);
            s.set_stroke(Some(grey(0.25, false)));
            s.draw_path(&p);
        }
    }
    draw_scale(&mut s, lang)?;
    s.finish();
    page.finish();
    doc.finish().map_err(err)
}

/// Length of the rulers on the test page.
pub const SCALE_MM: f32 = 50.0;
const SCALE_PT: f32 = 6.0;
const TICK_W_MM: f32 = 0.1;

fn white() -> Fill {
    Fill {
        paint: rgb::Color::new(255, 255, 255).into(),
        ..Default::default()
    }
}

fn fill_rect(s: &mut Surface, r: Rect, fill: Fill) {
    let mut pb = PathBuilder::new();
    pb.push_rect(r);
    if let Some(p) = pb.finish() {
        s.set_fill(Some(fill));
        s.set_stroke(None);
        s.draw_path(&p);
    }
}

fn scale_caption(lang: Lang) -> &'static str {
    match lang {
        Lang::It => "50 mm: se misura meno, la stampa non \u{e8} al 100%",
        Lang::En => "50 mm: if it measures less, the print is not at 100%",
    }
}

/// Two 50 mm rulers crossing at the page centre, on a white ground: a tick every
/// millimetre (longer every 5 and 10), the numbers 0..50 and, beside the horizontal one,
/// what to do if it measures less. The ticks are filled bars, so the length is exact.
fn draw_scale(s: &mut Surface, lang: Lang) -> Result<(), LabelError> {
    let (cx, cy) = (PAGE_W_MM / 2.0, PAGE_H_MM / 2.0);
    let (x0, y0) = (cx - SCALE_MM / 2.0, cy - SCALE_MM / 2.0);
    let caption = scale_caption(lang);
    let caption_w = text::width_pt(Weight::Regular, caption, SCALE_PT) / MM;
    let cap_x = x0 + SCALE_MM + 3.0;
    // White grounds, so the numbers and the lines read over the cell borders.
    fill_rect(s, rect(x0 - 1.0, cy - 3.6, SCALE_MM + 2.0, 8.4)?, white());
    fill_rect(s, rect(cx - 3.6, y0 - 1.0, 9.6, SCALE_MM + 2.0)?, white());
    fill_rect(
        s,
        rect(cap_x - 1.0, cy - 1.8, caption_w + 2.0, 3.6)?,
        white(),
    );
    let tick_len = |i: u32| {
        if i.is_multiple_of(10) {
            3.0
        } else if i.is_multiple_of(5) {
            2.0
        } else {
            1.0
        }
    };
    let (mut h, mut v) = (PathBuilder::new(), PathBuilder::new());
    // The axes, then one bar per millimetre: up from the horizontal one, left of the vertical one.
    h.push_rect(rect(x0, cy - TICK_W_MM / 2.0, SCALE_MM, TICK_W_MM)?);
    v.push_rect(rect(cx - TICK_W_MM / 2.0, y0, TICK_W_MM, SCALE_MM)?);
    for i in 0..=SCALE_MM as u32 {
        let (len, at) = (tick_len(i), i as f32);
        h.push_rect(rect(x0 + at - TICK_W_MM / 2.0, cy - len, TICK_W_MM, len)?);
        v.push_rect(rect(cx - len, y0 + at - TICK_W_MM / 2.0, len, TICK_W_MM)?);
    }
    s.set_fill(Some(black()));
    s.set_stroke(None);
    for pb in [h, v] {
        if let Some(p) = pb.finish() {
            s.draw_path(&p);
        }
    }
    for k in 0..=5u32 {
        let label = (k * 10).to_string();
        let w = text::width_pt(Weight::Regular, &label, SCALE_PT) / MM;
        let at = k as f32 * 10.0;
        let run = |x_mm: f32, baseline_mm: f32| super::TextRun {
            text: label.clone(),
            x_mm,
            baseline_mm,
            size_pt: SCALE_PT,
            weight: Weight::Regular,
        };
        draw_run(s, &run(x0 + at - w / 2.0, cy + 3.6));
        draw_run(s, &run(cx + 1.5, y0 + at + 0.8));
    }
    draw_run(
        s,
        &super::TextRun {
            text: caption.to_string(),
            x_mm: cap_x,
            baseline_mm: cy + 0.8,
            size_pt: SCALE_PT,
            weight: Weight::Regular,
        },
    );
    Ok(())
}
