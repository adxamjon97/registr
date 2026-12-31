//! # Andoza
//!
//! Takrorlanadigan Rust qoliplari uçun on uçta makros. Kod biznes qoidasidek öqiladi,
//! kompilyator esa uni qölda yozilgandek oddiy Rust kodiga aylantiradi.
//!
//! | Makros | Nima deydi | Nimaning örniga |
//! |---|---|---|
//! | [`choices!`] | tanlovlar jadvali | `enum` + `match` + `ALL` + matndan topiş |
//! | [`require!`] | şart bajarilmasa, xato | ketma-ket `if ... { return Err(...) }` |
//! | [`defaults!`] | maydon va standart qiymati | `struct` + `impl Default` |
//! | [`once!`] | bir marta tayyorlanadi | `static ... LazyLock` |
//! | [`regex!`] | matn qolipi | `static ... LazyLock<Regex>` |
//! | [`cases!`] | misollar jadvali | har holat uçun alohida `#[test]` |
//! | [`repeat!`] | bitta qolip, köp nusxa | bir xil `struct`, `impl`, test, faqat nomi boşqa |
//! | [`bsl_text!`], [`format_bsl_text!`] | 1C kodi 1C'dagidek | `"...\n\t..."` va `format!("...{name}\n\t...")` |
//! | [`text!`], [`format_text!`] | köp qatorli matn harfma-harf | sörov yoki XML `"...\n..."` içida |
//! | [`scenarios!`] | gap bilan yozilgan testlar | `#[test] fn` va `assert_eq!` lar |
//! | [`modules!`] | modullar röyxati | `mod rings; mod coins;` va alohida `&[&rings::RULE, &coins::RULE]` |
//!
//! ```
//! use andoza::{choices, require};
//!
//! choices! {
//!     /// Tölov turi.
//!     pub enum Payment(code, title, fee_pct: u64) {
//!         Cash => "cash", "Naqd",  0;
//!         Card => "card", "Karta", 1;
//!     }
//! }
//!
//! /// Tölanadigan summa, bank haqi bilan.
//! pub fn to_pay(sum: u64, payment: &str) -> Result<u64, String> {
//!     let payment = Payment::find(payment).ok_or("bunday tölov turi yöq")?;
//!
//!     require! {
//!         sum > 0            => "savat böş",
//!         sum <= 100_000_000 => "summa juda katta",
//!     }
//!
//!     Ok(sum + sum * payment.fee_pct() / 100)
//! }
//!
//! assert_eq!(to_pay(200_000, "card"), Ok(202_000));
//! assert_eq!(to_pay(0, "cash"), Err("savat böş".to_string()));
//! ```
//!
//! ## Qaçon makros emas
//!
//! Avval oddiy Rust: funksiya, `match`, `?`, `derive`. Makros faqat kod **şakli** uç va undan
//! köp joyda takrorlansa kerak. Xato turi uçun `thiserror`, köp sozlamali obyekt uçun builder
//! yoki `bon`, vaqtinça papka uçun `tempfile` bor, ular bu yerda takrorlanmaydi.

mod cases;
mod choices;
mod defaults;
mod modules;
mod once;
mod require;
pub mod scenario;

#[doc(hidden)]
pub use choices::__assert_unique;

/// Bitta qolip, köp nusxa: jadvaldagi har qator uçun `struct`, `impl`, test yoki modul yozib beradi.
///
/// Oddiy `for` kabi öqiladi, faqat dastur işlaganda emas, yiğilayotganda aylanadi. `$` li sözlar örniga
/// qatordagi qiymat qöyiladi.
///
/// ```
/// trait Table {
///     const NAME: &'static str;
///     fn id(&self) -> u64;
/// }
///
/// andoza::repeat! {
///     for ($Row, $table, $price) in [
///         (Ring,     "rings",     u64),
///         (Earring,  "earrings",  u64),
///         (Discount, "discounts", Option<u64>),
///     ] {
///         #[derive(Debug, Clone, PartialEq)]
///         pub struct $Row {
///             pub id: u64,
///             pub price: $price,
///         }
///
///         impl Table for $Row {
///             const NAME: &'static str = $table;
///
///             fn id(&self) -> u64 {
///                 self.id
///             }
///         }
///     }
/// }
///
/// assert_eq!(Ring::NAME, "rings");
/// assert_eq!(Discount { id: 7, price: None }.id(), 7);
/// ```
///
/// Bitta nom bölsa qavs kerak emas:
///
/// ```
/// # trait Loud { fn loud(&self) -> String; }
/// andoza::repeat! {
///     for $Number in [u32, i64] {
///         impl Loud for $Number {
///             fn loud(&self) -> String {
///                 format!("{self}!")
///             }
///         }
///     }
/// }
///
/// assert_eq!(5_u32.loud(), "5!");
/// ```
///
/// Ifoda yaxlit qoladi: `1 + 2` ni `$price * 10` ga qöysa, `(1 + 2) * 10` böladi. Tur ustida funksiya
/// çaqirilsa, burçak qavs yoziladi: `<$Row>::default()`.
///
/// **Qaçon emas:** generik funksiya yoki `trait` ning tayyor (default) metodi yetsa; tayyor derive bor
/// bölsa (`serde`, `thiserror`, `derive_more`); qator ikkitadan kam bölsa; qolip içida har qator uçun
/// boşqaça şart kerak bölib qolsa.
///
/// Qatorda qiymat yetişmasa, xato aynan şu qatorni körsatadi:
///
/// ```compile_fail
/// andoza::repeat! {
///     for ($Row, $table) in [(Ring, "rings"), (Earring)] {
///         impl $Row { const NAME: &'static str = $table; }
///     }
/// }
/// ```
///
/// Jadvalda yöq nom ham, qolipda işlatilmagan nom ham ötmaydi:
///
/// ```compile_fail
/// andoza::repeat! { for $Number in [u8, u16] { impl Loud for $Type {} } }
/// ```
pub use andoza_macros::repeat;

/// 1C kodi 1C'dagidek yoziladi: `\n`, `\t` va `\"` siz. Har qator sörovdagi kabi `|` dan boşlanadi.
///
/// `|` dan oldingisi Rust faylining surilişi, u matnga kirmaydi. `|` dan keyin kod içiga kiriş 2 ta böş joy,
/// 1C kodida u bitta `\t` böladi. Haqiqiy tab ham bitta daraja. Qatorning qolgan qismi, satr içidagi
/// sörovning böş joylari ham, aynan saqlanadi. Sörovning özida `|` bor: har qatorda faqat birinçi `|` olib
/// taşlanadi, ikkinçisi 1C kodida qoladi. `""` ham özidek.
///
/// ```
/// let module = andoza::bsl_text! {
///     |Функция Скидка(Сумма) Экспорт
///     |  // Çegirma foizi.
///     |  Запрос = Новый Запрос("ВЫБРАТЬ
///     |  |  Скидки.Процент
///     |  |ИЗ Справочник.Скидки КАК Скидки");
///     |  Возврат 0;
///     |КонецФункции
/// };
///
/// assert!(module.starts_with("Функция Скидка(Сумма) Экспорт\n\t// Çegirma foizi.\n\tЗапрос"));
/// assert!(module.contains("\n\t|  Скидки.Процент\n\t|ИЗ"));
/// ```
///
/// Oxirida `\n` kerak bölsa, oxirgi qatorga yolğiz `|` yoziladi. Matnga qiymat qöyiş uçun [`format_bsl_text!`].
/// Suriliş ham harfma-harf muhim bölsa yoki matn 1C kodi bölmasa, [`text!`].
///
/// Rust özi qabul qilmaydigan kod `r#"..."#` içida yoziladi, qoidalar öşa: 1C sanasi `'20261228'`,
/// `"D:\Baza"` kabi `\` li satr, yopilmagan qavs, `№` belgisi.
///
/// ```
/// let broken = andoza::bsl_text!(r#"
///     |Если (Дата > '20261228'
///     |  Путь = "D:\Baza";
/// "#);
///
/// assert_eq!(broken, "Если (Дата > '20261228'\n\tПуть = \"D:\\Baza\";");
/// ```
///
/// Rust kirilça `А` va lotinça `A` aralaşsa ogohlantiradi, 1C matni köp faylning boşiga
/// `#![allow(confusable_idents)]` qöyiladi. `rustfmt` qator oxiridagi böş joyni olib taşlaydi, u muhim
/// bölsa `r#"..."#` yozing. Natija oddiy `&'static str`, `const` da ham işlaydi. Windows qatorlari
/// kerak bölsa: `bsl_text! { ... }.replace('\n', "\r\n")`.
///
/// **Qaçon emas:** kod bir qatorga siğadi. Uzun modul alohida `.bsl` faylda yaxşi: `include_str!`.
///
/// Toq sondagi böş joy yanglişgan suriliş, bunday kod yiğilmaydi:
///
/// ```compile_fail
/// let code = andoza::bsl_text! {
///     |Процедура ПровестиПродажу(Количество)
///     |   Остаток = Остаток - Количество;
///     |КонецПроцедуры
/// };
/// ```
///
/// Boşqa makros almaştirgan qiymat matnga tuşmaydi, bunday yozuv yiğilmaydi:
///
/// ```compile_fail
/// andoza::repeat! {
///     for ($name, $table) in [(goods, Товары)] {
///         const $name: &str = andoza::bsl_text! { |Справочник.$table КАК Товары };
///     }
/// }
/// ```
pub use andoza_macros::bsl_text;

/// [`bsl_text!`] kabi, faqat `{nom}` örniga şu yerdagi özgaruvçi qiymati tuşadi. Natija `String`.
///
/// ```
/// let (name, event) = ("ПриОткрытии", "Открытие");
///
/// let handler = andoza::format_bsl_text! {
///     |&НаКлиенте
///     |Процедура {name}(Отказ)
///     |  Сообщить("{event}");
///     |КонецПроцедуры
/// };
///
/// assert_eq!(handler, "&НаКлиенте\nПроцедура ПриОткрытии(Отказ)\n\tСообщить(\"Открытие\");\nКонецПроцедуры");
/// ```
///
/// Ifoda (`{user.name}`) yozilmaydi, avval `let name = user.name;` qilinadi. Matnning özida jingalak qavs
/// kerak bölsa, `format!` dagi kabi ikkilanadi: `{{`.
///
/// **Qaçon emas:** matn bir qator, unda oddiy `format!`.
///
/// Yöq özgaruvçi yiğilmaydi:
///
/// ```compile_fail
/// let code = andoza::format_bsl_text! {
///     |Процедура {nomalum}()
/// };
/// ```
pub use andoza_macros::format_bsl_text;

/// Köp qatorli matn harfma-harf: `|` dan keyingi hamma narsa, tab ham, böş joy ham, özidek tuşadi.
///
/// 1C kodi uçun [`bsl_text!`] qulay. `text!` sörov, XML va böş joyi aniq bölişi kerak boşqa matnlar uçun:
///
/// ```
/// let query = andoza::text! {
///     |ВЫБРАТЬ
///     |    Товары.Ссылка КАК Ссылка
///     |ИЗ
///     |    Справочник.Товары КАК Товары
/// };
///
/// assert_eq!(query, "ВЫБРАТЬ\n    Товары.Ссылка КАК Ссылка\nИЗ\n    Справочник.Товары КАК Товары");
/// ```
///
/// Qolgan qoidalar [`bsl_text!`] dagidek. `|` yozilmasa, hamma qatorga umumiy suriliş olib taşlanadi, qolgani
/// saqlanadi.
///
/// **Qaçon emas:** matn bir qatorga siğadi. Uzun matn alohida faylda yaxşi: `include_str!`.
pub use andoza_macros::text;

/// [`text!`] kabi, faqat `{nom}` örniga şu yerdagi özgaruvçi qiymati tuşadi. Natija `String`.
///
/// ```
/// let (name, rows) = ("Товары", 3);
///
/// let xml = andoza::format_text! {
///     |<Table name="{name}">
///     |  <Rows>{rows}</Rows>
///     |</Table>
/// };
///
/// assert_eq!(xml, "<Table name=\"Товары\">\n  <Rows>3</Rows>\n</Table>");
/// ```
///
/// **Qaçon emas:** jingalak qavsi köp matn (JSON, CSS). Ular uçun `serde_json::json!` yoki şablon fayli.
pub use andoza_macros::format_text;

/// Testlar gap bilan yoziladi: nima böliş kerak, qanday amal, qanday natija.
///
/// Har gap alohida `#[test]` böladi. `amal => natija;` tekşiruv, qolgan qatorlar oddiy Rust. Birinçi
/// gapdan oldingi `let` har ssenariyda qaytadan bajariladi, şuning uçun ular bir-biriga ta'sir qilmaydi.
///
/// ```
/// # #[derive(Default)]
/// # struct Shop { left: u64 }
/// # impl Shop {
/// #     fn receive(&mut self, quantity: u64) { self.left += quantity; }
/// #     fn left(&self) -> u64 { self.left }
/// #     fn sell(&mut self, quantity: u64) -> Result<String, String> {
/// #         if quantity > self.left { return Err(format!("omborda {} ta bor", self.left)); }
/// #         self.left -= quantity;
/// #         Ok(format!("Çek: {quantity} ta uzuk"))
/// #     }
/// # }
/// # fn main() {}
/// andoza::scenarios! {
///     let mut shop = Shop::default();
///     shop.receive(3);
///
///     "sotilgan tovar ombordan kamayadi" {
///         shop.sell(2).unwrap() => contains "2 ta uzuk";
///         shop.left()           => 1;
///     }
///
///     "ombordagidan köp sotib bölmaydi" {
///         shop.sell(4) => fails "omborda 3 ta bor";
///         shop.left()  => 3;
///     }
/// }
/// ```
///
/// | Yozuv | Ma'nosi |
/// |---|---|
/// | `amal => 5;` | natija şunga teng (`assert_eq!`) |
/// | `amal => contains "matn";` | natija matnida şu bor |
/// | `amal => fails "sabab";` | amal xato qaytaradi, xato matnida şu bor |
///
/// Gap oldiga `#[ignore]` yoki `#[should_panic]` qöysa böladi.
///
/// **Qaçon emas:** bitta funksiyaning köp misoli bölsa [`cases!`], bitta test bölsa oddiy `#[test]`.
///
/// Bir xil ikki gap yiğilmaydi:
///
/// ```compile_fail
/// andoza::scenarios! {
///     "bir va bir" { 1 + 1 => 2; }
///     "Bir va bir!" { 1 + 1 => 2; }
/// }
/// ```
pub use andoza_macros::scenarios;
