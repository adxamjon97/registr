//! Pictures of a spreadsheet document: PNG and JPEG files as they are, their sizes, and the pixels of a PNG for a window. A JPEG is read by `zune-jpeg`.
use crate::zlib::inflate;
use std::cell::OnceCell;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Png, Jpeg }
/// A file of a picture. `rgba` is read once, when a window asks for it.
pub struct Image { pub kind: Kind, pub bytes: Vec<u8>, pub width: u32, pub height: u32, rgba: OnceCell<Result<Vec<u8>, String>>, /** A bar code, if this is one of ours. */ bars: OnceCell<Option<crate::barcode::Drawing>> }
impl std::fmt::Debug for Image { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{:?} {}x{}", self.kind, self.width, self.height) } }
impl PartialEq for Image { fn eq(&self, o: &Image) -> bool { self.bytes == o.bytes } }
impl Image {
    /// Any PNG, JPEG or SVG. The size comes from the header.
    pub fn new(bytes: Vec<u8>) -> Result<Image, String> {
        // a drawing becomes a PNG: whoever takes a picture need not know of it
        let bytes = match drawing(&bytes) { Some(t) => { let (w, h, p) = crate::svg::render(t)?; to_png(w, h, &p) } None => bytes };
        let (kind, width, height) = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            if bytes.len() < 24 || &bytes[12..16] != b"IHDR" { return Err("PNG: нет заголовка".into()) }
            (Kind::Png, be(&bytes[16..20]), be(&bytes[20..24]))
        } else if bytes.starts_with(&[0xFF, 0xD8]) {
            let (w, h, _) = jpeg_head(&bytes)?;
            (Kind::Jpeg, w, h)
        } else { return Err("Картинка: нужен файл PNG или JPEG".into()) };
        if width == 0 || height == 0 || width > 30_000 || height > 30_000 { return Err("Картинка: неверный размер".into()) }
        Ok(Image { kind, bytes, width, height, rgba: OnceCell::new(), bars: OnceCell::new() })
    }
    pub fn read(path: &std::path::Path) -> Result<Image, String> { crate::allow::read(path)?; Image::new(std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?) }
    /// Pixels in rows, four bytes each, not premultiplied.
    pub fn rgba(&self) -> Result<&[u8], String> { self.rgba.get_or_init(|| match self.kind { Kind::Png => png(&self.bytes), Kind::Jpeg => jpeg(&self.bytes, self.width, self.height) }).as_deref().map_err(Clone::clone) }
    /// Boxes and texts to draw instead of the pixels: only our bar codes have them.
    pub fn bars(&self) -> Option<&crate::barcode::Drawing> { self.bars.get_or_init(|| crate::barcode::Code::read(chunk(&self.bytes, b"rgBC")?)?.draw().ok()).as_ref() }
    /// `data:` for a page of HTML.
    pub fn data_url(&self) -> String { format!("data:image/{};base64,{}", if self.kind == Kind::Png { "png" } else { "jpeg" }, base64(&self.bytes)) }
    /// How many colour components a JPEG has: 1 or 3.
    pub fn components(&self) -> u8 { if self.kind == Kind::Jpeg { jpeg_head(&self.bytes).map_or(3, |h| h.2) } else { 3 } }
}
/// The pixels of a JPEG, a progressive one and one of four inks, too.
fn jpeg(d: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
    let o = DecoderOptions::default().set_max_width(30_000).set_max_height(30_000).jpeg_set_out_colorspace(ColorSpace::RGBA);
    let out = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(d), o).decode().map_err(|e| format!("JPEG: {e:?}"))?;
    if out.len() != w as usize * h as usize * 4 { return Err("JPEG: размер не тот, что в заголовке".into()) }
    Ok(out)
}
/// The text of an SVG.
fn drawing(b: &[u8]) -> Option<&str> { let t = std::str::from_utf8(b).ok()?.trim_start_matches('\u{feff}').trim_start(); (t.starts_with('<') && t.contains("<svg")).then_some(t) }
fn be(b: &[u8]) -> u32 { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) }
/// The body of a chunk of a PNG that stands before its pixels.
fn chunk<'a>(d: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    let mut at = if d.starts_with(b"\x89PNG") { 8 } else { return None };
    while at + 8 <= d.len() && &d[at + 4..at + 8] != b"IDAT" {
        let n = be(&d[at..]) as usize;
        if &d[at + 4..at + 8] == name { return d.get(at + 8..at + 8 + n) }
        at += 12 + n;
    }
    None
}
/// Width, height and components from the frame header of a JPEG.
fn jpeg_head(d: &[u8]) -> Result<(u32, u32, u8), String> {
    let mut at = 2;
    while at + 9 < d.len() {
        if d[at] != 0xFF { return Err("JPEG: неверный маркер".into()) }
        let m = d[at + 1];
        if m == 0xFF { at += 1; continue }
        let n = u16::from_be_bytes([d[at + 2], d[at + 3]]) as usize;
        if matches!(m, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
            return Ok((u16::from_be_bytes([d[at + 7], d[at + 8]]) as u32, u16::from_be_bytes([d[at + 5], d[at + 6]]) as u32, d[at + 9]))
        }
        if m == 0xDA || m == 0xD9 { break }
        at += 2 + n;
    }
    Err("JPEG: нет заголовка кадра".into())
}
/// The pixels of a PNG: colour types 0, 2, 3, 4 and 6, 1 to 16 bits, not interlaced.
fn png(d: &[u8]) -> Result<Vec<u8>, String> {
    let (mut at, mut idat, mut palette, mut clear) = (8, vec![], vec![], vec![]);
    let (mut w, mut h, mut depth, mut kind, mut laced) = (0usize, 0usize, 8u8, 0u8, false);
    while at + 8 <= d.len() {
        let n = be(&d[at..]) as usize;
        let name = &d[at + 4..at + 8];
        let body = d.get(at + 8..at + 8 + n).ok_or("PNG: файл оборван")?;
        match name {
            b"IHDR" => { (w, h, depth, kind, laced) = (be(body) as usize, be(&body[4..]) as usize, body[8], body[9], body[12] != 0) }
            b"PLTE" => palette = body.to_vec(),
            b"tRNS" => clear = body.to_vec(),
            b"IDAT" => idat.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        at += 12 + n;
    }
    if laced { return Err("PNG: чересстрочный файл пока не читается".into()) }
    let channels = match kind { 0 => 1, 2 => 3, 3 => 1, 4 => 2, 6 => 4, _ => return Err("PNG: неизвестный тип цвета".into()) };
    if !matches!(depth, 1 | 2 | 4 | 8 | 16) { return Err("PNG: неверная глубина".into()) }
    let bits = channels * depth as usize;
    let (line, step) = ((w * bits).div_ceil(8), bits.div_ceil(8).max(1));
    let raw = inflate(&idat)?;
    if raw.len() < (line + 1) * h { return Err("PNG: данных меньше, чем надо".into()) }
    // filters of rows are undone against the row before
    let mut rows = vec![0u8; line * h];
    for y in 0..h {
        let f = raw[y * (line + 1)];
        let src = &raw[y * (line + 1) + 1..(y + 1) * (line + 1)];
        let (before, now) = rows.split_at_mut(y * line);
        let up = if y > 0 { &before[(y - 1) * line..] } else { &[][..] };
        let now = &mut now[..line];
        for x in 0..line {
            let (a, b, c) = (if x >= step { now[x - step] } else { 0 }, if y > 0 { up[x] } else { 0 }, if y > 0 && x >= step { up[x - step] } else { 0 });
            now[x] = src[x].wrapping_add(match f {
                0 => 0, 1 => a, 2 => b, 3 => ((a as u16 + b as u16) / 2) as u8,
                4 => { let p = a as i16 + b as i16 - c as i16; let (pa, pb, pc) = ((p - a as i16).abs(), (p - b as i16).abs(), (p - c as i16).abs()); if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c } }
                _ => return Err("PNG: неизвестный фильтр".into()),
            });
        }
    }
    let mut out = Vec::with_capacity(w * h * 4);
    // a sample of a row as a byte: the high bits of a deep one, a small one is stretched
    let sample = |row: &[u8], i: usize| -> u8 { match depth { 8 => row[i], 16 => row[i * 2], _ => { let per = 8 / depth as usize; let v = row[i / per] >> (8 - depth as usize * (i % per + 1)) & ((1u16 << depth) - 1) as u8; if kind == 3 { v } else { v * (255 / ((1u16 << depth) - 1) as u8) } } } };
    for y in 0..h {
        let row = &rows[y * line..(y + 1) * line];
        for x in 0..w {
            let s = |k: usize| sample(row, x * channels + k);
            match kind {
                0 => { let g = s(0); let a = if clear.len() >= 2 && (clear[1] as u16 | (clear[0] as u16) << 8) == gray16(row, x, depth) { 0 } else { 255 }; out.extend([g, g, g, a]) }
                2 => { let (r, g, b) = (s(0), s(1), s(2)); let a = if clear.len() >= 6 && [clear[1], clear[3], clear[5]] == [r, g, b] && depth == 8 { 0 } else { 255 }; out.extend([r, g, b, a]) }
                3 => { let i = s(0) as usize; let p = palette.get(i * 3..i * 3 + 3).ok_or("PNG: нет цвета в палитре")?; out.extend([p[0], p[1], p[2], clear.get(i).copied().unwrap_or(255)]) }
                4 => { let g = s(0); out.extend([g, g, g, s(1)]) }
                _ => out.extend([s(0), s(1), s(2), s(3)]),
            }
        }
    }
    Ok(out)
}
fn gray16(row: &[u8], x: usize, depth: u8) -> u16 { match depth { 16 => u16::from_be_bytes([row[x * 2], row[x * 2 + 1]]), 8 => row[x] as u16, _ => { let per = 8 / depth as usize; (row[x / per] >> (8 - depth as usize * (x % per + 1)) & ((1u16 << depth) - 1) as u8) as u16 } } }
/// A file of rows of RGB or RGBA. Rows are written as they differ from the row above: tables have many equal ones.
pub fn to_png(w: usize, h: usize, rgb: &[u8]) -> Vec<u8> { to_png_with(w, h, rgb, None) }
/// The same with one chunk of our own.
pub(crate) fn to_png_with(w: usize, h: usize, rgb: &[u8], more: Option<(&[u8; 4], &[u8])>) -> Vec<u8> {
    static CRC: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = CRC.get_or_init(|| std::array::from_fn(|i| (0..8).fold(i as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 })));
    let line = rgb.len() / h.max(1);
    let mut raw = Vec::with_capacity((line + 1) * h);
    for y in 0..h {
        raw.push(if y == 0 { 0 } else { 2 });
        let now = &rgb[y * line..(y + 1) * line];
        if y == 0 { raw.extend(now) } else { raw.extend(now.iter().zip(&rgb[(y - 1) * line..]).map(|(a, b)| a.wrapping_sub(*b))) }
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut put = |name: &[u8; 4], body: &[u8]| {
        out.extend((body.len() as u32).to_be_bytes());
        let from = out.len();
        out.extend(name);
        out.extend(body);
        let crc = !out[from..].iter().fold(!0u32, |c, b| t[(c as u8 ^ b) as usize] ^ c >> 8);
        out.extend(crc.to_be_bytes());
    };
    let mut head = [w as u32, h as u32].map(u32::to_be_bytes).concat();
    head.extend([8, if line == w * 4 { 6 } else { 2 }, 0, 0, 0]);
    put(b"IHDR", &head);
    if let Some((name, body)) = more { put(name, body) }
    put(b"IDAT", &crate::zlib::deflate(&raw));
    put(b"IEND", &[]);
    out
}
pub fn base64(d: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(d.len().div_ceil(3) * 4);
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (c.get(1).copied().unwrap_or(0) as u32) << 8 | c.get(2).copied().unwrap_or(0) as u32;
        for k in 0..4 { o.push(if k <= c.len() { T[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' }) }
    }
    o
}
pub fn unbase64(t: &str) -> Result<Vec<u8>, String> {
    let (mut o, mut n, mut bits) = (vec![], 0u32, 0);
    for c in t.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, b'=' => break, b' ' | b'\n' | b'\r' | b'\t' => continue, _ => return Err("base64: неверный символ".into()) };
        n = n << 6 | v as u32; bits += 6;
        if bits >= 8 { bits -= 8; o.push((n >> bits) as u8); n &= (1 << bits) - 1 }
    }
    Ok(o)
}

/// How a picture fills its place.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Fit { /** As big as the file says, from the top left corner. */ Real, #[default] Stretch, /** As big as it can be with its proportions kept, in the middle. */ Keep }
/// A picture on a document, anchored to cells: `rows` and `cols` are the first and the last cell, `offset` how far inside them its left, top, right and bottom are, in pixels.
#[derive(Clone, Debug)]
pub struct Picture { pub name: String, pub image: Option<Rc<Image>>, pub rows: (usize, usize), pub cols: (usize, usize), pub offset: [f32; 4], pub fit: Fit, /** A chart instead of an image: that of Gantt or an ordinary one. */ pub gantt: Option<crate::placed::Placed> }
/// A picture that may go to another thread: the file instead of the shared image.
#[derive(Clone, Debug)]
pub struct Pack { pub name: String, pub bytes: Option<Vec<u8>>, pub rows: (usize, usize), pub cols: (usize, usize), pub offset: [f32; 4], pub fit: Fit, pub gantt: Option<Box<crate::placed::Packed>> }
impl Pack { pub fn picture(&self) -> Picture { Picture { name: self.name.clone(), image: self.bytes.as_ref().and_then(|b| Image::new(b.clone()).ok()).map(Rc::new), rows: self.rows, cols: self.cols, offset: self.offset, fit: self.fit, gantt: self.gantt.as_ref().map(|g| g.placed()) } } }
impl Picture {
    pub fn new(name: &str) -> Picture { Picture { name: name.into(), image: None, rows: (0, 0), cols: (0, 0), offset: [0.0; 4], fit: Fit::Stretch, gantt: None } }
    pub fn pack(&self) -> Pack { Pack { name: self.name.clone(), bytes: self.image.as_ref().map(|i| i.bytes.clone()), rows: self.rows, cols: self.cols, offset: self.offset, fit: self.fit, gantt: self.gantt.as_ref().map(|g| Box::new(g.pack())) } }
    /// Whether there is something to draw.
    pub fn seen(&self) -> bool { self.image.is_some() || self.gantt.is_some() }
    /// Where the image is drawn in the frame `q` (left, top, right, bottom); `None` for a picture without an image.
    pub fn frame(&self, q: [f32; 4]) -> Option<[f32; 4]> {
        let i = self.image.as_ref()?;
        let (w, h) = (q[2] - q[0], q[3] - q[1]);
        let (iw, ih) = (i.width as f32, i.height as f32);
        Some(match self.fit {
            Fit::Stretch => q,
            Fit::Real => [q[0], q[1], q[0] + iw.min(w), q[1] + ih.min(h)],
            Fit::Keep => { let k = (w / iw).min(h / ih); let (x, y) = (q[0] + (w - iw * k) / 2.0, q[1] + (h - ih * k) / 2.0); [x, y, x + iw * k, y + ih * k] }
        })
    }
}
#[cfg(test)]
pub mod tests {
    use super::*;
    fn crc(d: &[u8]) -> u32 { !d.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 })) }
    /// A PNG of rows of pixels, `kind` as the file has it, 8 bits; each row with the filter `filter`.
    pub fn encode(w: u32, h: u32, kind: u8, pixels: &[u8], filter: u8) -> Vec<u8> {
        let channels = match kind { 0 => 1, 2 => 3, 4 => 2, _ => 4 };
        let line = w as usize * channels;
        let mut raw = vec![];
        for y in 0..h as usize {
            raw.push(filter);
            let row = &pixels[y * line..(y + 1) * line];
            for x in 0..line {
                let (a, b) = (if x >= channels { row[x - channels] } else { 0 }, if y > 0 { pixels[(y - 1) * line + x] } else { 0 });
                raw.push(row[x].wrapping_sub(match filter { 1 => a, 2 => b, 3 => ((a as u16 + b as u16) / 2) as u8, _ => 0 }));
            }
        }
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk = |name: &[u8], body: &[u8]| { out.extend((body.len() as u32).to_be_bytes()); let mut c = name.to_vec(); c.extend(body); out.extend(&c); out.extend(crc(&c).to_be_bytes()) };
        let mut head = vec![]; head.extend(w.to_be_bytes()); head.extend(h.to_be_bytes()); head.extend([8, kind, 0, 0, 0]);
        chunk(b"IHDR", &head);
        chunk(b"IDAT", &crate::zlib::deflate(&raw));
        chunk(b"IEND", &[]);
        out
    }
    #[test]
    fn a_png_is_read_back_pixel_by_pixel() {
        let pixels: Vec<u8> = (0..4 * 3 * 4).map(|k| (k * 37 % 256) as u8).collect();
        for filter in 0..4 {
            let f = encode(4, 3, 6, &pixels, filter);
            let i = Image::new(f).unwrap();
            assert_eq!((i.kind, i.width, i.height), (Kind::Png, 4, 3));
            assert_eq!(i.rgba().unwrap(), &pixels[..], "filter {filter}");
        }
        // grey without alpha, and RGB
        let i = Image::new(encode(2, 1, 0, &[10, 200], 1)).unwrap();
        assert_eq!(i.rgba().unwrap(), [10, 10, 10, 255, 200, 200, 200, 255]);
        let i = Image::new(encode(1, 2, 2, &[1, 2, 3, 4, 5, 6], 2)).unwrap();
        assert_eq!(i.rgba().unwrap(), [1, 2, 3, 255, 4, 5, 6, 255]);
        assert!(Image::new(b"GIF89a".to_vec()).is_err());
        assert!(i.data_url().starts_with("data:image/png;base64,iVBORw0KGgo"));
    }
    #[test]
    fn a_jpeg_tells_its_size() {
        // SOI, APP0, SOF0 of 300x200 with three components
        let mut d = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 16]; d.extend([0; 14]);
        d.extend([0xFF, 0xC0, 0, 17, 8, 0, 200, 1, 44, 3]); d.extend([0; 9]);
        d.extend([0xFF, 0xDA, 0, 2]);
        let i = Image::new(d).unwrap();
        assert_eq!((i.kind, i.width, i.height, i.components()), (Kind::Jpeg, 300, 200, 3));
        assert!(i.rgba().is_err());
    }
    #[test]
    fn base64_goes_there_and_back() {
        for d in [&b""[..], b"a", b"ab", b"abc", b"abcd", &(0..=255).collect::<Vec<u8>>()] { assert_eq!(unbase64(&base64(d)).unwrap(), d) }
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(unbase64("TWF\nu").unwrap(), b"Man");
    }
    #[test]
    fn a_picture_is_fitted_into_its_frame() {
        let mut p = Picture::new("Р");
        p.image = Some(Rc::new(Image::new(encode(4, 2, 6, &[0; 32], 0)).unwrap()));
        let q = [10.0, 10.0, 50.0, 50.0];
        assert_eq!(p.frame(q), Some(q));
        p.fit = Fit::Real;
        assert_eq!(p.frame(q), Some([10.0, 10.0, 14.0, 12.0]));
        p.fit = Fit::Keep;
        assert_eq!(p.frame(q), Some([10.0, 20.0, 50.0, 40.0]));
        assert_eq!(Picture::new("").frame(q), None);
    }
}
