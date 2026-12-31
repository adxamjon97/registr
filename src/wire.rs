//! Things of bytes, archives and nets in one place: their names in both languages, their properties, and which file does what of them.
//! Most of them are only properties with methods beside: a `Bag`. The work itself is in `raw.rs`, `hash.rs`, `zip.rs`, `http_client.rs`, `service.rs`, `mail.rs`.
use crate::interp::{Exc, Interp, Res};
use crate::jobs::given;
use crate::objects::Obj;
use crate::value::Value;
use crate::{hash, http_client, raw, zip};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::OnceLock;

pub enum Thing {
    Bag(Bag),
    /// What answers for itself: `extra.rs`.
    Extra(Box<dyn crate::extra::Extra>),
    /// `БуферДвоичныхДанных`, `ПотокВПамяти` and `ФайловыйПоток`, `ФайловыеПотоки`
    Buffer(raw::Buffer), Stream(Rc<raw::Stream>), Files,
    /// `ЧтениеДанных`, `ЗаписьДанных`, `РезультатЧтенияДанных`
    Reader(raw::Reader), Writer(raw::Writer), Piece(Rc<Vec<u8>>, bool),
    Hash(hash::Hasher),
    /// `ЧтениеZipФайла`, its `Элементы` and one of them, `ЗаписьZipФайла`
    Unzip(RefCell<zip::Unzip>), Entries(Rc<Obj>), Entry(Rc<zip::Entry>), Zip(RefCell<zip::Zip>),
}
/// A thing that is known by its properties. `body`: of a message; `link`: what a connection has open.
pub struct Bag { pub shape: &'static Shape, pub values: RefCell<Vec<Value>>, pub body: RefCell<Body>, pub link: RefCell<Option<crate::http::Link>>, /** Of `ИнтернетПочта`: the box it reads. */ pub mail: RefCell<crate::mailin::Held>, /** The items of a collection. */ pub items: RefCell<Vec<Rc<Obj>>> }
#[derive(Default, Clone)]
pub enum Body { #[default] None, Bytes(Rc<Vec<u8>>), File(String), /** A module writes it piece by piece. */ Stream(Rc<raw::Stream>) }
/// `fixed`: a module only reads it.
pub struct Prop { pub ru: &'static str, low: String, en: String, fixed: bool }
pub struct Shape { pub ru: &'static str, low: String, en: String, props: Vec<Prop> }

/// The Russian name, the English one, properties; `*` before those that only the platform changes. A name without the English one is written alike.
const SHAPES: &[(&str, &str, &str)] = &[
    ("HTTPСоединение", "HTTPConnection", "*Сервер|Host *Порт|Port *Пользователь|User *Пароль|Password *Прокси|Proxy *Таймаут|Timeout *ЗащищенноеСоединение|SecureConnection *ИспользоватьАутентификациюОС|UseOSAuthentication"),
    ("HTTPЗапрос", "HTTPRequest", "АдресРесурса|ResourceAddress Заголовки|Headers"),
    ("HTTPОтвет", "HTTPResponse", "*КодСостояния|StatusCode *Заголовки|Headers"),
    ("ИнтернетПрокси", "InternetProxy", "Пользователь|User Пароль|Password НеИспользоватьПроксиДляЛокальныхАдресов|BypassProxyOnLocal НеИспользоватьПроксиДляАдресов|BypassProxyOnAddresses *Адреса|Addresses *Системный|System"),
    ("ЗащищенноеСоединениеOpenSSL", "OpenSSLSecureConnection", "*СертификатКлиента|ClientCertificate *СертификатыУдостоверяющихЦентров|CertificationAuthorityCertificates"),
    ("СертификатКлиентаФайл", "FileClientCertificate", "*ИмяФайла|FileName *Пароль|Password"),
    ("СертификатКлиентаWindows", "WindowsClientCertificate", "*СпособВыбора|SelectMethod"),
    ("СертификатыУдостоверяющихЦентровФайл", "FileCertificationAuthorityCertificates", "*ИмяФайла|FileName *Пароль|Password"),
    ("СертификатыУдостоверяющихЦентровОС", "OSCertificationAuthorityCertificates", ""),
    ("СертификатыУдостоверяющихЦентровWindows", "WindowsCertificationAuthorityCertificates", ""),
    ("HTTPСервисЗапрос", "HTTPServiceRequest", "*HTTPМетод|HTTPMethod *БазовыйURL|BaseURL *ОтносительныйURL|RelativeURL *Заголовки|Headers *ПараметрыURL|URLParameters *ПараметрыЗапроса|QueryOptions"),
    ("HTTPСервисОтвет", "HTTPServiceResponse", "КодСостояния|StatusCode Причина|Reason Заголовки|Headers"),
    ("СообщениеСервисаИнтеграции", "IntegrationServiceMessage", "*Идентификатор|ID КодОтправителя|SenderCode КодПолучателя|RecipientCode *Параметры|Parameters *ДатаОтправки|SendDate ДатаУстаревания|ExpirationDate"),
    ("НастройкиСервисаИнтеграции", "IntegrationServiceSettings", "АдресВнешнегоСервисаИнтеграции|ExternalIntegrationServiceAddress ИмяПользователяВнешнегоСервисаИнтеграции|ExternalIntegrationServiceUserName ПарольПользователяВнешнегоСервисаИнтеграции|ExternalIntegrationServiceUserPassword ИмяПользователя|UserName"),
    ("ИнтернетПочтовыйПрофиль", "InternetMailProfile", "АдресСервераSMTP|SMTPServerAddress ПортSMTP|SMTPPort ПользовательSMTP|SMTPUser ПарольSMTP|SMTPPassword ИспользоватьSSLSMTP|SMTPUseSSL ТолькоЗащищеннаяАутентификацияSMTP|SMTPSecureAuthenticationOnly АутентификацияSMTP|SMTPAuthentication POP3ПередSMTP|POP3BeforeSMTP Пользователь|User Пароль|Password АдресСервераPOP3|POP3ServerAddress ПортPOP3|POP3Port АутентификацияPOP3|POP3Authentication ИспользоватьSSLPOP3|POP3UseSSL ТолькоЗащищеннаяАутентификацияPOP3|POP3SecureAuthenticationOnly АдресСервераIMAP|IMAPServerAddress ПортIMAP|IMAPPort ПользовательIMAP|IMAPUser ПарольIMAP|IMAPPassword АутентификацияIMAP|IMAPAuthentication ИспользоватьSSLIMAP|IMAPUseSSL ТолькоЗащищеннаяАутентификацияIMAP|IMAPSecureAuthenticationOnly Таймаут|Timeout АутентификацияПоТокену|TokenAuthentication ТокенДоступа|AccessToken"),
    ("ИнтернетПочта", "InternetMail", "*Профиль|Profile *Сообщения|Messages ТекущийПочтовыйЯщик|CurrentMailbox *СимволРазделитель|DelimiterChar"),
    ("ИнтернетПочтовоеСообщение", "InternetMailMessage", "Тема|Subject Отправитель|From ИмяОтправителя|SenderName Организация|Organization *Получатели|To *Копии|Cc *СлепыеКопии|Bcc *ОбратныйАдрес|ReplyTo *АдресаУведомленияОПрочтении|ReadReceiptAddresses *Вложения|Attachments *Тексты|Texts Важность|Importance Кодировка|Encoding УведомитьОДоставке|RequestDeliveryReceipt УведомитьОПрочтении|RequestReadReceipt ИдентификаторСообщения|MessageID ДатаОтправления|PostingDate Категории|Categories СпособКодированияНеASCIIСимволов|NonASCIISymbolsEncodingMode *Поля|Fields *АдресаУведомленияОДоставке|DeliveryReceiptAddresses *Идентификатор|UID *Заголовок|Header *Размер|Size *ДатаПолучения|ReceivingDate *СмещениеДатыОтправления|PostingDateOffset *СтатусРазбора|ParseStatus *Частичное|Partial"),
    ("ФлагиИнтернетПочтовогоСообщения", "InternetMailMessageFlags", "Прочитанное|Seen Отвеченное|Answered Удаленное|Deleted Черновик|Draft Помеченное|Flagged Недавнее|Recent"),
    ("ИнтернетПочтовыйАдрес", "InternetMailAddress", "Адрес|Address ОтображаемоеИмя|DisplayName Кодировка|Encoding"),
    ("ИнтернетПочтовоеВложение", "InternetMailAttachment", "Имя|Name ИмяФайла|FileName Данные|Data Идентификатор|CID ТипСодержимого|ContentType Кодировка|Encoding"),
    ("ИнтернетТекстПочтовогоСообщения", "InternetMailText", "Текст|Text ТипТекста|TextType Кодировка|Encoding *Данные|Data"),
    ("ИнтернетПочтовыеАдреса", "InternetMailAddresses", ""), ("ИнтернетПочтовыеВложения", "InternetMailAttachments", ""), ("ИнтернетТекстыПочтовогоСообщения", "InternetMailTexts", ""),
];
fn shapes() -> &'static [Shape] {
    static ALL: OnceLock<Vec<Shape>> = OnceLock::new();
    ALL.get_or_init(|| SHAPES.iter().map(|(ru, en, p)| Shape { ru, low: ru.to_lowercase(), en: en.to_lowercase(), props: p.split_whitespace().map(|p| { let (p, fixed) = p.strip_prefix('*').map_or((p, false), |p| (p, true)); let (r, e) = p.split_once('|').unwrap_or((p, p)); Prop { ru: r, low: r.to_lowercase(), en: e.to_lowercase(), fixed } }).collect() }).collect())
}
fn shape(name: &str) -> Option<&'static Shape> { shapes().iter().find(|s| s.low == name || s.en == name || s.ru == name) }
impl Shape { fn at(&self, name: &str) -> Option<usize> { self.props.iter().position(|p| p.low == name || p.en == name || p.ru == name) } }
impl Bag {
    /// The rest of the properties is undefined.
    pub fn new(kind: &str, v: Vec<(&str, Value)>) -> Bag {
        let shape = shape(kind).unwrap_or(&shapes()[0]);
        let mut values = vec![Value::Undefined; shape.props.len()];
        for (n, v) in v { if let Some(k) = shape.at(n) { values[k] = v } }
        Bag { shape, values: RefCell::new(values), body: Default::default(), link: Default::default(), mail: Default::default(), items: Default::default() }
    }
    /// A property by its Russian name.
    pub fn at(&self, name: &str) -> Value { self.shape.at(name).map_or(Value::Undefined, |k| self.values.borrow()[k].clone()) }
    pub fn put(&self, name: &str, v: Value) { if let Some(k) = self.shape.at(name) { self.values.borrow_mut()[k] = v } }
    pub fn is(&self, kind: &str) -> bool { self.shape.ru == kind }
}
pub(crate) fn obj(t: Thing) -> Obj { Obj::Wire(Box::new(t)) }
pub(crate) fn bag(kind: &str, v: Vec<(&str, Value)>) -> Value { Value::obj(obj(Thing::Bag(Bag::new(kind, v)))) }
/// The bag of this kind that a value is.
pub(crate) fn as_bag<'a>(v: &'a Value, kind: &str) -> Option<&'a Bag> { match v { Value::Obj(o) => match &**o { Obj::Wire(t) => match &**t { Thing::Bag(b) if b.is(kind) => Some(b), _ => None }, _ => None }, _ => None } }
pub(crate) fn thing(v: &Value) -> Option<&Thing> { match v { Value::Obj(o) => match &**o { Obj::Wire(t) => Some(t), _ => None }, _ => None } }
pub(crate) fn bytes(b: Vec<u8>) -> Value { Value::obj(Obj::Bytes(Rc::new(b))) }
/// What is given and is not `Неопределено`.
pub(crate) fn said(a: &[Value], i: usize) -> Option<&Value> { given(a, i).filter(|v| !matches!(v, Value::Undefined)) }
/// The Russian name of a value of this enumeration.
pub(crate) fn choice<'a>(v: Option<&'a Value>, kind: &str) -> Res<Option<&'a str>> { match v { None => Ok(None), Some(Value::Sys(k, x)) if &**k == kind => Ok(Some(x)), _ => Err(Exc::from(format!("Нужно значение перечисления {kind}"))) } }
pub(crate) fn list(v: Vec<Value>) -> Value { Value::obj(Obj::Array(RefCell::new(v))) }

impl Thing {
    pub fn type_name(&self) -> &'static str {
        match self {
            Thing::Bag(b) => b.shape.ru, Thing::Extra(x) => x.kind(),
            Thing::Buffer(_) => "БуферДвоичныхДанных", Thing::Stream(s) => s.kind(), Thing::Files => "МенеджерФайловыхПотоков",
            Thing::Reader(_) => "ЧтениеДанных", Thing::Writer(_) => "ЗаписьДанных", Thing::Piece(..) => "РезультатЧтенияДанных", Thing::Hash(_) => "ХешированиеДанных",
            Thing::Unzip(_) => "ЧтениеZipФайла", Thing::Entries(_) => "ЭлементыZipФайла", Thing::Entry(_) => "ЭлементZipФайла", Thing::Zip(_) => "ЗаписьZipФайла",
        }
    }
}
/// The Russian name of a type that is written in English, both in lower case.
pub(crate) fn type_ru(low: &str) -> Option<&'static str> {
    const REST: [(&str, &str); 9] = [("binarydatabuffer", "буфердвоичныхданных"), ("memorystream", "потоквпамяти"), ("filestream", "файловыйпоток"), ("datareader", "чтениеданных"), ("datawriter", "записьданных"), ("datareadingresult", "результатчтенияданных"), ("datahashing", "хешированиеданных"), ("zipfilereader", "чтениеzipфайла"), ("zipfilewriter", "записьzipфайла")];
    REST.iter().find(|r| r.0 == low).map(|r| r.1).or_else(|| shapes().iter().find(|s| s.en == low).map(|s| &*s.low)).or_else(|| crate::extra::type_ru(low))
}
impl Interp {
    /// `Новый`; `None`: no such type here.
    pub(crate) fn wire_new(&self, low: &str, a: &[Value]) -> Res<Option<Value>> {
        for f in [Self::raw_new, Self::hash_new, Self::zip_new, Self::http_new, Self::service_new, Self::mail_new] { if let Some(t) = f(self, type_ru(low).unwrap_or(low), a)? { return Ok(Some(Value::obj(obj(t)))) } }
        crate::extra::new(self, type_ru(low).unwrap_or(low), a)
    }
    pub(crate) fn wire_get(&self, o: &Rc<Obj>, t: &Thing, low: &str) -> Res<Option<Value>> {
        Ok(match t {
            Thing::Extra(x) => x.get(self, o, low)?,
            Thing::Bag(b) => b.shape.at(low).map(|k| b.values.borrow()[k].clone()),
            Thing::Unzip(_) | Thing::Entry(_) => self.zip_get(o, t, low),
            Thing::Hash(h) => h.get(low)?,
            _ => self.raw_get(t, low),
        })
    }
    pub(crate) fn wire_set(&self, o: &Rc<Obj>, t: &Thing, low: &str, v: Value) -> Res<()> {
        match t {
            Thing::Extra(x) => if x.set(self, o, low, &v)? { Ok(()) } else { Err("Поле объекта недоступно для записи".into()) },
            Thing::Bag(b) => {
                let k = b.shape.at(low).ok_or("Поле объекта не обнаружено")?;
                if b.shape.props[k].fixed { return Err("Поле объекта недоступно для записи".into()) }
                let v = self.mail_fit(b, b.shape.props[k].ru, v)?;
                b.values.borrow_mut()[k] = v;
                Ok(())
            }
            t => self.raw_set(t, low, &v),
        }
    }
    pub(crate) fn wire_call(&self, o: &Rc<Obj>, t: &Thing, low: &str, a: &mut [Value]) -> Res<Option<Value>> {
        match t {
            Thing::Extra(x) => x.call(self, o, low, a),
            Thing::Bag(b) if b.shape.ru.starts_with("Интернет") && !b.is("ИнтернетПрокси") => self.mail_call(o, b, low, a),
            Thing::Bag(b) if matches!(b.shape.ru, "HTTPСоединение" | "ИнтернетПрокси") => self.http_call(b, low, a),
            Thing::Bag(b) => http_client::body_call(self, b, low, a),
            Thing::Hash(h) => self.hash_call(h, low, a),
            Thing::Unzip(_) | Thing::Entries(_) | Thing::Entry(_) | Thing::Zip(_) => self.zip_call(t, low, a),
            _ => self.raw_call(t, low, a),
        }
    }
    /// The element of a collection by its number; `None`: there are no more.
    pub(crate) fn wire_nth(&self, t: &Thing, i: usize) -> Res<Option<Value>> {
        Ok(match t {
            Thing::Extra(x) => return x.nth(self, i),
            Thing::Bag(b) if b.shape.props.is_empty() => b.items.borrow().get(i).cloned().map(Value::Obj),
            Thing::Buffer(b) => b.byte(i).map(|x| Value::int(x as i64)),
            Thing::Entries(z) => zip::entry(z, i),
            _ => return Err("Итератор для значения не определен".into()),
        })
    }
    /// `Буфер[i] = x`
    pub(crate) fn wire_put(&self, t: &Thing, i: usize, v: &Value) -> Res<()> { if let Thing::Buffer(b) = t { return b.put(i, &[raw::byte(v)?]) } Err("Индекс здесь не поддерживается".into()) }
    /// Functions of the global context.
    pub(crate) fn wire_function(&self, low: &str, a: &[Value]) -> Option<Res> { self.raw_function(low, a).or_else(|| self.map_function(low, a)).or_else(|| self.url_function(low, a)).or_else(|| self.token_function(low, a)).or_else(|| self.cbor_function(low, a)).or_else(|| self.table_file_function(low, a)) }
}
