/// Qimmat qiymat (katta jadval, sozlama) birinçi kerak bölganda bir marta tayyorlanadi.
///
/// Natija `&'static`, keyingi çaqiruvlar öşa tayyorini oladi. Bir neça oqimdan çaqirsa ham xavfsiz.
///
/// ```
/// use std::collections::HashMap;
///
/// /// Valyuta kursi, sömda.
/// fn rate(code: &str) -> Option<u64> {
///     let rates = andoza::once!(
///         HashMap<&str, u64>,
///         HashMap::from([("USD", 12_000), ("EUR", 13_500)])
///     );
///
///     rates.get(code).copied()
/// }
///
/// assert_eq!(rate("USD"), Some(12_000));
/// ```
///
/// Regex uçun qisqaroği bor: [`regex!`](crate::regex).
///
/// **Qaçon emas:** qiymat bir neça funksiyaga kerak bölsa, nomli `static` yozing. Funksiya parametriga
/// boğliq qiymat ham bölmaydi, kompilyator özi aytadi.
#[macro_export]
macro_rules! once {
    ($value_type:ty, $value:expr $(,)?) => {{
        static VALUE: ::std::sync::LazyLock<$value_type> = ::std::sync::LazyLock::new(|| $value);
        &*VALUE
    }};
}

/// Matn qolipi: regex bir marta tayyorlanadi, keyin qayta işlatiladi.
///
/// ```
/// /// Telefon raqami töğri yozilganmi.
/// fn is_phone(text: &str) -> bool {
///     andoza::regex!(r"^\+998\d{9}$").is_match(text)
/// }
///
/// assert!(is_phone("+998901234567"));
/// assert!(!is_phone("901234567"));
/// ```
///
/// Loyihaning özida `regex` kutubxonasi ulangan bölişi kerak.
///
/// **Bilib qöying:** notöğri qolip dastur işlab turganda, birinçi çaqiruvda panika beradi.
/// Şuning uçun qolip faqat tayyor matn (literal) böladi va har biriga test kerak.
///
/// **Qaçon emas:** `starts_with`, `split_once` yoki `contains` yetsa, regex kerak emas.
#[macro_export]
macro_rules! regex {
    ($pattern:literal $(,)?) => {
        $crate::once!(::regex::Regex, ::regex::Regex::new($pattern).expect("regex notöğri yozilgan"))
    };
}
