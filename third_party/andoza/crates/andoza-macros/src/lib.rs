//! `andoza` ning protsedurali makroslari. Taşqi kutubxonasiz: `syn` va `quote` yöq, şuning uçun tez yiğiladi.

mod mistake;
mod repeat;
mod scenarios;
mod text;

use mistake::Mistake;
use proc_macro::TokenStream;
use text::Kind;

/// Bitta qolipdan jadvaldagi har qator uçun kod yozadi. Hujjati: `andoza::repeat!`.
#[proc_macro]
pub fn repeat(input: TokenStream) -> TokenStream {
    repeat::expand(input).unwrap_or_else(Mistake::into_compile_error)
}

/// Köp qatorli matn, özidek yozilgan. Hujjati: `andoza::text!`.
#[proc_macro]
pub fn text(input: TokenStream) -> TokenStream {
    text::expand(input, Kind::Exact).unwrap_or_else(Mistake::into_compile_error)
}

/// `text!`, faqat `{nom}` örniga qiymat qöyiladi. Hujjati: `andoza::format_text!`.
#[proc_macro]
pub fn format_text(input: TokenStream) -> TokenStream {
    text::expand_format(input, Kind::Exact).unwrap_or_else(Mistake::into_compile_error)
}

/// 1C kodi, surilişi tab bilan. Hujjati: `andoza::bsl_text!`.
#[proc_macro]
pub fn bsl_text(input: TokenStream) -> TokenStream {
    text::expand(input, Kind::Bsl).unwrap_or_else(Mistake::into_compile_error)
}

/// `bsl_text!`, faqat `{nom}` örniga qiymat qöyiladi. Hujjati: `andoza::format_bsl_text!`.
#[proc_macro]
pub fn format_bsl_text(input: TokenStream) -> TokenStream {
    text::expand_format(input, Kind::Bsl).unwrap_or_else(Mistake::into_compile_error)
}

/// Gap bilan nomlangan testlar. Hujjati: `andoza::scenarios!`.
#[proc_macro]
pub fn scenarios(input: TokenStream) -> TokenStream {
    scenarios::expand(input).unwrap_or_else(Mistake::into_compile_error)
}
