//! `ДокументPDF`: a file of PDF that somebody else has made. It is read, looked through page by page, turned into pictures, stamped and written, with a password as well. A document of an office is read through `office.rs`.
//! `hayro` draws the pages, `lopdf` changes the file; both are in Rust. A file comes from strangers: whatever goes wrong in it is an error of the module and not of the program.
use crate::extra::{value, Extra, List};
use crate::interp::{idx, num, Interp, Res};
use crate::jobs::need;
use crate::objects::Obj;
use crate::picture::{Image, Kind};
use crate::value::Value;
use crate::wire::{choice, said, thing, Thing};
use hayro::hayro_syntax::{page::Rotation, LoadPdfError, Pdf};
use lopdf::{dictionary, Dictionary, Document, LoadOptions, Object, ObjectId, Stream};
use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
use std::any::Any;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

type R<T> = Result<T, String>;
/// Points of PDF in a millimetre.
const POINTS: f64 = 72.0 / 25.4;
const DOTS: f64 = 150.0;
/// Pixels of the biggest picture of a page.
const MOST: f64 = 60e6;
const FILES: &str = "ТипФайлаДокументаPDF";

/// Calls a library with what a stranger has written.
fn careful<T>(work: impl FnOnce() -> R<T>) -> R<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| Err(t!("Документ PDF повреждён").into()))
}
fn broken(why: impl std::fmt::Display) -> String { t!("Документ PDF повреждён: {why}", why) }

/// A page as the file has it: `left, bottom, right, top` of what is shown, in points, and how it is turned.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sheet { shown: [f64; 4], whole: [f64; 4], turn: i32 }
impl Sheet {
    /// The place in the page of a point that is so far from the left top corner of what a person sees.
    fn at(&self, across: f64, down: f64, turn: i32) -> (f64, f64) {
        let [left, bottom, right, top] = self.shown;
        match turn {
            90 => (left + down, bottom + across),
            180 => (right - across, bottom + down),
            270 => (right - down, top - across),
            _ => (left + across, top - down),
        }
    }
}

/// The bytes of a file with everything that is read of it.
pub struct Paper { pdf: Pdf, bytes: Arc<Vec<u8>>, password: String, sheets: Vec<Sheet> }
/// Why a file cannot be looked at.
#[derive(Clone, Debug, PartialEq)]
pub enum Fault { /** It waits for a password. */ Locked, /** The password is another one. */ Denied, /** Nothing here reads documents of offices. */ Office, Other(String) }
/// Dots of a page with their size: red, green, blue.
pub struct Dots { pub width: usize, pub height: usize, pub colours: Vec<u8> }
impl Paper {
    /// Any file a person wants to look at: PDF, or a document of an office.
    pub fn open(bytes: Vec<u8>, password: &str) -> Result<Self, Fault> {
        let bytes = match crate::office::kind(&bytes) {
            Some(_) if !crate::office::here() => return Err(Fault::Office),
            Some(end) => crate::office::pdf(&bytes, end).map_err(Fault::Other)?,
            None => bytes,
        };
        let locked = Pdf::new_with_password(bytes.clone(), password).is_err_and(|why| matches!(why, LoadPdfError::Decryption(_)));
        if locked { return Err(if password.is_empty() { Fault::Locked } else { Fault::Denied }) }
        Self::read(Arc::new(bytes), password).map_err(Fault::Other)
    }
    #[must_use]
    pub fn count(&self) -> usize { self.sheets.len() }
    /// Width and height of a page as a person sees it, in points.
    #[must_use]
    pub fn size(&self, page: usize) -> (f64, f64) {
        let Sheet { shown: [left, bottom, right, top], turn, .. } = self.sheets[page];
        let (width, height) = (right - left, top - bottom);
        if turn % 180 == 0 { (width, height) } else { (height, width) }
    }
    /// The file as it is, under its password.
    #[must_use]
    pub fn bytes(&self) -> &[u8] { &self.bytes }
    /// The same without a password: the service of printing cannot ask for it.
    pub fn plain(&self) -> R<Vec<u8>> { self.sealed("") }
    fn read(bytes: Arc<Vec<u8>>, password: &str) -> R<Self> {
        careful(|| {
            let pdf = Pdf::new_with_password(bytes.to_vec(), password).map_err(|why| match why {
                LoadPdfError::Decryption(_) if password.is_empty() => t!("Документ PDF защищён: нужен пароль").to_string(),
                LoadPdfError::Decryption(_) => t!("Неверный пароль документа PDF").to_string(),
                LoadPdfError::Invalid => t!("Это не документ PDF, или он повреждён").to_string(),
            })?;
            let sheets = pdf.pages().iter().map(|page| {
                let [shown, whole] = [page.intersected_crop_box(), page.media_box()].map(|rect| [rect.x0, rect.y0, rect.x1, rect.y1]);
                let turn = match page.rotation() { Rotation::None => 0, Rotation::Horizontal => 90, Rotation::Flipped => 180, Rotation::FlippedHorizontal => 270 };
                Sheet { shown, whole, turn }
            }).collect();
            Ok(Self { pdf, bytes, password: password.into(), sheets })
        })
    }
    /// A page as a picture.
    fn draw(&self, page: usize, dots: f64) -> R<Image> {
        let Dots { width, height, colours } = self.dots(page, dots)?;
        Image::new(crate::picture::to_png(width, height, &colours))
    }
    /// The same without a file of a picture; `dots`: in an inch.
    pub fn dots(&self, page: usize, dots: f64) -> R<Dots> {
        use hayro::{hayro_interpret::InterpreterSettings, render, vello_cpu::color::palette::css::WHITE, PixmapSettings, RenderCache, RenderSettings};
        careful(|| {
            let page = self.pdf.pages().get(page).ok_or_else(|| broken(page + 1))?;
            let (wide, high) = page.render_dimensions();
            let scale = dots / 72.0;
            let (width, height) = (f64::from(wide) * scale, f64::from(high) * scale);
            if width * height > MOST || width.max(height) > 30_000.0 { return Err(t!("Страница PDF слишком велика для картинки: задайте меньше точек на дюйм").into()) }
            let size = PixmapSettings { x_scale: scale as f32, y_scale: scale as f32, bg_color: WHITE };
            let pixels = render(page, &RenderCache::new(), &InterpreterSettings::default(), &RenderSettings::default(), &size);
            let colours: Vec<u8> = pixels.data_as_u8_slice().chunks_exact(4).flat_map(|dot| [dot[0], dot[1], dot[2]]).collect();
            Ok(Dots { width: pixels.width().into(), height: pixels.height().into(), colours })
        })
    }
    /// The file to be changed, without its password.
    fn changed(&self) -> R<Document> {
        let options = if self.password.is_empty() { LoadOptions::default() } else { LoadOptions::with_password(&self.password) };
        let mut file = Document::load_mem_with_options(&self.bytes, options).map_err(broken)?;
        if file.is_encrypted() { file.decrypt(&self.password).map_err(broken)? }
        Ok(file)
    }
    /// The same file under another password; an empty one: without any.
    pub fn sealed(&self, password: &str) -> R<Vec<u8>> {
        if password == self.password { return Ok(self.bytes.to_vec()) }
        careful(|| {
            let mut file = self.changed()?;
            if !password.is_empty() { seal(&mut file, password)? }
            saved(file)
        })
    }
    /// Puts a picture on a page: `place` is left, top, width, height in points of what a person sees.
    fn stamp(&self, page: usize, image: &Image, place: [f64; 4], turned: bool) -> R<Vec<u8>> {
        careful(|| {
            let sheet = self.sheets[page];
            let mut file = self.changed()?;
            let id = *file.get_pages().get(&(page as u32 + 1)).ok_or_else(|| broken(page + 1))?;

            let picture = embed(&mut file, image)?;
            let name = format!("Rg{}", picture.0);
            file.add_xobject(id, name.as_bytes(), picture).map_err(broken)?;

            let [left, top, width, height] = place;
            let corner = |across: f64, down: f64| sheet.at(left + across, top + down, if turned { sheet.turn } else { 0 });
            let (zero, right, up) = (corner(0.0, height), corner(width, height), corner(0.0, 0.0));
            let matrix = [right.0 - zero.0, right.1 - zero.1, up.0 - zero.0, up.1 - zero.1, zero.0, zero.1].map(|number| format!("{number:.4}")).join(" ");
            // what the page has done to its colours and places must not reach the stamp
            let before = file.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
            wrap(&mut file, id, before)?;
            file.add_page_contents(id, format!("\nQ\nq\n{matrix} cm\n/{name} Do\nQ\n").into_bytes()).map_err(broken)?;
            // whoever knew the password has changed the file; it stays under it
            if !self.password.is_empty() { seal(&mut file, &self.password)? }
            saved(file)
        })
    }
}
/// Puts a stream before everything a page draws.
fn wrap(file: &mut Document, page: ObjectId, before: ObjectId) -> R<()> {
    let own = file.get_page_contents(page);
    let all: Vec<Object> = [before].into_iter().chain(own).map(Object::Reference).collect();
    file.get_dictionary_mut(page).map_err(broken)?.set("Contents", all);
    Ok(())
}
/// AES-256, as PDF 2.0 has it.
fn seal(file: &mut Document, password: &str) -> R<()> {
    use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
    use lopdf::{EncryptionState, EncryptionVersion, Permissions};
    let mut key = [0u8; 32];
    crate::db::random(&mut key).map_err(|why| why.to_string())?;
    let filter: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    // the standard wants a name of the file in two parts
    if !file.trailer.has(b"ID") {
        let mut name = vec![0u8; 16];
        crate::db::random(&mut name).map_err(|why| why.to_string())?;
        let name = Object::string_literal(name);
        file.trailer.set("ID", vec![name.clone(), name]);
    }
    let version = EncryptionVersion::V5 {
        encrypt_metadata: true, crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), filter)]), file_encryption_key: &key, stream_filter: b"StdCF".to_vec(), string_filter: b"StdCF".to_vec(),
        owner_password: password, user_password: password, permissions: Permissions::all(),
    };
    let state = EncryptionState::try_from(version).map_err(broken)?;
    file.encrypt(&state).map_err(broken)
}
fn saved(mut file: Document) -> R<Vec<u8>> {
    let mut out = vec![];
    file.save_to(&mut out).map_err(broken)?;
    Ok(out)
}
/// A picture as an object of the file: a JPEG as it is, the rest as colours with what can be seen through beside them.
fn embed(file: &mut Document, image: &Image) -> R<ObjectId> {
    let head = |space: &str, filter: &str| dictionary! {
        "Type" => "XObject", "Subtype" => "Image", "Width" => i64::from(image.width), "Height" => i64::from(image.height),
        "ColorSpace" => space, "BitsPerComponent" => 8, "Filter" => filter,
    };
    let components = image.components();
    if image.kind == Kind::Jpeg && matches!(components, 1 | 3) {
        return Ok(file.add_object(Stream::new(head(if components == 1 { "DeviceGray" } else { "DeviceRGB" }, "DCTDecode"), image.bytes.clone()).with_compression(false)))
    }
    let dots = image.rgba()?;
    let colours: Vec<u8> = dots.chunks_exact(4).flat_map(|dot| [dot[0], dot[1], dot[2]]).collect();
    let mut dictionary = head("DeviceRGB", "FlateDecode");
    if dots.chunks_exact(4).any(|dot| dot[3] < 255) {
        let clear: Vec<u8> = dots.chunks_exact(4).map(|dot| dot[3]).collect();
        let mask = file.add_object(Stream::new(head("DeviceGray", "FlateDecode"), crate::zlib::deflate(&clear)).with_compression(false));
        dictionary.set("SMask", mask);
    }
    Ok(file.add_object(Stream::new(dictionary, crate::zlib::deflate(&colours)).with_compression(false)))
}

/// `ДокументPDF`
struct Book(RefCell<Option<Arc<Paper>>>);
/// `СтраницаPDF`; its number from zero.
struct Leaf { paper: Arc<Paper>, page: usize }

fn millimetres(points: f64) -> Value { Value::Num(rust_decimal::Decimal::from_f64(points / POINTS).unwrap_or_default().round_dp(2).normalize()) }
fn number(value: &Value) -> Res<f64> { Ok(num(value)?.to_f64().unwrap_or_default()) }

/// What a value `ДокументPDF` has read.
#[must_use]
pub fn paper_of(object: &Rc<Obj>) -> Option<Arc<Paper>> {
    crate::extra::of_obj::<Book>(object)?.0.borrow().clone()
}

impl Book {
    /// `Показать(Заголовок, ИмяФайла)`, `Напечатать`: a window does it.
    fn show(&self, who: &Interp, args: &[Value], print: bool) -> Res<Value> {
        let paper = self.paper()?;
        let text = |place: usize| said(args, place).filter(|_| !print).map_or(Ok(String::new()), |value| who.text(value));
        let (title, file) = (text(0)?, text(1)?);
        who.asks.borrow_mut().push(crate::form::Ask::Paper { paper, title, file, print });
        Ok(Value::Undefined)
    }
    fn paper(&self) -> Res<Arc<Paper>> { self.0.borrow().clone().ok_or_else(|| t!("ДокументPDF: сначала прочитайте документ").to_string().into()) }
    fn read(&self, who: &Interp, args: &[Value]) -> Res<Value> {
        let (stream, own) = who.source(need(args, 0)?)?;
        // whoever has just written the stream stands at its end
        stream.seek(0)?;
        let bytes = stream.take(stream.size()? as usize)?;
        if own { stream.close(); }
        let password = said(args, 1).map_or(Ok(String::new()), |value| who.text(value))?;
        let bytes = match crate::office::kind(&bytes) { Some(end) => crate::office::pdf(&bytes, end)?, None => bytes };
        *self.0.borrow_mut() = Some(Arc::new(Paper::read(Arc::new(bytes), &password)?));
        Ok(Value::Undefined)
    }
    fn write(&self, who: &Interp, args: &[Value]) -> Res<Value> {
        let password = said(args, 1).map_or(Ok(String::new()), |value| who.text(value))?;
        if let Some(kind) = choice(said(args, 2), FILES)?.filter(|kind| *kind != "PDF") { return Err(t!("ДокументPDF: запись в формате {kind} пока не поддерживается", kind).into()) }
        let bytes = self.paper()?.sealed(&password)?;
        match thing(need(args, 0)?) {
            Some(Thing::Stream(stream)) => { stream.resize(0)?; stream.seek(0)?; stream.write(&bytes)?; }
            _ => { let stream = crate::raw::Stream::create(&who.text(&args[0])?)?; stream.write(&bytes)?; stream.close(); }
        }
        Ok(Value::Undefined)
    }
    fn stamp(&self, who: &Interp, args: &[Value]) -> Res<Value> {
        let paper = self.paper()?;
        let about = need(args, 0)?;
        let field = |name: &str| who.get(about, name);
        let page = idx(&field("номерстраницы")?)?;
        if page == 0 || page > paper.sheets.len() { return Err(t!("ДокументPDF: нет страницы {page}, их всего {all}", page, all = paper.sheets.len()).into()) }
        let object = field("объект")?;
        let sheet = if let Value::Obj(inner) = &object { matches!(&**inner, Obj::Sheet(_)).then(|| inner.clone()) } else { None };
        let image = match sheet.as_deref() {
            Some(Obj::Sheet(sheet)) => { let canvas = crate::pdf::canvas(sheet, None)?; Rc::new(Image::new(crate::picture::to_png(canvas.width, canvas.height, &canvas.pixels))?) }
            _ => crate::sheet::picture_of(who, &object)?.ok_or_else(|| t!("ДокументPDF: в описании не указан Объект").to_string())?,
        };

        // a size that is not given comes from the other one, and both from the picture
        let [left, top, width, height] = [number(&field("лево")?)?, number(&field("верх")?)?, number(&field("ширина")?)?, number(&field("высота")?)?];
        let shape = f64::from(image.width) / f64::from(image.height);
        let (width, height) = match (width > 0.0, height > 0.0) {
            (true, true) => (width, height),
            (true, false) => (width, width / shape),
            (false, true) => (height * shape, height),
            (false, false) => (f64::from(image.width) * 25.4 / 96.0, f64::from(image.height) * 25.4 / 96.0),
        };
        let turned = said(args, 1).is_none_or(|value| matches!(value, Value::Bool(true)));
        let bytes = paper.stamp(page - 1, &image, [left, top, width, height].map(|side| side * POINTS), turned)?;
        *self.0.borrow_mut() = Some(Arc::new(Paper::read(Arc::new(bytes), &paper.password)?));
        Ok(Value::Undefined)
    }
}
impl Extra for Book {
    fn kind(&self) -> &'static str { "ДокументPDF" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        Ok(Some(match low {
            "страницы" | "pages" => {
                let pages = self.0.borrow().as_ref().map_or(vec![], |paper| (0..paper.sheets.len()).map(|page| value(Leaf { paper: paper.clone(), page })).collect());
                value(List("КоллекцияСтраницPDF", pages))
            }
            "типфайла" | "filetype" => Value::Sys(FILES.into(), "PDF".into()),
            _ => return Ok(None),
        }))
    }
    fn call(&self, who: &Interp, _: &Rc<Obj>, low: &str, args: &mut [Value]) -> Res<Option<Value>> {
        let (name, later) = low.strip_suffix("асинх").or_else(|| low.strip_suffix("async")).map_or((low, false), |name| (name, true));
        let done = match name {
            "прочитать" | "read" => self.read(who, args),
            "записать" | "write" => self.write(who, args),
            "добавитьотображаемыйобъект" | "addrepresentationobject" => self.stamp(who, args),
            "показать" | "show" if !later => self.show(who, args, false),
            "напечатать" | "print" if !later => self.show(who, args, true),
            "количествостраниц" | "pagecount" if !later => Ok(Value::int(self.0.borrow().as_ref().map_or(0, |paper| paper.sheets.len()) as i64)),
            _ => return Ok(None),
        };
        if later { Ok(Some(crate::wait::Promise::done(done))) } else { done.map(Some) }
    }
}
impl Extra for Leaf {
    fn kind(&self) -> &'static str { "СтраницаPDF" }
    fn any(&self) -> &dyn Any { self }
    fn get(&self, _: &Interp, _: &Rc<Obj>, low: &str) -> Res<Option<Value>> {
        let sheet = self.paper.sheets[self.page];
        let ([left, bottom, right, top], whole) = (sheet.shown, sheet.whole);
        Ok(Some(match low {
            "номер" | "number" => Value::int(self.page as i64 + 1),
            "ширина" | "width" => millimetres(right - left),
            "высота" | "height" => millimetres(top - bottom),
            "ориентация" | "orientation" => Value::int(sheet.turn.into()),
            "полеслева" | "leftmargin" => millimetres(left - whole[0]),
            "полеснизу" | "bottommargin" => millimetres(bottom - whole[1]),
            "полесправа" | "rightmargin" => millimetres(whole[2] - right),
            "полесверху" | "topmargin" => millimetres(whole[3] - top),
            _ => return Ok(None),
        }))
    }
    fn call(&self, _: &Interp, _: &Rc<Obj>, low: &str, args: &mut [Value]) -> Res<Option<Value>> {
        if low != "получитькартинку" { return Ok(None) }
        let dots = said(args, 0).map_or(Ok(DOTS), number)?;
        if !(1.0..=1200.0).contains(&dots) { return Err(t!("ПолучитьКартинку: точек на дюйм должно быть от 1 до 1200").to_string().into()) }
        Ok(Some(Value::obj(Obj::Picture(Some(Rc::new(self.paper.draw(self.page, dots)?))))))
    }
}
/// `Новый ДокументPDF`
pub(crate) fn new(_: &Interp, low: &str, _: &[Value]) -> Res<Option<Value>> { Ok(matches!(low, "документpdf" | "pdfdocument").then(|| value(Book(RefCell::default())))) }
