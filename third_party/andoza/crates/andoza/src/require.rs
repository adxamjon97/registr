/// Biznes şartlari röyxati: şart bajarilmasa, funksiya öşa zahoti xato bilan qaytadi.
///
/// Çapda **bölişi kerak bölgan** holat, öngda buzilsa qaytadigan xato. Tepadan pastga tekşiriladi.
///
/// ```
/// use andoza::require;
///
/// #[derive(Debug, PartialEq)]
/// enum SaleError { Empty, NoPrice, TooMany { left: u32 } }
///
/// fn sell(price: u64, quantity: u32, left: u32) -> Result<u64, SaleError> {
///     require! {
///         left > 0         => SaleError::Empty,
///         price > 0        => SaleError::NoPrice,
///         quantity <= left => SaleError::TooMany { left },
///     }
///
///     Ok(price * u64::from(quantity))
/// }
///
/// assert_eq!(sell(500, 2, 10), Ok(1_000));
/// assert_eq!(sell(500, 2, 0), Err(SaleError::Empty));
/// assert_eq!(sell(500, 9, 4), Err(SaleError::TooMany { left: 4 }));
/// ```
///
/// Xato `From` orqali funksiya xatosiga aylanadi: `Result<_, String>` da oddiy matn yozsa böladi.
///
/// **Bilib qöying:** bu makros içida `return` bor, `?` kabi. Şuning uçun uni funksiya boşida,
/// alohida blok qilib yozing.
///
/// **Qaçon emas:** xatodan oldin boşqa iş (jurnal, tozalaş) kerak bölsa, `if` yozing. `anyhow` işlatadigan
/// loyihada bitta şart uçun özining `ensure!` makrosi bor.
///
/// Şart `bool` bölişi şart:
///
/// ```compile_fail
/// fn check(quantity: u32) -> Result<(), String> {
///     andoza::require! { quantity => "soni yöq" }
///     Ok(())
/// }
/// ```
#[macro_export]
macro_rules! require {
    ($($must:expr => $error:expr),+ $(,)?) => {
        $(
            let holds: bool = $must;
            if !holds {
                return ::core::result::Result::Err(::core::convert::From::from($error));
            }
        )+
    };
}
