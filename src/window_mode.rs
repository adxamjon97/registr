//! How the main window looks while people work: a usual one, a workplace without panels, the whole screen, a kiosk.
//! The configuration names the mode, a base on this computer may have its own, a module has the last word before the work starts.
use crate::interp::{Interp, Res};
use crate::value::Value;

/// The name of the enumeration of the language.
pub(crate) const TYPE_NAME: &str = "РежимОсновногоОкнаКлиентскогоПриложения";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WindowMode {
    #[default]
    Normal,
    /// No sections and no tabs: the first page is the whole program.
    Workplace,
    /// A workplace inside a page of another program; on a computer it is the same as `Workplace`.
    EmbeddedWorkplace,
    /// A workplace over the whole screen, without the frame of the window.
    FullscreenWorkplace,
    /// The whole screen, and a person cannot close it.
    Kiosk,
}

impl WindowMode {
    pub const ALL: [WindowMode; 5] = [WindowMode::Normal, WindowMode::Workplace, WindowMode::EmbeddedWorkplace, WindowMode::FullscreenWorkplace, WindowMode::Kiosk];

    /// The names in the language of modules and in files of a configuration.
    #[must_use]
    pub fn names(self) -> (&'static str, &'static str) {
        match self {
            WindowMode::Normal => ("Обычный", "Normal"),
            WindowMode::Workplace => ("РабочееМесто", "Workplace"),
            WindowMode::EmbeddedWorkplace => ("ВстроенноеРабочееМесто", "EmbeddedWorkplace"),
            WindowMode::FullscreenWorkplace => ("ПолноэкранноеРабочееМесто", "FullscreenWorkplace"),
            WindowMode::Kiosk => ("Киоск", "Kiosk"),
        }
    }

    /// Finds the mode by either of its names, in letters of any case.
    #[must_use]
    pub fn named(name: &str) -> Option<WindowMode> {
        let wanted = name.trim().to_lowercase();
        WindowMode::ALL.into_iter().find(|mode| {
            let (russian, english) = mode.names();
            russian.to_lowercase() == wanted || english.to_lowercase() == wanted
        })
    }

    /// Whether sections, tabs and the search are hidden.
    #[must_use]
    pub fn is_bare(self) -> bool { self != WindowMode::Normal }

    /// Whether the window takes the whole screen and has no frame.
    #[must_use]
    pub fn is_whole_screen(self) -> bool { matches!(self, WindowMode::FullscreenWorkplace | WindowMode::Kiosk) }
}

impl Interp {
    /// The mode for the window: what a module has set, then what the base has on this computer, then the property of the configuration.
    #[must_use]
    pub fn window_mode(&self) -> WindowMode { self.caption.mode.get().or(self.caption.local_mode.get()).unwrap_or_else(|| self.configured_window_mode()) }

    /// The property `РежимОсновногоОкнаКлиентскогоПриложения` of the configuration.
    #[must_use]
    pub fn configured_window_mode(&self) -> WindowMode {
        self.from_file("", "Configuration", "MainClientApplicationWindowMode").and_then(|name| WindowMode::named(&name)).unwrap_or_default()
    }

    /// The mode a person has chosen for the base on this computer; `None`: as the configuration says.
    pub fn set_local_window_mode(&self, mode: Option<WindowMode>) { self.caption.local_mode.set(mode) }

    /// `КлиентскоеПриложение.УстановитьРежимОсновногоОкна`: only until the window is there.
    pub(crate) fn set_window_mode(&self, value: &Value) -> Res {
        let named = match value { Value::Sys(kind, name) if **kind == *TYPE_NAME => WindowMode::named(name), _ => None };
        let mode = named.ok_or("Режим основного окна: нужно значение РежимОсновногоОкнаКлиентскогоПриложения")?;
        if self.caption.begun.get() { return Err("Режим основного окна меняют только в ПередНачаломРаботыСистемы".into()) }
        self.caption.mode.set(Some(mode));
        Ok(Value::Undefined)
    }

    /// `КлиентскоеПриложение.ПолучитьРежимОсновногоОкна`
    pub(crate) fn window_mode_value(&self) -> Value { Value::Sys(TYPE_NAME.into(), self.window_mode().names().0.into()) }
}
