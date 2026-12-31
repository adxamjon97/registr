//! `ПринтерЭтикеток`: labels on a printer that understands TSPL, ZPL or EPL. A label is drawn by us and goes as dots, so any letters come out the same on every printer.
use crate::barcode::Code as Bars;
use crate::devices::{self, Devices, LabelPrinter, Language, Place};
use crate::face::face;
use crate::interp::{Interp, Res, idx, truth};
use crate::jobs::{given, need};
use crate::objects::Obj;
use crate::raster::Canvas;
use crate::value::Value;
use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

type R<T> = Result<T, String>;
/// Letters are as big as on a receipt, and so is a line. In dots of a printer with 203 in an inch.
const SIZE: f32 = 22.0;
const LINE: f32 = 28.0;
/// Millimetres that stay white at the edges: printers cannot print there or cut it off.
const EDGE: f32 = 1.5;
/// Darker than this is black.
const DARK: u32 = 160;
const MOST_COPIES: usize = 10_000;

/// `rows`: rows of dots from the top, one byte for eight of them; 1 is black.
pub struct Label { set: LabelPrinter, wide: usize, high: usize, dots: Vec<u8>, /** The first free row. */ below: usize, is_too_long: bool }

impl Label {
    fn new(set: LabelPrinter) -> Label {
        let dots = |millimetres: u32| (millimetres as f32 / 25.4 * set.dots as f32).round() as usize;
        // a row is whole bytes: a printer takes nothing else
        let (wide, high) = (dots(set.width) / 8 * 8, dots(set.height));
        let mut label = Label { set, wide, high, dots: vec![], below: 0, is_too_long: false };
        label.begin();
        label
    }
    fn begin(&mut self) { (self.dots, self.below, self.is_too_long) = (vec![0; self.wide / 8 * self.high], self.edge(), false) }
    fn edge(&self) -> usize { (EDGE / 25.4 * self.set.dots as f32).round() as usize }
    /// Sizes are said for 203 dots in an inch.
    fn scale(&self) -> f32 { self.set.dots as f32 / 203.0 }
    fn free(&self) -> usize { self.wide - 2 * self.edge() }

    fn put(&mut self, canvas: &Canvas) {
        let width = canvas.width.min(self.free());
        let left = (self.wide - width) / 2;
        let row = self.wide / 8;
        for y in 0..canvas.height {
            let at = self.below + y;
            if at >= self.high { break }
            for x in 0..width {
                let pixel = &canvas.pixels[(y * canvas.width + x) * 3..][..3];
                let light = (u32::from(pixel[0]) * 299 + u32::from(pixel[1]) * 587 + u32::from(pixel[2]) * 114) / 1000;
                if light < DARK { self.dots[at * row + (left + x) / 8] |= 0x80 >> ((left + x) % 8) }
            }
        }
        self.below += canvas.height;
        self.is_too_long |= self.below > self.high;
    }

    /// Lines in the middle; a long one goes on below.
    fn text(&mut self, words: &str, is_bold: bool, size: usize) {
        let (wide, letters, line) = (self.free() as f32, SIZE * size as f32 * self.scale(), LINE * size as f32 * self.scale());
        for part in words.split('\n') {
            let rows = face(is_bold).lines(if part.is_empty() { " " } else { part }, Some(wide / letters));
            let placed: Vec<_> = rows.iter().enumerate().map(|(at, row)| (((wide - row.width * letters) / 2.0).max(0.0), line * at as f32 + line * 0.78, row.text.as_str())).collect();
            let canvas = crate::pdf::texts(wide, line * rows.len() as f32, &placed, letters, is_bold);
            self.put(&canvas);
        }
    }

    /// `module`: dots of the thinnest bar; else the biggest one that fits, but no more than a scanner needs.
    fn bars(&mut self, code: &Bars, module: Option<usize>) -> R<()> {
        let drawing = code.draw()?;
        let room = self.high.saturating_sub(self.below + self.edge()) as f32;
        let most = (self.free() as f32 / drawing.wide).min(room / drawing.high) as usize;
        let usual = if code.kind.flat() { 6.0 } else { 3.0 } * self.scale();
        let module = module.unwrap_or(usual.round() as usize).min(most);
        if module == 0 { return Err(t!("Штрихкод не помещается на этикетку").into()) }
        self.put(&crate::pdf::code(&drawing, module as f32));
        Ok(())
    }

    /// The commands of the printer for so many labels.
    fn commands(&self, copies: usize) -> R<Vec<u8>> {
        if self.is_too_long { return Err(t!("Содержимое выше этикетки: уменьшите текст или выберите этикетку больше").into()) }
        let (row, high) = (self.wide / 8, self.high);
        let LabelPrinter { width, height, gap, dots, .. } = self.set;
        let light = || self.dots.iter().map(|byte| !byte);
        Ok(match self.set.language {
            Language::Tspl => {
                let mut out = format!("SIZE {width} mm,{height} mm\r\nGAP {gap} mm,0 mm\r\nDIRECTION 1\r\nCLS\r\nBITMAP 0,0,{row},{high},0,").into_bytes();
                out.extend(light());
                out.extend(format!("\r\nPRINT 1,{copies}\r\n").into_bytes());
                out
            }
            Language::Zpl => {
                let mut out = format!("^XA^PW{wide}^LL{high}^LH0,0^FO0,0^GFA,{total},{total},{row},", wide = self.wide, total = self.dots.len());
                self.dots.iter().for_each(|byte| { let _ = write!(out, "{byte:02X}"); });
                let _ = write!(out, "^FS^PQ{copies}^XZ\r\n");
                out.into_bytes()
            }
            Language::Epl => {
                let between = (gap as f32 / 25.4 * dots as f32).round() as usize;
                let mut out = format!("\r\nN\r\nq{wide}\r\nQ{high},{between}\r\nGW0,0,{row},{high},", wide = self.wide).into_bytes();
                out.extend(light());
                out.extend(format!("\r\nP{copies}\r\n").into_bytes());
                out
            }
        })
    }

    fn send(&mut self, copies: usize) -> R<()> {
        devices::deliver(&self.set.place.target(), self.set.place.speed, &self.commands(copies)?)?;
        self.begin();
        Ok(())
    }
}

/// A label that shows whether the size and the language are right.
fn sample(set: &LabelPrinter) -> R<Label> {
    let mut label = Label::new(set.clone());
    let is_small = set.height < 30;
    if !is_small { label.text("Registr", true, 1) }
    label.text(if is_small { "Registr" } else { "Чай чёрный, Şakar, Қаҳва" }, false, 1);
    label.bars(&Bars { high: if is_small { 30 } else { 50 }, ..Bars::new(crate::barcode::Kind::Ean13, "4780012345677") }, None)?;
    Ok(label)
}
impl LabelPrinter {
    /// # Errors
    /// Why the printer did not take it.
    pub fn try_out(&self) -> R<()> { sample(self)?.send(1) }
}

impl Interp {
    /// Nothing: the printer that is set up here. Else the address, the language, the width and the height, the gap in millimetres.
    pub(crate) fn label_new(&self, given_values: &[Value]) -> Res<Obj> {
        let some = |at: usize| given(given_values, at).filter(|value| !matches!(value, Value::Undefined));
        let set = if let Some(address) = some(0) {
            let word = some(1).map_or(Ok("TSPL".into()), |value| self.text(value))?;
            let language = Language::ALL.iter().copied().find(|one| one.word() == word.trim().to_lowercase()).ok_or_else(|| t!("Язык принтера этикеток «{word}» неизвестен. Есть: TSPL, ZPL, EPL", word))?;
            let size = |at: usize, usual: usize, most: usize| -> Res<u32> {
                let value = some(at).map_or(Ok(usual), idx)?;
                if value > most || (value == 0 && usual > 5) { return Err(t!("Размер этикетки в миллиметрах: до {most}", most).into()) }
                Ok(value as u32)
            };
            LabelPrinter { place: Place { address: self.text(address)?.trim().into(), ..Place::default() }, language, width: size(2, 58, 200)?, height: size(3, 40, 400)?, gap: size(4, 2, 30)?, dots: 203 }
        } else {
            Devices::here().label.ok_or_else(|| t!("Принтер этикеток не настроен: откройте «Настройки», «Устройства»").to_string())?
        };
        Ok(Obj::Label(Box::new(RefCell::new(Label::new(set)))))
    }

    pub(crate) fn label_call(&self, label: &RefCell<Label>, low: &str, given_values: &[Value]) -> Res<Option<Value>> {
        let some = |at: usize| given(given_values, at).filter(|value| !matches!(value, Value::Undefined));
        let copies = || -> Res<usize> { match some(0).map_or(Ok(1), idx)? { count @ 1..=MOST_COPIES => Ok(count), _ => Err(t!("Копий этикетки: от 1 до {most}", most = MOST_COPIES).into()) } };
        let mut label = label.borrow_mut();
        match low {
            "добавитьстроку" | "addline" => {
                let words = some(0).map_or(Ok(String::new()), |value| self.text(value))?;
                let size = match some(2).map_or(Ok(1), idx)? { size @ 1..=4 => size, _ => return Err(t!("Размер букв: от 1 до 4").into()) };
                label.text(&words, some(1).map_or(Ok(false), truth)?, size);
            }
            "добавитьштрихкод" | "addbarcode" => {
                let has_module = matches!(some(2), Some(Value::Obj(object)) if matches!(&**object, Obj::Struct(fields) if fields.borrow().iter().any(|field| matches!(&*field.low, "модуль" | "module"))));
                let code = self.barcode(given_values)?;
                label.bars(&code, has_module.then_some(code.module))?;
            }
            "добавитьтабличныйдокумент" | "addspreadsheet" => {
                let Value::Obj(object) = need(given_values, 0)? else { return Err("Нужен табличный документ".into()) };
                let sheet = crate::sheet::sheet(object).ok_or("Нужен табличный документ")?;
                let (free, room) = (label.free() as f32, label.high as f32 * 4.0);
                label.put(&crate::pdf::tape(sheet, free, room)?);
            }
            "отправить" | "send" => label.send(copies()?)?,
            "очистить" | "clear" => label.begin(),
            "получитьдвоичныеданные" | "getbinarydata" => return Ok(Some(Value::obj(Obj::Bytes(Rc::new(label.commands(copies()?)?))))),
            _ => return Ok(None),
        }
        Ok(Some(Value::Undefined))
    }
}

#[cfg(test)]
#[path = "label_tests.rs"]
mod tests;
