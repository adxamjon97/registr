use proc_macro::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};

pub type Result<Value> = std::result::Result<Value, Mistake>;

/// Yozuvdagi xato va u turgan joy.
pub struct Mistake {
    text: String,
    span: Span,
}

impl Mistake {
    pub fn new(text: impl Into<String>, span: Span) -> Self {
        Self { text: text.into(), span }
    }

    /// Xatoni öşa joyga qöyilgan `compile_error!` ga aylantiradi.
    pub fn into_compile_error(self) -> TokenStream {
        let punct = |symbol, spacing| TokenTree::from(Punct::new(symbol, spacing));
        let text = TokenTree::from(Literal::string(&self.text));
        let args = Group::new(Delimiter::Brace, text.into());
        let code = [
            punct(':', Spacing::Joint),
            punct(':', Spacing::Alone),
            Ident::new("core", self.span).into(),
            punct(':', Spacing::Joint),
            punct(':', Spacing::Alone),
            Ident::new("compile_error", self.span).into(),
            punct('!', Spacing::Alone),
            args.into(),
        ];

        code.into_iter()
            .map(|mut token| {
                token.set_span(self.span);
                token
            })
            .collect()
    }
}
