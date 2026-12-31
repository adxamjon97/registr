/// Sozlamalar: har maydonning standart qiymati öz yonida turadi.
///
/// `=` yozilmagan maydon öz turining böş qiymatini oladi (`0`, `false`, böş matn, `None`).
///
/// ```
/// andoza::defaults! {
///     /// Kassa sozlamalari.
///     #[derive(Clone, Debug, PartialEq)]
///     pub struct TillSettings {
///         /// Server manzili.
///         pub host: String = String::from("127.0.0.1"),
///         pub port: u16 = 8080,
///         /// Neça soniyadan keyin ekran qulflanadi.
///         pub lock_after_seconds: u32 = 300,
///         pub dark: bool,
///     }
/// }
///
/// let till = TillSettings { port: 9000, ..TillSettings::default() };
///
/// assert_eq!(till.host, "127.0.0.1");
/// assert_eq!(till.lock_after_seconds, 300);
/// assert!(!till.dark);
/// ```
///
/// `serde` bilan ham işlaydi: `#[derive(Deserialize)]` va `#[serde(default)]` ni struct ustiga yozing,
/// faylda yöq maydon şu yerdagi qiymatni oladi.
///
/// **Qaçon emas:** hamma maydonning standarti böş bölsa, `#[derive(Default)]` yetadi. Generik
/// (`<Value>`) structlar qöllanmaydi.
#[macro_export]
macro_rules! defaults {
    (
        $(#[$meta:meta])*
        $visibility:vis struct $name:ident {
            $($(#[$field_meta:meta])* $field_visibility:vis $field:ident : $field_type:ty $(= $value:expr)?),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        $visibility struct $name {
            $($(#[$field_meta])* $field_visibility $field: $field_type),+
        }

        impl ::core::default::Default for $name {
            fn default() -> Self {
                Self {
                    $($field: $crate::__value_or_default!($($value)?)),+
                }
            }
        }
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __value_or_default {
    () => {
        ::core::default::Default::default()
    };
    ($value:expr) => {
        $value
    };
}
