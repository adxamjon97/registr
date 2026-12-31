//! [`scenarios!`](crate::scenarios) içida natijani tekşiradigan sözlar.

use std::fmt::Display;

/// Matn içida `part` bor: `receipt(&sale) => contains "Çegirma";`.
#[track_caller]
pub fn contains(text: impl AsRef<str>, part: impl AsRef<str>, scenario: &str) {
    let (text, part) = (text.as_ref(), part.as_ref());
    assert!(text.contains(part), "ssenariy: {scenario}\n  kerak: «{part}»\n  matnda yöq: «{text}»");
}

/// Amal xato qaytaradi, xato matnida `reason` bor: `shop.sell(0) => fails "soni";`.
#[track_caller]
pub fn fails<Value>(result: Result<Value, impl Display>, reason: impl AsRef<str>, scenario: &str) {
    let reason = reason.as_ref();
    match result {
        Ok(_) => panic!("ssenariy: {scenario}\n  xato kerak edi: «{reason}», lekin amal bajarildi"),
        Err(error) => contains(error.to_string(), reason, scenario),
    }
}
