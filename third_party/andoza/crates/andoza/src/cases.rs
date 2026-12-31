/// Misollar jadvali: har qator nomi özini tuşuntiradigan alohida test böladi.
///
/// Qator: `qoida_nomi: (kiriş) => kutilgan natija`. Bittasi yiqilsa, qolganlari baribir işlaydi va
/// xabarda buzilgan qoida nomi çiqadi.
///
/// ```
/// /// Çegirma summasi.
/// fn discount(sum: u64) -> u64 {
///     match sum {
///         0..=99_999 => 0,
///         _ => sum / 20,
///     }
/// }
///
/// andoza::cases! {
///     discount {
///         no_discount_below_limit: (99_999)  => 0,
///         discount_from_limit:     (100_000) => 5_000,
///     }
/// }
/// ```
///
/// Bir neça parametr: `(100, 12) => 88`. Metod uçun: `Cart::total { empty_cart: (&Cart::default()) => 0 }`.
///
/// **Qaçon emas:** testga tayyorgarlik (baza, fayl, bir neça qadam) kerak bölsa, oddiy `#[test]` yozing.
#[macro_export]
macro_rules! cases {
    ($($call:path { $($(#[$meta:meta])* $rule:ident : $input:tt => $expected:expr),+ $(,)? })+) => {
        $($(
            $(#[$meta])*
            #[test]
            fn $rule() {
                assert_eq!($call $input, $expected, "qoida buzildi: {}", stringify!($rule));
            }
        )+)+
    };
}
