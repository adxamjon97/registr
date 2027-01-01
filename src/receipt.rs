//! `ПринтерЧеков`: receipts straight to a thermal printer in the commands ESC/POS, over the network, a port or a file of a device. No driver is needed. Nothing fiscal is here.
use crate::barcode::Code as Bars;
use crate::face::face;
use crate::files::{Code, decode, encode};
use crate::interp::{Interp, Res, idx, truth};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::raster::Canvas;
use crate::value::Value;
use std::cell::RefCell;
use std::rc::Rc;

type R<T> = Result<T, String>;
/// A letter of the printer's own font, in dots.
const LETTER: usize = 12;
/// Letters we draw ourselves are about as big: the size and the height of a line.
const SIZE: f32 = 22.0;
const LINE: f32 = 30.0;
/// Rows of dots in one command: cheap printers have little memory.
const BAND: usize = 256;
/// Dots of the longest strip, about four metres.
const LONG: f32 = 32_000.0;
/// Darker than this is black.
const DARK: u32 = 160;

#[derive(Clone, Copy, PartialEq)]
enum Side { Left, Middle, Right }
/// `code`: letters of the printer and the number of their table; `None`: every text is drawn. `out`: commands that wait for `Отправить`.
pub struct Receipt { name: String, speed: u32, dots: usize, code: Option<(Code, u8)>, out: Vec<u8>, /** The set up printer has a knife and a drawer. */ is_cut: bool, is_drawer: bool }

/// Signs that code pages lack, by those that look the same.
fn plain(t: &str) -> String {
    t.chars().filter(|c| !c.is_control() || *c == '\t').map(|c| match c { 'ʻ' | 'ʼ' | '‘' | '’' | '`' | 'ʹ' => '\'', '«' | '»' | '“' | '”' | '„' => '"', '–' | '—' | '−' => '-', '\u{a0}' | '\u{202f}' | '\u{2009}' | '\t' => ' ', c => c }).collect()
}
/// Lines of a text no longer than `most` letters, broken at spaces.
fn fold(t: &str, most: usize) -> Vec<String> {
    let (mut o, mut line) = (vec![], String::new());
    let len = |t: &str| t.chars().count();
    for (n, w) in t.split(' ').enumerate() {
        if !line.is_empty() && len(&line) + 1 + len(w) > most { o.push(std::mem::take(&mut line)) } else if n > 0 { line.push(' ') }
        line += w;
        while len(&line) > most { let cut = line.char_indices().nth(most).map_or(line.len(), |c| c.0); let rest = line.split_off(cut); o.push(std::mem::replace(&mut line, rest)) }
    }
    o.push(line);
    o
}
impl Receipt {
    fn new(name: &str, speed: u32, dots: usize, code: Option<(Code, u8)>) -> Receipt { let mut r = Receipt { name: name.trim().into(), speed, dots, code, out: vec![], is_cut: true, is_drawer: true }; r.begin(); r }
    fn begin(&mut self) {
        self.out = vec![0x1B, b'@'];
        if let Some((_, n)) = self.code { self.out.extend([0x1B, b't', n]) }
    }
    /// The bytes of a text; `None`: the printer has not all of its letters.
    fn bytes(&self, t: &str) -> Option<Vec<u8>> { let (c, _) = self.code?; let b = encode(t, c); (decode(&b, c) == t).then_some(b) }
    /// Each line of a text on its own.
    fn text(&mut self, t: &str, side: Side, bold: bool, size: usize) {
        for p in t.split('\n') {
            let p = plain(p);
            let most = (self.dots / LETTER / size).max(1);
            match self.bytes(&p) { Some(_) => for l in fold(&p, most) { self.put(&l, side, bold, size) }, None => self.drawn(&p, "", side, bold, size) }
        }
    }
    /// A line the printer writes with its own letters.
    fn put(&mut self, t: &str, side: Side, bold: bool, size: usize) {
        let b = self.bytes(t).unwrap_or_default();
        let k = size as u8 - 1;
        self.out.extend([0x1B, b'a', side as u8, 0x1B, b'E', bold as u8, 0x1D, b'!', k << 4 | k]);
        self.out.extend(b);
        self.out.push(b'\n');
    }
    /// What is bought at the left, the money at the right; the money goes to the next line when there is no room.
    fn columns(&mut self, a: &str, b: &str, bold: bool, size: usize) {
        let (a, b) = (plain(a), plain(b));
        let most = (self.dots / LETTER / size).max(1);
        if self.bytes(&a).is_none() || self.bytes(&b).is_none() { return self.drawn(&a, &b, Side::Left, bold, size) }
        let mut lines = fold(&a, most);
        let last = lines.pop().unwrap_or_default();
        for l in lines { self.put(&l, Side::Left, bold, size) }
        let (x, y) = (last.chars().count(), b.chars().count());
        if x + 1 + y <= most { self.put(&format!("{last}{}{b}", " ".repeat(most - x - y)), Side::Left, bold, size) } else { self.put(&last, Side::Left, bold, size); for l in fold(&b, most) { self.put(&l, Side::Right, bold, size) } }
    }
    /// The same drawn by us; `b` stands at the right of the last line.
    fn drawn(&mut self, a: &str, b: &str, side: Side, bold: bool, size: usize) {
        let (f, s, line, wide) = (face(bold), SIZE * size as f32, LINE * size as f32, self.dots as f32);
        let mut rows: Vec<Vec<(f32, String)>> = f.lines(if a.is_empty() { " " } else { a }, Some(wide / s)).into_iter().map(|l| { let free = (wide - l.width * s).max(0.0); vec![(match side { Side::Left => 0.0, Side::Middle => free / 2.0, Side::Right => free }, l.text)] }).collect();
        if !b.is_empty() {
            let w = f.width(b) * s;
            let fits = rows.last().is_some_and(|r| r.iter().all(|(x, t)| x + f.width(t) * s + s / 2.0 <= wide - w));
            if !fits { rows.push(vec![]) }
            if let Some(r) = rows.last_mut() { r.push(((wide - w).max(0.0), b.into())) }
        }
        let c = crate::pdf::texts(wide, line * rows.len() as f32, &rows.iter().enumerate().flat_map(|(n, r)| r.iter().map(move |(x, t)| (*x, line * n as f32 + line * 0.78, t.as_str()))).collect::<Vec<_>>(), s, bold);
        self.dots(&c, Side::Left);
    }
    /// Dots of a picture, in bands. What is left of the paper stays white.
    fn dots(&mut self, c: &Canvas, side: Side) {
        let (w, bytes) = (c.width.min(self.dots), self.dots.div_ceil(8));
        let from = match side { Side::Left => 0, Side::Middle => (self.dots - w) / 2, Side::Right => self.dots - w };
        for y0 in (0..c.height).step_by(BAND) {
            let n = BAND.min(c.height - y0);
            self.out.extend([0x1B, b'a', 0, 0x1D, b'v', b'0', 0, bytes as u8, (bytes >> 8) as u8, n as u8, (n >> 8) as u8]);
            let at = self.out.len();
            self.out.resize(at + bytes * n, 0);
            for y in 0..n { for x in 0..w {
                let p = &c.pixels[((y0 + y) * c.width + x) * 3..][..3];
                if (p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000 < DARK { self.out[at + y * bytes + (from + x) / 8] |= 0x80 >> ((from + x) % 8) }
            } }
        }
    }
    /// `module`: dots of the thinnest bar, if it was said; else as big as it is good for a reader.
    fn bars(&mut self, b: &Bars, module: Option<usize>, side: Side) -> R<()> {
        let d = b.draw()?;
        let most = (self.dots as f32 / d.wide) as usize;
        let k = module.unwrap_or(if b.kind.flat() { 6 } else { 3 }).min(most);
        if k == 0 { return Err("Штрихкод не помещается на ленту: сократите текст или выберите QR".into()) }
        self.dots(&crate::pdf::code(&d, k as f32), side);
        Ok(())
    }
    /// A document as wide as the paper, but not bigger than it is on other paper.
    fn sheet(&mut self, s: &crate::sheet::Sheet) -> R<()> { let c = crate::pdf::tape(s, self.dots as f32, LONG)?; self.dots(&c, Side::Left); Ok(()) }
    pub(crate) fn send(&mut self) -> R<()> {
        crate::devices::deliver(&self.name, self.speed, &self.out)?;
        self.begin();
        Ok(())
    }
    /// From edge to edge: our own hyphens are narrower than those of the printer.
    fn rule(&mut self) {
        if self.code.is_some() { return self.text(&"-".repeat(self.dots / LETTER), Side::Left, false, 1) }
        let mut canvas = Canvas { width: self.dots, height: LINE as usize, pixels: vec![255; self.dots * LINE as usize * 3] };
        let middle = LINE as usize / 2;
        for y in middle..middle + 2 { for x in (0..self.dots).filter(|x| x % LETTER < 8) { canvas.pixels[(y * self.dots + x) * 3..][..3].fill(0) } }
        self.dots(&canvas, Side::Left);
    }
    /// The paper goes to the knife first.
    fn cut(&mut self) { if self.is_cut { self.out.extend([0x1D, b'V', 66, 0]) } }
    fn drawer(&mut self, number: u8) { if self.is_drawer { self.out.extend([0x1B, b'p', number - 1, 25, 250]) } }
    /// The printer that is set up on this computer.
    fn of(set: &crate::devices::ReceiptPrinter) -> Receipt {
        use crate::devices::Letters;
        let code = match set.letters { Letters::Drawn => None, Letters::Dos => Some((Code::Oem, 17)), Letters::Windows => Some((Code::Ansi, 46)) };
        Receipt { is_cut: set.is_cut, is_drawer: set.is_drawer, ..Receipt::new(&set.place.target(), set.place.speed, if set.paper == 58 { 384 } else { 576 }, code) }
    }
}
/// Letters of all alphabets we have, both edges of the paper, a code for a scanner, the knife.
pub(crate) fn sample(set: &crate::devices::ReceiptPrinter) -> R<Receipt> {
    let mut r = Receipt::of(set);
    r.text("Registr", Side::Middle, true, 2);
    r.text(t!("Пробный чек"), Side::Middle, false, 1);
    r.rule();
    r.columns("Чай чёрный, 2 × 15 000", "30 000", false, 1);
    r.columns("Şakar, 1 kg", "14 000", false, 1);
    r.columns("Қаҳва, Ўзбекистон", "8 500", false, 1);
    r.rule();
    r.columns(t!("ИТОГО"), "52 500", true, 2);
    r.bars(&Bars::new(crate::barcode::Kind::Ean13, "4780012345677"), None, Side::Middle)?;
    r.text("\n\n", Side::Left, false, 1);
    r.cut();
    Ok(r)
}

impl Interp {
    /// The device, the width of the paper (58 or 80), the encoding, the speed of a port, the number of the table of letters.
    pub(crate) fn receipt_new(&self, a: &[Value]) -> Res<Obj> {
        let some = |i: usize| given(a, i).filter(|v| !matches!(v, Value::Undefined));
        if some(0).is_none() {
            let set = crate::devices::Devices::here().receipt.ok_or_else(|| t!("Принтер чеков не настроен: откройте «Настройки», «Устройства»").to_string())?;
            return Ok(Obj::Receipt(RefCell::new(Receipt::of(&set))))
        }
        if let (1, Some(Value::Str(name))) = (a.len(), some(0)) {
            if let Some(printer) = crate::devices::Devices::here().orders(name) {
                let set = printer.ok_or_else(|| t!("Принтер заказов «{name}» не настроен: откройте «Настройки», «Устройства»", name))?;
                return Ok(Obj::Receipt(RefCell::new(Receipt::of(set))))
            }
        }
        let dots = match some(1).map_or(Ok(80), idx)? { 58 => 384, 80 => 576, n => return Err(format!("Ширина ленты {n}: нужно 58 или 80 мм").into()) };
        let name = some(2).map_or(Ok("cp866".into()), |v| if matches!(v, Value::Str(_)) { self.text(v) } else { Ok(String::new()) })?;
        let code = if matches!(name.trim().to_lowercase().as_str(), "растр" | "raster") { None } else {
            let c = some(2).map_or(Ok(Code::Oem), |v| self.code(Some(v)))?;
            let usual = match c { Code::Oem => 17, Code::Ansi => 46, _ => return Err("Кодировка принтера чеков: cp866, windows-1251 или «Растр»".into()) };
            let n = some(4).map_or(Ok(usual), idx)?;
            Some((c, u8::try_from(n).map_err(|_| "Номер кодовой страницы: от 0 до 255")?))
        };
        let to = self.text(need(a, 0)?)?;
        if to.trim().is_empty() { return Err("Не указан принтер чеков".into()) }
        Ok(Obj::Receipt(RefCell::new(Receipt::new(&to, some(3).map_or(Ok(9600), idx)? as u32, dots, code))))
    }
    pub(crate) fn receipt_call(&self, r: &RefCell<Receipt>, low: &str, a: &[Value]) -> Res<Option<Value>> {
        let some = |i: usize| given(a, i).filter(|v| !matches!(v, Value::Undefined));
        let side = |i: usize, usual: Side| -> Res<Side> { Ok(match some(i) { None => usual, Some(Value::Sys(_, v)) => match &**v { "Центр" => Side::Middle, "Право" => Side::Right, _ => Side::Left }, Some(_) => return Err("Выравнивание: нужно значение ГоризонтальноеПоложение".into()) }) };
        let bold = |i: usize| some(i).map_or(Ok(false), truth);
        let size = |i: usize| -> Res<usize> { match some(i).map_or(Ok(1), idx)? { n @ 1..=4 => Ok(n), _ => Err("Размер букв чека: от 1 до 4".into()) } };
        let mut r = r.borrow_mut();
        match low {
            "добавитьстроку" | "addline" => { let t = some(0).map_or(Ok(String::new()), |v| self.text(v))?; r.text(&t, side(1, Side::Left)?, bold(2)?, size(3)?) }
            "добавитьколонки" | "addcolumns" => { let (x, y) = (self.text(need(a, 0)?)?, self.text(need(a, 1)?)?); r.columns(&x, &y, bold(2)?, size(3)?) }
            "добавитьлинию" | "addrule" => r.rule(),
            "добавитьштрихкод" | "addbarcode" => {
                let own = match some(2) { Some(Value::Obj(o)) => match &**o { Obj::Struct(s) => s.borrow().iter().any(|f| matches!(&*f.low, "модуль" | "module")), _ => false }, _ => false };
                let b = self.barcode(a)?;
                r.bars(&b, own.then_some(b.module), side(3, Side::Middle)?)?
            }
            "добавитькартинку" | "addpicture" => {
                let Some(i) = (match need(a, 0)? { Value::Obj(o) => match &**o { Obj::Picture(p) => p.clone(), _ => return Err("Нужна картинка".into()) }, _ => return Err("Нужна картинка".into()) }) else { return Ok(Some(Value::Undefined)) };
                if i.bars().is_none() { i.rgba()?; }
                let k = (r.dots as f32 / i.width as f32).min(1.0);
                if i.height as f32 * k > LONG { return Err("Картинка слишком длинная для чека".into()) }
                let c = crate::pdf::picture(&i, i.width as f32 * k, i.height as f32 * k);
                r.dots(&c, side(1, Side::Middle)?)
            }
            "добавитьтабличныйдокумент" | "addspreadsheet" => { let Value::Obj(o) = need(a, 0)? else { return Err("Нужен табличный документ".into()) }; r.sheet(crate::sheet::sheet(o).ok_or("Нужен табличный документ")?)? }
            "отрезать" | "cut" => r.cut(),
            "открытьящик" | "opendrawer" => { let n = some(0).map_or(Ok(1), idx)?; if !(1..=2).contains(&n) { return Err("Номер денежного ящика: 1 или 2".into()) } r.drawer(n as u8) }
            "отправить" | "send" => r.send()?,
            "очистить" | "clear" => r.begin(),
            "получитьдвоичныеданные" | "getbinarydata" => return Ok(Some(Value::obj(Obj::Bytes(Rc::new(r.out.clone()))))),
            _ => return Ok(None),
        }
        Ok(Some(Value::Undefined))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_line_is_broken_at_a_space() {
        assert_eq!(fold("Чай чёрный листовой", 11), ["Чай чёрный", "листовой"]);
        assert_eq!(fold("абвгдежз ик", 3), ["абв", "где", "жз", "ик"]);
        assert_eq!(fold("", 5), [""]);
        assert_eq!(fold("а  б", 5), ["а  б"]);
    }
    #[test]
    fn columns_stand_at_both_sides() {
        let mut r = Receipt::new("x", 9600, 384, Some((Code::Oem, 17)));
        r.out.clear();
        r.columns("Чай", "12\u{a0}000", true, 2);
        let mut want = vec![0x1B, b'a', 0, 0x1B, b'E', 1, 0x1D, b'!', 0x11];
        want.extend(encode("Чай       12 000\n", Code::Oem));
        assert_eq!(r.out, want);
        r.out.clear();
        r.columns("Очень длинное название товара 1", "12 000", false, 1);
        assert!(decode(&r.out, Code::Oem).ends_with("\u{1b}a\u{2}\u{1b}E\0\u{1d}!\012 000\n"), "{:?}", decode(&r.out, Code::Oem));
    }
    #[test]
    fn letters_the_printer_lacks_are_drawn() {
        let mut r = Receipt::new("x", 9600, 576, Some((Code::Oem, 17)));
        assert!(r.bytes("Ўзбек ў").is_some() && r.bytes("Қаҳва").is_none() && r.bytes(&plain("oʻzbekcha «choy» 12\u{a0}000")).is_some());
        r.out.clear();
        r.text("Қаҳва", Side::Middle, false, 1);
        // 72 bytes by 30 rows, white at the edges, black in the middle
        assert_eq!((&r.out[3..11], r.out.len()), (&[0x1D, b'v', b'0', 0, 72, 0, 30, 0][..], 11 + 72 * 30));
        let rows: Vec<&[u8]> = r.out[11..].chunks(72).collect();
        assert!(rows.iter().all(|r| r[..20].iter().chain(&r[52..]).all(|b| *b == 0)) && rows.iter().any(|r| r[34..38].iter().any(|b| *b != 0)));
        let ink: u32 = r.out[11..].iter().map(|b| b.count_ones()).sum();
        assert!((200..900).contains(&ink), "{ink}");
        // the same in the other table of the printer
        let r = Receipt::new("x", 9600, 576, Some((Code::Ansi, 46)));
        assert_eq!((&r.out[..], r.bytes("Ї").unwrap()), (&[0x1B, b'@', 0x1B, b't', 46][..], vec![0xAF]));
    }
    #[test]
    fn a_rule_goes_from_edge_to_edge() {
        let mut r = Receipt::new("x", 9600, 384, None);
        r.out.clear();
        r.rule();
        let row = &r.out[11 + 48 * 15..][..48];
        assert_eq!((row[0], row[47]), (0xFF, 0xF0), "the first dash begins at the edge and the last one ends near the other");
        assert!(row.windows(2).all(|pair| pair != [0, 0]), "there are no holes");
    }
    #[test]
    fn a_picture_goes_in_bands() {
        let mut r = Receipt::new("x", 9600, 384, None);
        r.out.clear();
        // a black point at the top left and one in the second band
        let mut c = Canvas { width: 10, height: 300, pixels: vec![255; 9000] };
        c.pixels[..3].fill(0);
        c.pixels[(256 * 10 + 9) * 3..][..3].fill(0);
        r.dots(&c, Side::Right);
        let (a, b) = r.out.split_at(11 + 48 * 256);
        assert_eq!((&a[3..11], a[11 + 46], &b[3..11], b[11 + 47], b.len()), (&[0x1D, b'v', b'0', 0, 48, 0, 0, 1][..], 0x02, &[0x1D, b'v', b'0', 0, 48, 0, 44, 0][..], 0x01, 11 + 48 * 44));
        assert_eq!(r.out.iter().skip(11).filter(|b| **b == 0x02 || **b == 0x01).count(), 2);
    }
}
