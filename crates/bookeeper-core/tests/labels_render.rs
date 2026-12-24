use bookeeper_core::labels::*;
use sha2::{Digest, Sha256};

fn opts(format: FormatId) -> SheetOptions {
    SheetOptions {
        format,
        first_cell: 1,
        offset_mm: (0.0, 0.0),
        outlines: false,
        lang: Lang::It,
    }
}

fn book(n: i64, title: &str, loc: Option<(i64, i64)>) -> LabelItem {
    LabelItem::Book {
        progressive: n,
        title: title.into(),
        location: loc.map(|(label_code, row)| Location { label_code, row }),
    }
}

fn text_width_mm(id: FormatId) -> f32 {
    let f = sheet_format(id);
    let (pad, code) = code_box(id);
    let gap = match id {
        FormatId::Dorso => 2.0,
        FormatId::Striscia => 1.8,
        FormatId::Grande => 2.5,
    };
    f.label_w_mm - 2.0 * pad - code - gap
}

fn run(l: &PlacedLabel, w: Weight) -> &TextRun {
    l.runs.iter().find(|r| r.weight == w).unwrap()
}

fn count(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

fn pages(pdf: &[u8]) -> usize {
    lopdf::Document::load_mem(pdf).unwrap().get_pages().len()
}

#[test]
fn formats_match_the_contract() {
    let d = sheet_format(FormatId::Dorso);
    assert_eq!(
        (
            d.cols,
            d.rows,
            d.label_w_mm,
            d.label_h_mm,
            d.margin_left_mm,
            d.margin_top_mm
        ),
        (5, 13, 38.1, 21.2, 4.75, 10.7)
    );
    assert_eq!((d.pitch_x_mm, d.pitch_y_mm), (40.6, 21.2));
    let s = sheet_format(FormatId::Striscia);
    assert_eq!(
        (
            s.cols,
            s.rows,
            s.label_w_mm,
            s.label_h_mm,
            s.margin_left_mm,
            s.margin_top_mm
        ),
        (4, 21, 46.0, 11.1, 5.95, 15.95)
    );
    assert_eq!((s.pitch_x_mm, s.pitch_y_mm), (50.7, 12.7));
    let g = sheet_format(FormatId::Grande);
    assert_eq!(
        (
            g.cols,
            g.rows,
            g.label_w_mm,
            g.label_h_mm,
            g.margin_left_mm,
            g.margin_top_mm
        ),
        (4, 11, 48.0, 25.0, 9.0, 11.0)
    );
    assert_eq!((g.pitch_x_mm, g.pitch_y_mm), (48.0, 25.0));
    assert_eq!((d.cells(), s.cells(), g.cells()), (65, 84, 44));
    assert_eq!(
        serde_json::to_string(&FormatId::Striscia).unwrap(),
        "\"striscia\""
    );
}

#[test]
fn codes_round_trip() {
    assert_eq!(book_code(412), "BK:412");
    assert_eq!(row_code(12, 3), "SH:12.3");
    assert_eq!(
        parse_code("BK:412"),
        Some(ParsedCode::Book { progressive: 412 })
    );
    assert_eq!(
        parse_code(" SH:12.3 "),
        Some(ParsedCode::Row {
            label_code: 12,
            row: 3
        })
    );
    assert_eq!(
        parse_code("SH:12.12"),
        Some(ParsedCode::Row {
            label_code: 12,
            row: 12
        })
    );
}

#[test]
fn parse_rejects_other_texts() {
    for t in [
        "BK:0",
        "BK:012",
        "SH:12.13",
        "bk:1",
        "9788804739494",
        "",
        "SH:12.0",
        "SH:12.03",
        "BK:12345678901",
        "BK:1 2",
    ] {
        assert_eq!(parse_code(t), None, "{t:?}");
    }
}

#[test]
fn location_text_uses_a_middle_dot() {
    let t = location_text(&Location {
        label_code: 12,
        row: 3,
    });
    assert_eq!(t, "12 \u{b7} 3");
    assert!(t.contains(" \u{b7} "));
}

#[test]
fn first_cell_skips_the_used_cells() {
    let mut o = opts(FormatId::Dorso);
    o.first_cell = 25;
    let l = layout_sheet(&[book(1, "A", None)], &o).unwrap();
    assert_eq!((l[0].page, l[0].cell), (0, 25));
    let f = sheet_format(FormatId::Dorso);
    // Cell 25: row 5, column 5 (counting from 1).
    assert!((l[0].x_mm - (f.margin_left_mm + 4.0 * f.pitch_x_mm)).abs() < 1e-3);
    assert!((l[0].y_mm - (f.margin_top_mm + 4.0 * f.pitch_y_mm)).abs() < 1e-3);
    assert!(layout_sheet(
        &[],
        &SheetOptions {
            first_cell: 66,
            ..o
        }
    )
    .is_err());
    assert!(layout_sheet(&[], &SheetOptions { first_cell: 0, ..o }).is_err());
}

#[test]
fn labels_flow_onto_a_second_page() {
    let mut o = opts(FormatId::Grande);
    o.first_cell = 43;
    let items: Vec<_> = (1..=4).map(|i| book(i, "T", None)).collect();
    let l = layout_sheet(&items, &o).unwrap();
    let at: Vec<_> = l.iter().map(|p| (p.page, p.cell)).collect();
    assert_eq!(at, vec![(0, 43), (0, 44), (1, 1), (1, 2)]);
    let pdf = render_sheet(&items, &o).unwrap();
    assert_eq!(pages(&pdf), 2);
}

#[test]
fn location_shrinks_to_fit() {
    let l = layout_sheet(&[book(1, "T", Some((1234, 12)))], &opts(FormatId::Dorso)).unwrap();
    let r = run(&l[0], Weight::Bold);
    assert_eq!(r.text, "1234 \u{b7} 12");
    assert!(r.size_pt >= 12.0 && r.size_pt < 25.0, "{}", r.size_pt);
    let short = layout_sheet(&[book(1, "T", Some((1, 1)))], &opts(FormatId::Dorso)).unwrap();
    assert_eq!(run(&short[0], Weight::Bold).size_pt, 25.0);
    // Measured with the Inter metrics: fits the text width.
    let avail = text_width_mm(FormatId::Dorso);
    let w = bold_width_mm(&r.text, r.size_pt);
    assert!(w <= avail + 0.01, "{w} > {avail}");
    assert!((r.baseline_mm - l[0].y_mm - 9.3).abs() < 1e-3);
}

fn bold_width_mm(text: &str, size: f32) -> f32 {
    let face =
        ttf_parser::Face::parse(include_bytes!("../assets/fonts/Inter-Bold.ttf"), 0).unwrap();
    let units: f32 = text
        .chars()
        .map(|c| {
            f32::from(
                face.glyph_hor_advance(face.glyph_index(c).unwrap())
                    .unwrap(),
            )
        })
        .sum();
    units / f32::from(face.units_per_em()) * size / (72.0 / 25.4)
}

#[test]
fn long_titles_end_with_an_ellipsis() {
    for id in [FormatId::Dorso, FormatId::Striscia, FormatId::Grande] {
        let t = "Una storia lunghissima che non entra ".repeat(5);
        let l = layout_sheet(&[book(1, &t, Some((3, 2)))], &opts(id)).unwrap();
        let r = run(&l[0], Weight::Regular);
        assert!(r.text.ends_with('\u{2026}'), "{id:?}: {}", r.text);
        assert!(r.text.len() < t.len());
        let short = layout_sheet(&[book(1, "Dune", Some((3, 2)))], &opts(id)).unwrap();
        assert_eq!(run(&short[0], Weight::Regular).text, "Dune");
    }
}

#[test]
fn unplaced_books_show_the_number_large() {
    let l = layout_sheet(&[book(412, "Dune", None)], &opts(FormatId::Grande)).unwrap();
    assert_eq!(l[0].runs.len(), 2);
    assert_eq!(l[0].runs[0].text, "N. 412");
    assert_eq!(l[0].runs[0].weight, Weight::Bold);
    assert!(l[0].runs[0].size_pt >= 12.0);
    assert_eq!(l[0].runs[1].text, "Dune");
    assert!((l[0].runs[1].baseline_mm - l[0].y_mm - 19.4).abs() < 1e-3);
    assert_eq!(l[0].code, "BK:412");
}

#[test]
fn row_labels_name_the_shelf() {
    let item = LabelItem::Row {
        label_code: 12,
        row: 3,
        shelf_name: "Soggiorno".into(),
    };
    let it = layout_sheet(std::slice::from_ref(&item), &opts(FormatId::Grande)).unwrap();
    let texts: Vec<_> = it[0].runs.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(texts, ["12 \u{b7} 3", "Soggiorno", "ripiano 3"]);
    assert_eq!(it[0].code, "SH:12.3");
    let mut o = opts(FormatId::Grande);
    o.lang = Lang::En;
    let en = layout_sheet(std::slice::from_ref(&item), &o).unwrap();
    assert_eq!(en[0].runs[2].text, "shelf 3");
    let short = LabelItem::Row {
        label_code: 2,
        row: 3,
        shelf_name: "Sala".into(),
    };
    let st = layout_sheet(&[short], &opts(FormatId::Striscia)).unwrap();
    assert_eq!(st[0].runs.len(), 2);
    assert_eq!(st[0].runs[1].text, "Sala \u{b7} ripiano 3");
    assert_eq!(st[0].runs[1].weight, Weight::SemiBold);
    assert_eq!(st[0].runs[1].baseline_mm, st[0].runs[0].baseline_mm);
}

#[test]
fn strip_keeps_the_number_on_the_first_line() {
    let l = layout_sheet(
        &[book(412, "Dune", Some((1234, 12)))],
        &opts(FormatId::Striscia),
    )
    .unwrap();
    let loc = run(&l[0], Weight::Bold);
    let num = run(&l[0], Weight::SemiBold);
    assert_eq!(num.text, "N. 412");
    assert_eq!(num.size_pt, 7.5);
    assert_eq!(num.baseline_mm, loc.baseline_mm);
    assert!(loc.size_pt >= 9.0);
    let loc_w = bold_width_mm(&loc.text, loc.size_pt);
    assert!(num.x_mm >= loc.x_mm + loc_w + 1.6 - 0.01);
    assert!(num.x_mm - loc.x_mm + 6.0 < text_width_mm(FormatId::Striscia) + 1.0);
    assert!((run(&l[0], Weight::Regular).baseline_mm - l[0].y_mm - 9.4).abs() < 1e-3);
}

#[test]
fn offset_moves_every_label() {
    let items = vec![book(1, "A", Some((1, 1))), book(2, "B", None)];
    let a = layout_sheet(&items, &opts(FormatId::Dorso)).unwrap();
    let mut o = opts(FormatId::Dorso);
    o.offset_mm = (1.5, -2.0);
    let b = layout_sheet(&items, &o).unwrap();
    for (p, q) in a.iter().zip(&b) {
        assert!((q.x_mm - p.x_mm - 1.5).abs() < 1e-4 && (q.y_mm - p.y_mm + 2.0).abs() < 1e-4);
        for (r, s) in p.runs.iter().zip(&q.runs) {
            assert!((s.x_mm - r.x_mm - 1.5).abs() < 1e-4);
            assert!((s.baseline_mm - r.baseline_mm + 2.0).abs() < 1e-4);
            assert_eq!(s.text, r.text);
        }
    }
    o.offset_mm = (5.1, 0.0);
    assert!(layout_sheet(&items, &o).is_err());
}

fn full_sheet(id: FormatId) -> Vec<LabelItem> {
    let n = sheet_format(id).cells() as i64;
    (1..=n)
        .map(|i| book(1000 + i, "Il nome della rosa", Some((12, 1 + i % 5))))
        .collect()
}

#[test]
fn pdf_is_deterministic_and_embeds_inter() {
    let items = full_sheet(FormatId::Dorso);
    let mut o = opts(FormatId::Dorso);
    o.outlines = true;
    let a = render_sheet(&items, &o).unwrap();
    let b = render_sheet(&items, &o).unwrap();
    assert!(a.starts_with(b"%PDF-"));
    assert_eq!(a, b);
    for name in ["Inter-Bold", "Inter-SemiBold", "Inter-Regular"] {
        assert!(count(&a, name.as_bytes()) >= 1, "{name}");
    }
    assert!(a.len() < 300 * 1024, "{} bytes", a.len());
    assert_eq!(pages(&a), 1);
}

#[test]
fn greek_and_cyrillic_titles_render() {
    let items = [
        book(1, "Ὀδύσσεια · Ιλιάδα", Some((1, 1))),
        book(2, "Война и мир", None),
    ];
    let l = layout_sheet(&items, &opts(FormatId::Grande)).unwrap();
    assert_eq!(run(&l[0], Weight::Regular).text, "Ὀδύσσεια · Ιλιάδα");
    assert_eq!(l[1].runs[1].text, "Война и мир");
    let pdf = render_sheet(&items, &opts(FormatId::Grande)).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
}

#[test]
fn test_page_outlines_every_cell() {
    for id in [FormatId::Dorso, FormatId::Striscia, FormatId::Grande] {
        let pdf = render_test_page(id, (0.5, -1.0), Lang::It).unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        assert_eq!(pages(&pdf), 1);
        let again = render_test_page(id, (0.5, -1.0), Lang::It).unwrap();
        assert_eq!(pdf, again);
        // One border and two cross strokes per cell: the content grows with the cells.
        let doc = lopdf::Document::load_mem(&pdf).unwrap();
        let page = *doc.get_pages().values().next().unwrap();
        let content = doc.get_page_content(page);
        let ops = lopdf::content::Content::decode(&content)
            .unwrap()
            .operations;
        let strokes = ops.iter().filter(|o| o.operator == "S").count();
        assert_eq!(strokes as u32, 2 * sheet_format(id).cells(), "{id:?}");
    }
    assert!(render_test_page(FormatId::Dorso, (6.0, 0.0), Lang::En).is_err());
    assert!(render_test_page(FormatId::Dorso, (0.0, 0.0), Lang::En).is_ok());
}

#[test]
fn datamatrix_round_trips() {
    let l = layout_sheet(&[book(412, "T", None)], &opts(FormatId::Dorso)).unwrap();
    let (bits, side) = datamatrix_bitmap(&l[0].code).unwrap();
    assert_eq!(side * side, bits.len());
    let decoded = datamatrix::DataMatrix::decode(&bits, side).unwrap();
    assert_eq!(decoded, b"BK:412");
    let (_, row_side) = datamatrix_bitmap("SH:12.3").unwrap();
    assert!(row_side > 0);
}

#[test]
fn fonts_match_vendor_sha() {
    let vendor = include_str!("../assets/fonts/VENDOR.md");
    for file in [
        "Inter-Regular.ttf",
        "Inter-SemiBold.ttf",
        "Inter-Bold.ttf",
        "OFL.txt",
    ] {
        let bytes = std::fs::read(format!(
            "{}/assets/fonts/{file}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let sha = hex::encode(Sha256::digest(&bytes));
        let line = vendor
            .lines()
            .find(|l| l.starts_with(&format!("| `{file}`")))
            .unwrap();
        assert!(line.contains(&sha), "{file}: {sha}");
    }
}

#[test]
fn parse_code_reads_a_cabinet_label() {
    assert_eq!(
        parse_code("SH:12"),
        Some(ParsedCode::Shelf { label_code: 12 })
    );
    assert_eq!(shelf_code(12), "SH:12");
    for t in ["SH:0", "SH:012", "SH:12.", "SH:"] {
        assert_eq!(parse_code(t), None, "{t:?}");
    }
    assert_eq!(
        parse_code("SH:12.3"),
        Some(ParsedCode::Row {
            label_code: 12,
            row: 3
        })
    );
}

fn cabinet(name: &str, room: Option<&str>) -> LabelItem {
    LabelItem::Shelf {
        label_code: 12,
        shelf_name: name.into(),
        room_name: room.map(Into::into),
    }
}

fn weight_file(w: Weight) -> &'static [u8] {
    match w {
        Weight::Bold => include_bytes!("../assets/fonts/Inter-Bold.ttf"),
        Weight::SemiBold => include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
        Weight::Regular => include_bytes!("../assets/fonts/Inter-Regular.ttf"),
    }
}

fn width_mm(w: Weight, text: &str, size: f32) -> f32 {
    let face = ttf_parser::Face::parse(weight_file(w), 0).unwrap();
    let units: f32 = text
        .chars()
        .map(|c| {
            f32::from(
                face.glyph_hor_advance(face.glyph_index(c).unwrap())
                    .unwrap(),
            )
        })
        .sum();
    units / f32::from(face.units_per_em()) * size / (72.0 / 25.4)
}

#[test]
fn a_cabinet_label_shows_number_name_and_room() {
    for id in [FormatId::Dorso, FormatId::Grande] {
        let l = layout_sheet(&[cabinet("Soggiorno", Some("Salotto"))], &opts(id)).unwrap();
        let texts: Vec<_> = l[0].runs.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(texts, ["12", "Soggiorno", "Salotto"], "{id:?}");
        let w: Vec<_> = l[0].runs.iter().map(|r| r.weight).collect();
        assert_eq!(w, [Weight::Bold, Weight::SemiBold, Weight::Regular]);
        assert_eq!(l[0].code, "SH:12");
        let none = layout_sheet(&[cabinet("Soggiorno", None)], &opts(id)).unwrap();
        let texts: Vec<_> = none[0].runs.iter().map(|r| r.text.as_str()).collect();
        assert_eq!(texts, ["12", "Soggiorno"], "{id:?}");
    }
    let st = layout_sheet(
        &[cabinet("Soggiorno", Some("Salotto"))],
        &opts(FormatId::Striscia),
    )
    .unwrap();
    assert_eq!(st[0].runs.len(), 2);
    assert_eq!(st[0].runs[0].text, "12");
    assert_eq!(st[0].runs[0].weight, Weight::Bold);
    assert_eq!(st[0].runs[1].text, "Soggiorno \u{b7} Salotto");
    assert_eq!(st[0].runs[1].weight, Weight::SemiBold);
    assert_eq!(st[0].runs[1].baseline_mm, st[0].runs[0].baseline_mm);
    let none = layout_sheet(&[cabinet("Soggiorno", None)], &opts(FormatId::Striscia)).unwrap();
    assert_eq!(none[0].runs[1].text, "Soggiorno");
}

#[test]
fn a_long_cabinet_name_is_cut() {
    for id in [FormatId::Dorso, FormatId::Striscia, FormatId::Grande] {
        let long = "Libreria lunghissima del corridoio ".repeat(4);
        let l = layout_sheet(&[cabinet(&long, Some(&long))], &opts(id)).unwrap();
        let f = sheet_format(id);
        let (pad, _) = code_box(id);
        for r in &l[0].runs {
            let right = r.x_mm + width_mm(r.weight, &r.text, r.size_pt);
            assert!(
                right <= l[0].x_mm + f.label_w_mm - pad + 0.01,
                "{id:?}: {:?} ends at {right}",
                r.text
            );
        }
        assert!(l[0]
            .runs
            .iter()
            .skip(1)
            .any(|r| r.text.ends_with('\u{2026}')));
    }
}

/// Bounding boxes (w, h in points) of the filled sub-paths of the first page.
fn filled_boxes(pdf: &[u8]) -> Vec<(f32, f32, f32, f32)> {
    let doc = lopdf::Document::load_mem(pdf).unwrap();
    let page = *doc.get_pages().values().next().unwrap();
    let ops = lopdf::content::Content::decode(&doc.get_page_content(page))
        .unwrap()
        .operations;
    let num = |o: &lopdf::Object| match o {
        lopdf::Object::Real(v) => *v,
        lopdf::Object::Integer(v) => *v as f32,
        _ => panic!("not a number"),
    };
    let mut cur: Vec<(f32, f32)> = vec![];
    let mut sub: Vec<Vec<(f32, f32)>> = vec![];
    let mut out = vec![];
    for op in &ops {
        match op.operator.as_str() {
            "m" => {
                if !cur.is_empty() {
                    sub.push(std::mem::take(&mut cur));
                }
                cur.push((num(&op.operands[0]), num(&op.operands[1])));
            }
            "l" => cur.push((num(&op.operands[0]), num(&op.operands[1]))),
            "f" | "f*" => {
                if !cur.is_empty() {
                    sub.push(std::mem::take(&mut cur));
                }
                for p in sub.drain(..) {
                    let xs = p.iter().map(|q| q.0);
                    let ys = p.iter().map(|q| q.1);
                    let (x0, x1) = (
                        xs.clone().fold(f32::MAX, f32::min),
                        xs.fold(f32::MIN, f32::max),
                    );
                    let (y0, y1) = (
                        ys.clone().fold(f32::MAX, f32::min),
                        ys.fold(f32::MIN, f32::max),
                    );
                    out.push((x0, y0, x1 - x0, y1 - y0));
                }
            }
            "S" | "s" | "n" => {
                cur.clear();
                sub.clear();
            }
            _ => {}
        }
    }
    out
}

#[test]
fn the_test_page_has_a_fifty_millimetre_scale() {
    let mm = 72.0 / 25.4;
    for lang in [Lang::It, Lang::En] {
        let pdf = render_test_page(FormatId::Grande, (0.0, 0.0), lang).unwrap();
        let boxes = filled_boxes(&pdf);
        let long = 50.0 * mm;
        let horizontal: Vec<_> = boxes
            .iter()
            .filter(|b| (b.2 - long).abs() < 0.05 && b.3 < 1.0)
            .collect();
        let vertical: Vec<_> = boxes
            .iter()
            .filter(|b| (b.3 - long).abs() < 0.05 && b.2 < 1.0)
            .collect();
        assert_eq!(horizontal.len(), 1, "{lang:?}");
        assert_eq!(vertical.len(), 1, "{lang:?}");
        // They cross at the centre of the page.
        let (h, v) = (horizontal[0], vertical[0]);
        assert!((h.0 + h.2 / 2.0 - 105.0 * mm).abs() < 0.05);
        assert!((v.0 + v.2 / 2.0 - 105.0 * mm).abs() < 0.05);
        // 51 millimetre bars on each: spaced by exactly 1 mm, 3 lengths.
        let mut xs: Vec<f32> = boxes
            .iter()
            .filter(|b| b.2 < 0.5 && b.3 > 0.5 && b.3 < 12.0 && (b.1 - h.1).abs() < 12.0)
            .map(|b| b.0 + b.2 / 2.0)
            .collect();
        xs.sort_by(f32::total_cmp);
        assert_eq!(xs.len(), 51, "{lang:?}");
        assert!((xs[50] - xs[0] - long).abs() < 0.05);
        for w in xs.windows(2) {
            assert!((w[1] - w[0] - mm).abs() < 0.05);
        }
        let mut lens: Vec<i32> = boxes
            .iter()
            .filter(|b| b.2 < 0.5 && b.3 > 0.5 && b.3 < 12.0 && (b.1 - h.1).abs() < 12.0)
            .map(|b| (b.3 / mm * 10.0).round() as i32)
            .collect();
        lens.sort();
        lens.dedup();
        assert_eq!(lens, [10, 20, 30]);
    }
}
