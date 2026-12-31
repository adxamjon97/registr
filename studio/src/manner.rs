//! How a base opens on this computer: the mode of the window, the size of things to touch, the kiosk. It is a part of the line of the base in the list.
use registr::window_mode::WindowMode;
use std::time::Duration;

/// How much greater everything is for a finger: a button of 32 points becomes 48.
pub const FINGER_SCALE: f32 = 1.5;
/// So many digits a code of the kiosk has.
pub const CODE_LENGTH: usize = 4;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pointing {
    /// Things grow after the first touch of a finger.
    #[default]
    Auto,
    Mouse,
    Finger,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manner {
    /// `None`: as the configuration says.
    pub window: Option<WindowMode>,
    pub pointing: Pointing,
    /// A keyboard on the screen comes with a field of text, when a finger is used.
    pub keyboard: bool,
    /// The code that opens a kiosk, sealed; empty: there is none.
    pub code: String,
    /// So many seconds without a touch, and a kiosk begins anew; 0: never.
    pub idle_seconds: u32,
    /// The form a kiosk shows, as `CommonForm.Name`; empty: the first page of the configuration.
    pub form: String,
    /// The user a base opens with; the password is never kept.
    pub user: String,
}

impl Default for Manner {
    fn default() -> Self { Manner { window: None, pointing: Pointing::Auto, keyboard: true, code: String::new(), idle_seconds: 60, form: String::new(), user: String::new() } }
}

impl Manner {
    /// One line of text without tabs. Empty for a usual base.
    #[must_use]
    pub fn to_text(&self) -> String {
        if *self == Manner::default() { return String::new() }
        let clean = |text: &str| text.replace([';', '\t', '\n', '\r'], " ");
        let pointing = match self.pointing { Pointing::Auto => "auto", Pointing::Mouse => "mouse", Pointing::Finger => "finger" };
        let window = self.window.map_or("", |mode| mode.names().1);
        format!("window={window};pointing={pointing};keyboard={};code={};idle={};form={};user={}", self.keyboard, clean(&self.code), self.idle_seconds, clean(&self.form), clean(&self.user))
    }

    /// Reads what `to_text` has written; what is not known is left as usual.
    #[must_use]
    pub fn from_text(text: &str) -> Manner {
        let mut manner = Manner::default();
        text.split(';').filter_map(|part| part.split_once('=')).for_each(|(name, value)| match name {
            "window" => manner.window = WindowMode::named(value),
            "pointing" => manner.pointing = match value { "mouse" => Pointing::Mouse, "finger" => Pointing::Finger, _ => Pointing::Auto },
            "keyboard" => manner.keyboard = value != "false",
            "code" => manner.code = value.into(),
            "idle" => manner.idle_seconds = value.parse().unwrap_or(manner.idle_seconds),
            "form" => manner.form = value.trim().into(),
            "user" => manner.user = value.trim().into(),
            _ => {}
        });
        manner
    }

    /// Whether things are made for a finger now.
    #[must_use]
    pub fn is_for_finger(&self, touched: bool) -> bool {
        match self.pointing { Pointing::Auto => touched, Pointing::Mouse => false, Pointing::Finger => true }
    }

    #[must_use]
    pub fn idle(&self) -> Option<Duration> { (self.idle_seconds > 0).then(|| Duration::from_secs(self.idle_seconds.into())) }
}

/// Whether a text may be a code of the kiosk.
#[must_use]
pub fn is_code(text: &str) -> bool { text.len() == CODE_LENGTH && text.bytes().all(|byte| byte.is_ascii_digit()) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usual_base_has_no_text() {
        assert_eq!(Manner::default().to_text(), "", "nothing is written for a usual base");
        assert_eq!(Manner::from_text(""), Manner::default(), "nothing is read as a usual base");
    }

    #[test]
    fn everything_is_read_back() {
        let manner = Manner { window: Some(WindowMode::Kiosk), pointing: Pointing::Finger, keyboard: false, code: "pbkdf2-sha256$1$00$00".into(), idle_seconds: 30, form: "CommonForm.Экран".into(), user: "Кассир".into() };
        assert_eq!(Manner::from_text(&manner.to_text()), manner, "the same manner");
    }

    #[test]
    fn code_is_four_digits() {
        assert_eq!(["2580", "258", "25801", "25a0", ""].map(is_code), [true, false, false, false, false], "only four digits");
    }

    #[test]
    fn finger_is_noticed_only_in_auto() {
        let with = |pointing| Manner { pointing, ..Manner::default() };
        assert_eq!([Pointing::Auto, Pointing::Mouse, Pointing::Finger].map(|pointing| with(pointing).is_for_finger(true)), [true, false, true], "after a touch");
        assert!(!with(Pointing::Auto).is_for_finger(false), "before a touch");
    }
}
