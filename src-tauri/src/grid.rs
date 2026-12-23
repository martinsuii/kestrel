use base64::Engine as _;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, Rgb, RgbImage};
use crate::ocr::OcrWord;

pub const GRID_COLS: usize = 8;
pub const GRID_ROWS: usize = 6;
pub const SUB_COLS: usize = 6;
pub const SUB_ROWS: usize = 6;

pub struct SubGrid {
    pub base64: String,
    /// Crop rectangle in the original captured frame's pixel coordinates.
    pub crop_x: f64,
    pub crop_y: f64,
    pub crop_w: f64,
    pub crop_h: f64,
    pub frame_w: u32,
    pub frame_h: u32,
}

fn digit_pattern(c: char) -> [&'static str; 5] {
    match c {
        '0' => ["111", "101", "101", "101", "111"],
        '1' => ["010", "110", "010", "010", "111"],
        '2' => ["111", "001", "111", "100", "111"],
        '3' => ["111", "001", "111", "001", "111"],
        '4' => ["101", "101", "111", "001", "001"],
        '5' => ["111", "100", "111", "001", "111"],
        '6' => ["111", "100", "111", "101", "111"],
        '7' => ["111", "001", "001", "001", "001"],
        '8' => ["111", "101", "111", "101", "111"],
        '9' => ["111", "101", "111", "001", "111"],
        _ => ["000", "000", "000", "000", "000"],
    }
}

fn fill_rect(img: &mut RgbImage, x: i32, y: i32, w: i32, h: i32, color: Rgb<u8>) {
    let (iw, ih) = (img.width() as i32, img.height() as i32);
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(iw);
    let y1 = (y + h).min(ih);
    for yy in y0..y1 {
        for xx in x0..x1 {
            img.put_pixel(xx as u32, yy as u32, color);
        }
    }
}

fn draw_line_h(img: &mut RgbImage, y: i32, x0: i32, x1: i32, thick: i32, color: Rgb<u8>) {
    for t in -thick / 2..=thick / 2 {
        fill_rect(img, x0, y + t, x1 - x0, 1, color);
    }
}
fn draw_line_v(img: &mut RgbImage, x: i32, y0: i32, y1: i32, thick: i32, color: Rgb<u8>) {
    for t in -thick / 2..=thick / 2 {
        fill_rect(img, x + t, y0, 1, y1 - y0, color);
    }
}

fn draw_number_badge(img: &mut RgbImage, x: i32, y: i32, label: &str, scale: i32) {
    let glyph_w = 3 * scale;
    let glyph_h = 5 * scale;
    let gap = scale.max(1);
    let pad_x = scale + 1;
    let pad_y = scale;
    let text_w = glyph_w * label.chars().count() as i32 + gap * (label.chars().count() as i32 - 1).max(0);
    let bw = text_w + pad_x * 2;
    let bh = glyph_h + pad_y * 2;
    // Dark pill + thin light outline so labels read on any background.
    fill_rect(img, x - 1, y - 1, bw + 2, bh + 2, Rgb([245, 243, 238]));
    fill_rect(img, x, y, bw, bh, Rgb([15, 15, 15]));
    let mut cx = x + pad_x;
    for ch in label.chars() {
        let pat = digit_pattern(ch);
        for (row, line) in pat.iter().enumerate() {
            for (col, bit) in line.bytes().enumerate() {
                if bit == b'1' {
                    fill_rect(
                        img,
                        cx + col as i32 * scale,
                        y + pad_y + row as i32 * scale,
                        scale,
                        scale,
                        Rgb([250, 248, 242]),
                    );
                }
            }
        }
        cx += glyph_w + gap;
    }
}

fn draw_grid(img: &mut RgbImage, cols: usize, rows: usize, label_scale: i32, line_dark: i32, line_light: i32) {
    let w = img.width() as i32;
    let h = img.height() as i32;
    let cw = w / cols as i32;
    let ch = h / rows as i32;
    let dark = Rgb([18, 18, 18]);
    let light = Rgb([246, 244, 238]);
    for c in 0..=cols as i32 {
        let x = (c * cw).min(w - 1);
        draw_line_v(img, x, 0, h, line_dark, dark);
        draw_line_v(img, x, 0, h, line_light, light);
    }
    for r in 0..=rows as i32 {
        let y = (r * ch).min(h - 1);
        draw_line_h(img, y, 0, w, line_dark, dark);
        draw_line_h(img, y, 0, w, line_light, light);
    }
    for r in 0..rows {
        for c in 0..cols {
            let n = r * cols + c + 1;
            let x = c as i32 * cw + 6 + line_dark / 2;
            let y = r as i32 * ch + 6 + line_dark / 2;
            draw_number_badge(img, x, y, &n.to_string(), label_scale);
        }
    }
}

fn encode_base64(rgb: &RgbImage, quality: u8) -> Option<String> {
    let mut buf = Vec::new();
    let mut enc = JpegEncoder::new_with_quality(&mut buf, quality);
    enc.encode_image(&DynamicImage::ImageRgb8(rgb.clone())).ok()?;
    Some(base64::engine::general_purpose::STANDARD.encode(&buf))
}

/// Take the clean screenshot JPEG and return a second JPEG (base64) with a
/// numbered cols×rows grid drawn over the whole screen.
pub fn grid_overlay_base64(jpeg: &[u8], cols: usize, rows: usize) -> Option<String> {
    let img = image::load_from_memory(jpeg).ok()?;
    let mut rgb = img.to_rgb8();
    // Scale label size with resolution; the captured frame is ~1280px wide.
    let w = rgb.width() as f32;
    let scale = if w >= 1000.0 { 3 } else if w >= 600.0 { 2 } else { 1 };
    draw_grid(&mut rgb, cols, rows, scale, 4, 2);
    encode_base64(&rgb, 86)
}

/// Crop a main-grid cell (with a little context padding), upscale it, and draw
/// a finer sub-grid so the model can verify and pick a sub-cell for the click.
pub fn subgrid_for_cell(jpeg: &[u8], cell: usize, cols: usize, rows: usize, sub_cols: usize, sub_rows: usize) -> Option<SubGrid> {
    let img = image::load_from_memory(jpeg).ok()?;
    let rgb = img.to_rgb8();
    let (fw, fh) = (rgb.width(), rgb.height());
    if cell < 1 || cell > cols * rows || fw == 0 || fh == 0 { return None; }
    let cw = fw as f64 / cols as f64;
    let ch = fh as f64 / rows as f64;
    let idx = cell - 1;
    let col = idx % cols;
    let row = idx / cols;
    let x0 = col as f64 * cw;
    let y0 = row as f64 * ch;
    let pad_x = cw * 0.22;
    let pad_y = ch * 0.22;
    let cx0 = (x0 - pad_x).max(0.0);
    let cy0 = (y0 - pad_y).max(0.0);
    let cx1 = ((x0 + cw + pad_x).min(fw as f64)).max(cx0 + 8.0);
    let cy1 = ((y0 + ch + pad_y).min(fh as f64)).max(cy0 + 8.0);
    let ix0 = cx0.floor() as u32;
    let iy0 = cy0.floor() as u32;
    let iw = ((cx1 - cx0).round() as u32).max(8).min(fw - ix0);
    let ih = ((cy1 - cy0).round() as u32).max(8).min(fh - iy0);

    let crop = image::imageops::crop_imm(&rgb, ix0, iy0, iw, ih).to_image();
    // Upscale to a large, easily readable crop (max width ~800px).
    let long_edge = crop.width().max(crop.height()) as f32;
    let target = if long_edge < 700.0 { (crop.width() as f32 * (780.0 / long_edge)) as u32 } else { crop.width() };
    let scale_factor = target as f32 / crop.width() as f32;
    let new_w = target.max(320);
    let new_h = ((crop.height() as f32 * scale_factor).round() as u32).max(220);
    let mut up = image::imageops::resize(&crop, new_w, new_h, FilterType::CatmullRom);
    draw_grid(&mut up, sub_cols, sub_rows, 2, 4, 2);

    let b64 = encode_base64(&up, 88)?;
    Some(SubGrid {
        base64: b64,
        crop_x: ix0 as f64,
        crop_y: iy0 as f64,
        crop_w: iw as f64,
        crop_h: ih as f64,
        frame_w: fw,
        frame_h: fh,
    })
}


/// Build a close-up 5×5 micro-grid centred on a previously chosen sub-cell.
/// The crop spans the whole sub-cell grid neighbourhood so a pick that was one
/// or two sub-cells off still has the real target visible; the model picks a
/// micro-cell for the final click.
pub fn microgrid_for_subcell(
    jpeg: &[u8],
    cell: usize,
    subcell: usize,
    cols: usize,
    rows: usize,
    sub_cols: usize,
    sub_rows: usize,
    micro_cols: usize,
    micro_rows: usize,
) -> Option<SubGrid> {
    let img = image::load_from_memory(jpeg).ok()?;
    let rgb = img.to_rgb8();
    let (fw, fh) = (rgb.width(), rgb.height());
    if cell < 1 || cell > cols * rows || fw == 0 || fh == 0 { return None; }
    if subcell < 1 || subcell > sub_cols * sub_rows || micro_cols == 0 || micro_rows == 0 { return None; }

    // Same context-padded cell crop that subgrid_for_cell showed.
    let cw = fw as f64 / cols as f64;
    let ch = fh as f64 / rows as f64;
    let idx = cell - 1;
    let col = idx % cols;
    let row = idx / cols;
    let x0 = col as f64 * cw;
    let y0 = row as f64 * ch;
    let pad_x = cw * 0.22;
    let pad_y = ch * 0.22;
    let cx0 = (x0 - pad_x).max(0.0);
    let cy0 = (y0 - pad_y).max(0.0);
    let cx1 = ((x0 + cw + pad_x).min(fw as f64)).max(cx0 + 8.0);
    let cy1 = ((y0 + ch + pad_y).min(fh as f64)).max(cy0 + 8.0);
    let cell_ix0 = cx0.floor() as u32;
    let cell_iy0 = cy0.floor() as u32;
    let cell_iw = ((cx1 - cx0).round() as u32).max(8).min(fw - cell_ix0);
    let cell_ih = ((cy1 - cy0).round() as u32).max(8).min(fh - cell_iy0);

    let scw = cell_iw as f64 / sub_cols as f64;
    let sch = cell_ih as f64 / sub_rows as f64;
    let sidx = subcell - 1;
    let scol = sidx % sub_cols;
    let srow = sidx / sub_cols;
    let center_x = cell_ix0 as f64 + (scol as f64 + 0.5) * scw;
    let center_y = cell_iy0 as f64 + (srow as f64 + 0.5) * sch;

    let want_w = scw * micro_cols as f64;
    let want_h = sch * micro_rows as f64;
    let w = want_w.min(fw as f64);
    let h = want_h.min(fh as f64);
    let mx0 = (center_x - w / 2.0).clamp(0.0, (fw as f64 - w).max(0.0));
    let my0 = (center_y - h / 2.0).clamp(0.0, (fh as f64 - h).max(0.0));
    let ix0 = mx0.floor() as u32;
    let iy0 = my0.floor() as u32;
    let iw = (w.round() as u32).max(8).min(fw - ix0);
    let ih = (h.round() as u32).max(8).min(fh - iy0);

    let crop = image::imageops::crop_imm(&rgb, ix0, iy0, iw, ih).to_image();
    let long_edge = crop.width().max(crop.height()) as f32;
    let target = if long_edge < 760.0 { (crop.width() as f32 * (760.0 / long_edge)) as u32 } else { crop.width() };
    let scale_factor = target as f32 / crop.width() as f32;
    let new_w = target.max(320);
    let new_h = ((crop.height() as f32 * scale_factor).round() as u32).max(220);
    let mut up = image::imageops::resize(&crop, new_w, new_h, FilterType::CatmullRom);
    draw_grid(&mut up, micro_cols, micro_rows, 3, 4, 2);
    let b64 = encode_base64(&up, 90)?;
    Some(SubGrid {
        base64: b64,
        crop_x: ix0 as f64,
        crop_y: iy0 as f64,
        crop_w: iw as f64,
        crop_h: ih as f64,
        frame_w: fw,
        frame_h: fh,
    })
}

/// A numbered set-of-marks target built from OCR phrases.
#[derive(Clone, Debug)]
pub struct Mark {
    pub id: usize,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub cx: f64,
    pub cy: f64,
}

/// Group OCR words into phrase boxes and number them in reading order.
pub fn build_marks(words: &[OcrWord], max: usize) -> Vec<Mark> {
    let mut sorted: Vec<&OcrWord> = words.iter()
        .filter(|w| w.conf >= 35.0 && w.w > 1.0 && w.h > 1.0 && w.text.chars().any(|c| c.is_alphanumeric()))
        .collect();
    sorted.sort_by(|a, b| {
        a.cy.partial_cmp(&b.cy).unwrap_or(std::cmp::Ordering::Equal)
            .then(a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
    });
    let mut lines: Vec<Vec<&OcrWord>> = Vec::new();
    for w in sorted {
        let placed = if let Some(last) = lines.last_mut() {
            let lcy = last.iter().map(|x| x.cy).sum::<f64>() / last.len() as f64;
            let lh = last.iter().map(|x| x.h).sum::<f64>() / last.len() as f64;
            let tol = (lh.max(w.h) * 0.62).max(9.0);
            if (w.cy - lcy).abs() <= tol { last.push(w); true } else { false }
        } else { false };
        if !placed { lines.push(vec![w]); }
    }
    let mut marks: Vec<Mark> = Vec::new();
    for line in lines {
        let mut lw = line;
        lw.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
        let mut cur: Vec<&OcrWord> = Vec::new();
        let mut cur_x0 = 0.0f64; let mut cur_y0 = 0.0f64; let mut cur_x1 = 0.0f64; let mut cur_y1 = 0.0f64;
        let flush = |cur: &mut Vec<&OcrWord>, marks: &mut Vec<Mark>, x0: f64, y0: f64, x1: f64, y1: f64| {
            if cur.is_empty() { return; }
            let text = cur.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
            let x = x0; let y = y0; let w = (x1 - x0).max(2.0); let h = (y1 - y0).max(2.0);
            marks.push(Mark {
                id: 0, text, x, y, w, h,
                cx: x + w / 2.0, cy: y + h / 2.0,
            });
            cur.clear();
        };
        for w in lw {
            let gap = if cur.is_empty() { 0.0 } else { w.x - cur_x1 };
            let total_chars: usize = cur.iter().map(|x| x.text.chars().count()).sum::<usize>() + w.text.chars().count() + cur.len();
            let merge = !cur.is_empty() && gap <= (w.h.max(12.0) * 0.85) && total_chars <= 30 && cur.len() < 6;
            if !merge {
                flush(&mut cur, &mut marks, cur_x0, cur_y0, cur_x1, cur_y1);
                cur_x0 = w.x; cur_y0 = w.y; cur_x1 = w.x + w.w; cur_y1 = w.y + w.h;
            } else {
                cur_x0 = cur_x0.min(w.x); cur_y0 = cur_y0.min(w.y);
                cur_x1 = cur_x1.max(w.x + w.w); cur_y1 = cur_y1.max(w.y + w.h);
            }
            cur.push(w);
        }
        flush(&mut cur, &mut marks, cur_x0, cur_y0, cur_x1, cur_y1);
    }
    // Reading order, then cap + number.
    marks.sort_by(|a, b| {
        let ra = (a.cy / 14.0).round() as i64;
        let rb = (b.cy / 14.0).round() as i64;
        ra.cmp(&rb).then(a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
    });
    marks.truncate(max);
    for (i, m) in marks.iter_mut().enumerate() { m.id = i + 1; }
    marks
}

/// Draw numbered boxes + badges over the clean screenshot for set-of-marks clicks.
pub fn marks_overlay_base64(jpeg: &[u8], marks: &[Mark]) -> Option<String> {
    if marks.is_empty() { return None; }
    let img = image::load_from_memory(jpeg).ok()?;
    let mut rgb = img.to_rgb8();
    let fw = rgb.width() as f64;
    let fh = rgb.height() as f64;
    let scale = if fw >= 1000.0 { 2 } else { 1 };
    let dark = Rgb([15, 15, 15]);
    let light = Rgb([250, 248, 242]);
    for m in marks {
        let x = ((m.x / 1000.0) * fw).round() as i32;
        let y = ((m.y / 1000.0) * fh).round() as i32;
        let w = ((m.w / 1000.0) * fw).round().max(4.0) as i32;
        let h = ((m.h / 1000.0) * fh).round().max(4.0) as i32;
        let thick = (scale + 1).max(2);
        // outline: dark outer, light inner so it reads on any background
        draw_line_h(&mut rgb, y, x, x + w, thick, dark);
        draw_line_h(&mut rgb, y + h, x, x + w, thick, dark);
        draw_line_v(&mut rgb, x, y, y + h, thick, dark);
        draw_line_v(&mut rgb, x + w, y, y + h, thick, dark);
        draw_line_h(&mut rgb, y, x, x + w, 1, light);
        draw_line_h(&mut rgb, y + h, x, x + w, 1, light);
        draw_line_v(&mut rgb, x, y, y + h, 1, light);
        draw_line_v(&mut rgb, x + w, y, y + h, 1, light);
        let label = m.id.to_string();
        let badge_y = (y - (7 * scale + 4)).max(2);
        draw_number_badge(&mut rgb, x.max(2), badge_y, &label, scale.max(2));
    }
    encode_base64(&rgb, 86)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_overlay_and_subgrid_work() {
        let mut rgb = RgbImage::new(640, 360);
        for p in rgb.pixels_mut() { *p = Rgb([240, 240, 240]); }
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, 85).encode_image(&DynamicImage::ImageRgb8(rgb)).unwrap();
        let grid = grid_overlay_base64(&jpeg, GRID_COLS, GRID_ROWS).expect("grid");
        assert!(grid.len() > 1000);
        let sub = subgrid_for_cell(&jpeg, 1, GRID_COLS, GRID_ROWS, SUB_COLS, SUB_ROWS).expect("subgrid");
        assert!(sub.frame_w == 640 && sub.frame_h == 360);
        assert!(sub.base64.len() > 1000);
        assert!(sub.crop_w > 0.0 && sub.crop_h > 0.0);
        assert!(subgrid_for_cell(&jpeg, 999, GRID_COLS, GRID_ROWS, SUB_COLS, SUB_ROWS).is_none());
        let micro = microgrid_for_subcell(&jpeg, 1, 1, GRID_COLS, GRID_ROWS, SUB_COLS, SUB_ROWS, 5, 5).expect("micro");
        assert!(micro.base64.len() > 1000);
        assert!(micro.crop_w > 0.0 && micro.crop_h > 0.0);
    }

    #[test]
    fn marks_group_phrases_and_draw_overlay() {
        let w = |text: &str, x: f64, y: f64, width: f64| OcrWord {
            text: text.into(), conf: 90.0, x, y, w: width, h: 20.0, cx: x + width / 2.0, cy: y + 10.0,
        };
        let words = vec![
            w("Add", 100.0, 100.0, 30.0),
            w("to", 134.0, 100.0, 18.0),
            w("cart", 156.0, 100.0, 30.0),
            w("Checkout", 400.0, 100.0, 70.0),
            w("Buy", 100.0, 300.0, 30.0),
        ];
        let marks = build_marks(&words, 20);
        assert_eq!(marks.len(), 3);
        assert_eq!(marks[0].id, 1);
        assert!(marks.iter().any(|m| m.text == "Add to cart"));
        assert_eq!(marks[1].text, "Checkout");
        let mut rgb = RgbImage::new(640, 360);
        for p in rgb.pixels_mut() { *p = Rgb([240, 240, 240]); }
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, 85).encode_image(&DynamicImage::ImageRgb8(rgb)).unwrap();
        let overlay = marks_overlay_base64(&jpeg, &marks).expect("marks");
        assert!(overlay.len() > 1000);
    }
}
