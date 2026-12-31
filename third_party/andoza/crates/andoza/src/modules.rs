/// Bir xil tuzilgan modullar röyxati: har fayl `mod` bölib ulanadi va bitta umumiy röyxatga tuşadi.
///
/// Yangi qoida, buyruq yoki hisobot qöşiş uçun fayl yoziladi va şu yerga bitta söz qöşiladi.
///
/// ```ignore
/// andoza::modules! {
///     /// Hamma tekşiruvlar, işlaş tartibida.
///     pub static ALL: [Rule] = RULE;
///
///     empty_block,
///     method_size,
///     magic_number,
/// }
/// ```
///
/// `empty_block.rs`, `method_size.rs`, `magic_number.rs` ning har birida `pub static RULE: Rule` turadi.
/// Yuqoridagi yozuv uçta `mod` va `ALL: &[&Rule]` röyxatini beradi. Turlar har xil, trait bir bölsa: `[dyn Rule]`.
///
/// **Xatoni özi topadi:** faylda `RULE` yöq yoki turi boşqa bölsa, kod yiğilmaydi. `mod` yozilib,
/// röyxatga qöşiş esdan çiqqan modul bölmaydi.
///
/// **Qaçon emas:** modullar har xil iş qilsa va umumiy röyxat kerak bölmasa. Unda oddiy `mod`.
#[macro_export]
macro_rules! modules {
    (
        $(#[$meta:meta])*
        $visibility:vis static $list:ident : [$($kind:tt)+] = $item:ident;
        $($(#[$module_meta:meta])* $module:ident),+ $(,)?
    ) => {
        $($(#[$module_meta])* mod $module;)+

        $(#[$meta])*
        $visibility static $list: &[&$crate::__kind!($($kind)+)] = &[$(&$module::$item),+];
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __kind {
    ($kind:ty) => {
        $kind
    };
}
