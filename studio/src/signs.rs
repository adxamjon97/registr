//! The icon of a column or of a field: by what its name says, else by its type. Names may be Russian, Uzbek (both alphabets) or English.
use crate::icons::*;
use registr::interp::Interp;
use registr::meta::{Kind, Ty};

/// How a word of a name is met.
enum By { /** The word begins so. */ Stem(&'static str), /** The word is this one. */ Word(&'static str) }
use By::{Stem, Word};
/// The first line that suits is taken, so what is more exact stands above.
const NAMES: &[(&str, &[By])] = &[
    (TEXT, &[Stem("наименован"), Stem("названи"), Word("name"), Word("title"), Word("nomi")]),
    (PHONE, &[Stem("телефон"), Stem("мобильн"), Word("факс"), Stem("phone"), Word("mobile"), Word("fax"), Stem("telefon"), Stem("телефони")]),
    (MAIL, &[Stem("почт"), Stem("email"), Stem("mail"), Word("e"), Stem("pochta"), Stem("poçta")]),
    (GLOBE, &[Word("сайт"), Stem("вебсайт"), Word("url"), Stem("website"), Word("site"), Stem("sayt"), Stem("язык"), Word("language"), Word("til"), Stem("стран"), Stem("country"), Stem("davlat")]),
    (LOCK, &[Stem("парол"), Stem("password"), Stem("parol")]),
    (BARCODE, &[Stem("штрихкод"), Stem("barcode"), Stem("shtrix"), Stem("ştrix")]),
    (MESSAGE_SQUARE, &[Stem("комментар"), Stem("примечан"), Stem("comment"), Word("note"), Word("notes"), Stem("remark"), Stem("izoh")]),
    (MAP_PIN, &[Stem("адрес"), Stem("address"), Stem("manzil"), Word("город"), Stem("регион"), Stem("city"), Stem("region"), Stem("shahar"), Stem("şahar"), Stem("местоположен"), Stem("location")]),
    (WALLET, &[Stem("оплачен"), Stem("оплат"), Stem("касс"), Stem("кошел"), Stem("paid"), Stem("payment"), Stem("cash"), Stem("wallet"), Stem("tolan"), Stem("tölan"), Stem("tolov"), Stem("tölov"), Stem("kassa")]),
    (TRUCK, &[Stem("доставк"), Stem("доставлен"), Stem("перевозч"), Stem("отгруж"), Stem("отгрузк"), Stem("deliver"), Stem("shipp"), Stem("shipment"), Stem("carrier"), Stem("yetkaz")]),
    (CIRCLE_CHECK, &[Stem("проведен"), Stem("проведён"), Stem("активен"), Stem("активн"), Stem("posted"), Word("active"), Stem("faol")]),
    (TRASH_2, &[Stem("удален"), Stem("deletion"), Stem("deleted")]),
    (PERCENT, &[Stem("процент"), Stem("скидк"), Stem("наценк"), Stem("percent"), Stem("discount"), Stem("foiz"), Stem("chegirma"), Stem("çegirma"), Word("ставка"), Word("ставкандс"), Word("%")]),
    (BOX, &[Stem("упаковк"), Stem("короб"), Stem("package"), Stem("packing"), Stem("qadoq"), Stem("quti")]),
    (RECEIPT_TEXT, &[Word("чек"), Stem("счет"), Stem("счёт"), Stem("квитанц"), Stem("invoice"), Stem("receipt"), Stem("hisob"), Word("chek")]),
    (WEIGHT, &[Word("вес"), Stem("масс"), Word("брутто"), Word("нетто"), Word("weight"), Word("ogirlik"), Stem("oğirlik"), Stem("vazn")]),
    (SCALE, &[Stem("весов"), Stem("баланс"), Stem("balance")]),
    (RULER, &[Stem("размер"), Stem("длин"), Stem("ширин"), Stem("высот"), Word("единица"), Word("единицаизмерения"), Word("единицы"), Word("size"), Stem("length"), Stem("width"), Stem("height"), Word("unit"), Stem("olcham"), Stem("ölçam"), Stem("birlik"), Stem("birligi")]),
    (BOXES, &[Stem("количеств"), Word("кол"), Stem("остат"), Stem("quantit"), Word("qty"), Word("count"), Word("stock"), Stem("miqdor"), Stem("qoldiq"), Stem("soni")]),
    (BANKNOTE, &[Stem("сумм"), Stem("стоимост"), Stem("выручк"), Stem("оклад"), Stem("долг"), Stem("amount"), Word("sum"), Word("total"), Stem("revenue"), Stem("salary"), Word("cost"), Stem("summa"), Stem("jami"), Stem("qarz"), Stem("oylik"), Stem("валют"), Stem("currency"), Stem("valyuta")]),
    (TAG, &[Stem("цен"), Stem("price"), Stem("narx"), Stem("narh"), Stem("тариф")]),
    (WAREHOUSE, &[Stem("склад"), Word("место"), Stem("местохран"), Stem("warehouse"), Stem("storage"), Stem("ombor")]),
    (PACKAGE, &[Stem("товар"), Stem("номенклатур"), Stem("продукц"), Stem("продукт"), Stem("материал"), Stem("издели"), Stem("product"), Stem("item"), Word("goods"), Stem("tovar"), Stem("mahsulot"), Stem("nomenklatura")]),
    (BUILDING_2, &[Stem("организац"), Stem("подразделен"), Stem("филиал"), Stem("компани"), Stem("предприят"), Word("банк"), Stem("магазин"), Stem("organi"), Stem("company"), Stem("department"), Stem("branch"), Stem("tashkilot"), Stem("taşkilot"), Stem("bolim"), Stem("bölim"), Word("bank")]),
    (FILE_TEXT, &[Stem("договор"), Stem("контракт"), Stem("основани"), Stem("документ"), Stem("contract"), Stem("document"), Stem("basis"), Stem("shartnoma"), Stem("şartnoma"), Stem("hujjat"), Stem("asos")]),
    (USER, &[Stem("контрагент"), Stem("клиент"), Stem("покупател"), Stem("поставщик"), Stem("физлиц"), Stem("физическ"), Stem("сотрудник"), Stem("работник"), Stem("ответствен"), Stem("автор"), Stem("пользовател"), Stem("менеджер"), Stem("партнер"), Stem("партнёр"), Stem("получател"), Stem("отправител"), Stem("контактн"), Stem("customer"), Stem("client"), Stem("supplier"), Stem("vendor"), Stem("employee"), Stem("person"), Stem("user"), Stem("author"), Stem("manager"), Stem("partner"), Stem("contact"), Stem("mijoz"), Stem("xaridor"), Stem("xodim"), Stem("hamkor"), Stem("yetkazib"), Stem("masul"), Stem("foydalanuvchi"), Stem("foydalanuvçi")]),
    (ID_CARD, &[Word("инн"), Word("кпп"), Word("пинфл"), Stem("паспорт"), Word("inn"), Word("stir"), Word("tin"), Word("jshshir"), Stem("passport"), Stem("pasport")]),
    (SEARCH, &[Word("поиск"), Word("найти"), Word("search"), Word("find"), Stem("qidir")]),
    (HASH, &[Word("номер"), Word("№"), Word("код"), Stem("артикул"), Word("n"), Word("number"), Word("no"), Word("code"), Word("sku"), Stem("raqam"), Word("kod"), Stem("artikul")]),
    (IMAGE, &[Stem("картинк"), Stem("изображен"), Word("фото"), Stem("image"), Stem("picture"), Stem("photo"), Stem("rasm")]),
    (FLAG, &[Stem("статус"), Stem("состояни"), Stem("приоритет"), Stem("status"), Word("state"), Stem("priority"), Stem("holat")]),
    (CALENDAR, &[Stem("дата"), Word("срок"), Stem("период"), Word("date"), Stem("period"), Stem("deadline"), Word("sana"), Stem("sanasi"), Stem("muddat")]),
    (CLOCK, &[Stem("время"), Word("time"), Stem("vaqt")]),
];
fn suits(w: &str, by: &By) -> bool { match by { Stem(s) => w.starts_with(s), Word(s) => w == *s } }
/// By the words of a name alone.
pub fn named(name: &str) -> Option<&'static str> {
    let low = registr::ui::label(name).to_lowercase();
    let w: Vec<&str> = low.split(|c: char| !c.is_alphanumeric() && c != '№' && c != '%').filter(|w| !w.is_empty()).collect();
    // the main word is the first one in Russian: `АдресДоставки` is an address, `СуммаСкидки` is a sum
    let at = |w: &str| NAMES.iter().find(|n| n.1.iter().any(|b| suits(w, b))).map(|n| n.0);
    // and the last one in English and Uzbek: `CustomerPhone`, `MijozTelefoni`
    let latin = low.chars().find(|c| c.is_alphabetic()).is_some_and(|c| c.is_ascii() || matches!(c, 'ş' | 'ç' | 'ö' | 'ğ'));
    let found: Vec<_> = if latin { w.iter().rev().filter_map(|w| at(w)).collect() } else { w.iter().filter_map(|w| at(w)).collect() };
    // a number of a telephone is a telephone: `Номер` and `Код` say the least
    found.iter().find(|x| **x != HASH).or(found.first()).copied()
}
/// The icon of a column or a field; there is always one.
pub fn of(i: &Interp, name: &str, title: &str, ty: &Ty) -> &'static str {
    let one = ty.count() == 1;
    // a date is a date whatever it is of
    if one && ty.date { return CALENDAR }
    let by = named(name).or_else(|| if title.is_empty() { None } else { named(title) });
    if let Some(x) = by { return x }
    if one && ty.boolean { return CIRCLE_CHECK }
    if let [m] = ty.refs[..] { let o = &i.cfg.objects[m]; return named(&o.name).unwrap_or(match o.kind { Kind::Document => FILE_TEXT, Kind::Enum => LIST, Kind::Catalog => BOOK_OPEN, k => crate::project::icon(k) }) }
    if !ty.refs.is_empty() || ty.any { return SHAPES }
    if ty.num.is_some() { return HASH }
    if ty.date { return CALENDAR }
    TEXT
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_name_says_which_icon() {
        for (n, x) in [("НомерТелефона", PHONE), ("ТелефонКлиента", PHONE), ("АдресДоставки", MAP_PIN), ("СуммаДокумента", BANKNOTE), ("СуммаСкидки", BANKNOTE), ("Контрагент", USER), ("СкладОтправитель", WAREHOUSE), ("CustomerPhone", PHONE), ("MijozTelefoni", PHONE), ("Narxi", TAG), ("ЦенаПродажи", TAG), ("Номенклатура", PACKAGE), ("ЕдиницаИзмерения", RULER), ("E-mail", MAIL), ("Организация", BUILDING_2), ("Izoh", MESSAGE_SQUARE)] { assert!(named(n) == Some(x), "{n}"); }
        assert_eq!((named("НаименованиеВалюты"), named("Весна")), (Some(TEXT), None));
    }
}
