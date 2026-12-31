/// Tanlovlar jadvali: bitta joyda variant, uning kodi, nomi va boşqa xossalari.
///
/// Sarlavhadagi har ustun şu nomli metodga aylanadi. Turi yozilmagan ustun matn (`&'static str`).
/// Qatorlar `;` bilan ajratiladi.
///
/// ```
/// andoza::choices! {
///     /// Buyurtma holati.
///     #[derive(Default)]
///     pub enum Status(code, uz, ru, days: u32) {
///         #[default]
///         New  => "new",  "Yangi",    "Новый",     3;
///         Paid => "paid", "Tölangan", "Оплачен",   1;
///         Done => "done", "Yopilgan", "Завершён",  0;
///     }
/// }
///
/// assert_eq!(Status::Paid.uz(), "Tölangan");
/// assert_eq!(Status::New.days(), 3);
/// assert_eq!(Status::find("done"), Some(Status::Done));
/// assert_eq!(Status::find("lost"), None);
/// assert_eq!(Status::ALL.len(), 3);
/// ```
///
/// **Özi qöşadi:** `Clone, Copy, Debug, PartialEq, Eq, Hash`, barça variantlar röyxati `ALL`
/// va birinçi ustun böyiça topadigan `find`. Boşqa `derive` va atributlar odatdagidek yoziladi.
///
/// **Qaçon emas:** variantning içida maydon bölsa (`Card { bank: String }`), yoki bitta matn
/// bir neça variantga töğri kelsa. Unda oddiy `enum` va `match`.
///
/// Qatorda qiymat yetişmasa, kod yiğilmaydi:
///
/// ```compile_fail
/// andoza::choices! {
///     enum Size(code, title) {
///         Small => "small";
///     }
/// }
/// ```
///
/// Birinçi ustunda bir xil qiymat ikki marta kelsa ham yiğilmaydi, aks holda `find` ikkinçisini heç topmasdi:
///
/// ```compile_fail
/// andoza::choices! {
///     enum Size(code) {
///         Small => "small";
///         Short => "small";
///     }
/// }
/// ```
///
/// Ortiqça qiymat ham ötmaydi:
///
/// ```compile_fail
/// andoza::choices! {
///     enum Size(code) {
///         Small => "small", "Kiçik";
///     }
/// }
/// ```
#[macro_export]
macro_rules! choices {
    (
        $(#[$meta:meta])*
        $visibility:vis enum $name:ident ($key:ident $(: $key_type:ty)? $(, $column:ident $(: $column_type:ty)?)* $(,)?) {
            $($(#[$variant_meta:meta])* $variant:ident => $($value:expr),+);+ $(;)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        $visibility enum $name {
            $($(#[$variant_meta])* $variant),+
        }

        #[allow(dead_code)]
        impl $name {
            /// Barça variantlar, jadvaldagi tartibda.
            $visibility const ALL: &'static [Self] = &[$(Self::$variant),+];

            $crate::__choices_find! { $visibility $key $(: $key_type)? }
            $crate::__choices_columns! {
                $visibility [$key $(: $key_type)?, $($column $(: $column_type)?,)*]
                $($variant => $($value),+;)+
            }
        }

        $crate::__choices_unique! { [$key $(: $key_type)?] $($($value),+;)+ }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __choices_find {
    ($visibility:vis $key:ident) => {
        /// Birinçi ustun qiymati böyiça variantni topadi.
        #[must_use]
        $visibility fn find($key: &str) -> ::core::option::Option<Self> {
            Self::ALL.iter().copied().find(|variant| variant.$key() == $key)
        }
    };
    ($visibility:vis $key:ident : $column_type:ty) => {
        /// Birinçi ustun qiymati böyiça variantni topadi.
        #[must_use]
        $visibility fn find($key: $column_type) -> ::core::option::Option<Self> {
            Self::ALL.iter().copied().find(|variant| variant.$key() == $key)
        }
    };
}

// Matnli birinçi ustunda takror yöqligini kompilyatsiya paytida tekşiradi.
#[doc(hidden)]
#[macro_export]
macro_rules! __choices_unique {
    ([$key:ident] $($code:expr $(, $more:expr)*;)+) => {
        const _: () = $crate::__assert_unique(&[$($code),+]);
    };
    ($($typed:tt)*) => {};
}

#[doc(hidden)]
pub const fn __assert_unique(codes: &[&str]) {
    let mut index = 0;
    while index < codes.len() {
        let mut next = index + 1;
        while next < codes.len() {
            assert!(
                !same_text(codes[index], codes[next]),
                "choices!: birinçi ustunda bir xil qiymat ikki marta yozilgan"
            );
            next += 1;
        }
        index += 1;
    }
}

const fn same_text(one: &str, other: &str) -> bool {
    let (one, other) = (one.as_bytes(), other.as_bytes());
    let mut index = 0;
    while index < one.len() && index < other.len() && one[index] == other[index] {
        index += 1;
    }
    index == one.len() && index == other.len()
}

// Har qadamda jadvalning birinçi ustunini kesib olib, undan bitta metod yasaydi.
#[doc(hidden)]
#[macro_export]
macro_rules! __choices_columns {
    ($visibility:vis [] $($variant:ident => ;)+) => {};
    ($visibility:vis [$column:ident, $($rest:tt)*] $($variant:ident => $value:expr $(, $more:expr)*;)+) => {
        $crate::__choices_columns! {
            $visibility [$column: &'static str, $($rest)*] $($variant => $value $(, $more)*;)+
        }
    };
    ($visibility:vis [$column:ident : $column_type:ty, $($rest:tt)*] $($variant:ident => $value:expr $(, $more:expr)*;)+) => {
        #[doc = concat!("Jadvalning `", stringify!($column), "` ustuni.")]
        #[must_use]
        $visibility fn $column(self) -> $column_type {
            match self {
                $(Self::$variant => $value),+
            }
        }

        $crate::__choices_columns! { $visibility [$($rest)*] $($variant => $($more),*;)+ }
    };
    ($visibility:vis [] $($variant:ident => $($extra:expr),*;)+) => {
        $($crate::__choices_wrong_row! { $variant [$($extra)*] [] "qiymat ortiqça" })+
    };
    ($visibility:vis [$($column:tt)+] $($variant:ident => $($value:expr),*;)+) => {
        $($crate::__choices_wrong_row! { $variant [] [$($value)*] "qiymat yetişmaydi" })+
    };
}

// Ustunlar soni mos kelmagan qatorni nomi bilan aytadi; töğri qatorda jim turadi.
#[doc(hidden)]
#[macro_export]
macro_rules! __choices_wrong_row {
    ($variant:ident [] [$($value:expr)+] $what:literal) => {};
    ($variant:ident [] [] "qiymat ortiqça") => {};
    ($variant:ident [$($extra:expr)*] [] $what:literal) => {
        ::core::compile_error!(concat!("choices!: `", stringify!($variant), "` qatorida ", $what));
    };
}
