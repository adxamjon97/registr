//! Plugins of the editor on the disk: which are installed, what they are let do, what a person has filled in for them.
use crate::bases;
use crate::icons;
use crate::look::Look;
use eframe::egui::Color32;
use registr::plugin::{self, About, Rights, When};
use registr::t;
use std::path::{Path, PathBuf};

/// Plugins that come with the editor; the first is the pattern of a new one.
pub const BUNDLED: [(&str, &str); 5] = [
    ("signature.bsl", include_str!("../plugins/signature.bsl")),
    ("snippets.bsl", include_str!("../plugins/snippets.bsl")),
    ("languages.bsl", include_str!("../plugins/languages.bsl")),
    ("samarkand.bsl", include_str!("../plugins/samarkand.bsl")),
    ("telegram.bsl", include_str!("../plugins/telegram.bsl")),
];
/// Letters must be seen on their ground at least this well.
const CONTRAST: f32 = 4.5;

/// An installed plugin. `given`: what the person has agreed to, not what the file asks for now.
#[derive(Clone, PartialEq, Debug)]
pub struct Installed { pub file: String, pub code: String, pub about: Result<About, String>, pub is_on: bool, pub given: Rights, /** Names and what is filled in. */ pub settings: Vec<(String, String)> }
impl Installed {
    /// The file has changed and asks for more than it was given.
    #[must_use]
    pub fn wants_more(&self) -> bool { self.about.as_ref().is_ok_and(|about| !about.rights.within(&self.given)) }
    /// Whether it may run now.
    #[must_use]
    pub fn works(&self) -> bool { self.is_on && self.about.is_ok() && !self.wants_more() }
    #[must_use]
    pub fn answers(&self, when: When) -> bool { self.works() && self.about.as_ref().is_ok_and(|about| about.calls.contains(&when.method())) }
    #[must_use]
    pub fn name(&self) -> &str { self.about.as_ref().map_or(self.file.as_str(), |about| about.name.as_str()) }
}

#[derive(Default)]
pub struct Store { folder: PathBuf, pub all: Vec<Installed> }
impl Store {
    /// The folder beside the list of bases.
    #[must_use]
    pub fn home() -> Self { Self::of(&bases::plugins()) }
    /// `folder`: files `.bsl`, `installed.txt` with what is switched on and allowed, `settings.txt` that only this person can read.
    #[must_use]
    pub fn of(folder: &Path) -> Self {
        let mut store = Self { folder: folder.into(), all: vec![] };
        store.renew();
        store
    }

    pub fn renew(&mut self) {
        let read = |name: &str| std::fs::read_to_string(self.folder.join(name)).unwrap_or_default();
        let settings = read("settings.txt");
        self.all = read("installed.txt").lines().filter_map(|line| {
            let mut parts = line.split('\t');
            let (file, is_on, given) = (parts.next()?.to_string(), parts.next()? == "1", Rights::read(parts.next().unwrap_or("")));
            let own = settings.lines().filter_map(|line| { let mut parts = line.splitn(3, '\t'); (parts.next()? == file).then_some((parts.next()?.to_string(), parts.next()?.to_string())) }).collect();
            let (code, about) = match std::fs::read_to_string(self.folder.join(&file)) {
                Ok(code) => { let about = plugin::about(&code); (code, about) }
                Err(why) => (String::new(), Err(why.to_string())),
            };
            Some(Installed { file, code, about, is_on, given, settings: own })
        }).collect();
    }
    fn keep(&self) -> Result<(), String> {
        let list: String = self.all.iter().map(|own| format!("{}\t{}\t{}\n", own.file, u8::from(own.is_on), own.given.text())).collect();
        let settings: String = self.all.iter().flat_map(|own| own.settings.iter().map(|(name, text)| format!("{}\t{name}\t{}\n", own.file, text.replace(['\t', '\n', '\r'], " ")))).collect();
        let put = |name: &str, text: &str| bases::keep(&self.folder.join(name), text).map_err(|why| why.to_string());
        put("installed.txt", &list)?;
        if settings.is_empty() && !self.folder.join("settings.txt").exists() { return Ok(()) }
        put("settings.txt", &settings)
    }

    #[must_use]
    pub fn at(&self, file: &str) -> Option<&Installed> { self.all.iter().find(|own| own.file == file) }

    /// Puts a plugin into the folder and lets it do what the person has agreed to.
    pub fn install(&mut self, file: &str, code: &str, given: Rights) -> Result<(), String> {
        let about = plugin::about(code)?;
        if !about.rights.within(&given) { return Err(t!("Плагину не дано то, что он просит").into()) }
        bases::keep(&self.folder.join(file), code).map_err(|why| why.to_string())?;
        let settings = self.at(file).map(|own| own.settings.clone()).unwrap_or_default();
        let new = Installed { file: file.into(), code: code.into(), about: Ok(about), is_on: true, given, settings };
        match self.all.iter().position(|own| own.file == file) { Some(at) => self.all[at] = new, None => self.all.push(new) }
        self.only_theme(file);
        self.keep()
    }
    /// A new text of a plugin that is there; it stays with what it was given.
    pub fn write(&mut self, file: &str, code: &str) -> Result<(), String> {
        bases::keep(&self.folder.join(file), code).map_err(|why| why.to_string())?;
        if let Some(own) = self.all.iter_mut().find(|own| own.file == file) { (own.code, own.about) = (code.into(), plugin::about(code)) }
        Ok(())
    }
    pub fn switch(&mut self, file: &str, is_on: bool) -> Result<(), String> {
        if let Some(own) = self.all.iter_mut().find(|own| own.file == file) { own.is_on = is_on }
        if is_on { self.only_theme(file) }
        self.keep()
    }
    pub fn fill(&mut self, file: &str, settings: Vec<(String, String)>) -> Result<(), String> {
        if let Some(own) = self.all.iter_mut().find(|own| own.file == file) { own.settings = settings }
        self.keep()
    }
    /// Takes a plugin away with its file and its settings.
    pub fn remove(&mut self, file: &str) -> Result<(), String> {
        self.all.retain(|own| own.file != file);
        let path = self.folder.join(file);
        if path.exists() { std::fs::remove_file(path).map_err(|why| why.to_string())? }
        self.keep()
    }
    /// A name no file has yet.
    #[must_use]
    pub fn free_name(&self, stem: &str) -> String {
        let names = std::iter::once(format!("{stem}.bsl")).chain((2..).map(|number| format!("{stem}-{number}.bsl")));
        names.into_iter().find(|name| !self.folder.join(name).exists() && !BUNDLED.iter().any(|own| own.0 == name)).unwrap_or_default()
    }

    /// One theme at a time for the dark window and one for the light.
    fn only_theme(&mut self, file: &str) {
        let Some(is_dark) = self.at(file).and_then(theme) else { return };
        for own in &mut self.all { if own.file != file && theme(own) == Some(is_dark) { own.is_on = false } }
    }
    /// Gives the window the colours of the themes that are on. What is wrong with them is told.
    pub fn dress(&self) -> Result<(), String> {
        let mut told = Ok(());
        for is_dark in [true, false] {
            let own = self.all.iter().find(|own| own.works() && theme(own) == Some(is_dark));
            let look = own.and_then(|own| own.about.as_ref().ok()).map(colors).transpose();
            crate::look::dress(is_dark, look.unwrap_or_else(|why| { told = Err(why); None }));
        }
        told
    }
}
fn theme(own: &Installed) -> Option<bool> { own.about.as_ref().ok().filter(|about| !about.colors.is_empty()).map(|about| about.is_dark) }

/// The icon a plugin has named, of those the editor has.
#[must_use]
pub fn icon(name: &str) -> &'static str {
    match name {
        "pencil" => icons::PENCIL, "text-cursor-input" => icons::TEXT_CURSOR_INPUT, "languages" => icons::LANGUAGES, "palette" => icons::PALETTE, "send" => icons::SEND, "globe" => icons::GLOBE,
        "wand-sparkles" => icons::WAND_SPARKLES, "sparkles" => icons::SPARKLES, "search" => icons::SEARCH, "database" => icons::DATABASE, "braces" => icons::BRACES, "table" => icons::TABLE_2, "zap" => icons::ZAP,
        _ => icons::PUZZLE,
    }
}

/// How well one colour is seen on another, as WCAG counts it.
fn contrast(one: Color32, two: Color32) -> f32 {
    let light = |color: Color32| {
        let part = |byte: u8| { let share = f32::from(byte) / 255.0; if share <= 0.040_45 { share / 12.92 } else { ((share + 0.055) / 1.055).powf(2.4) } };
        0.2126 * part(color.r()) + 0.7152 * part(color.g()) + 0.0722 * part(color.b())
    };
    let (one, two) = (light(one), light(two));
    (one.max(two) + 0.05) / (one.min(two) + 0.05)
}
/// The look of a theme: colours it does not name stay as they are.
fn colors(about: &About) -> Result<Look, String> {
    let mut look = if about.is_dark { crate::look::DARK } else { crate::look::LIGHT };
    for (name, text) in &about.colors {
        let number = text.strip_prefix('#').filter(|text| text.len() == 6).and_then(|text| u32::from_str_radix(text, 16).ok()).ok_or_else(|| t!("Цвет «{name}» пишется как #RRGGBB", name))?;
        let [_, red, green, blue] = number.to_be_bytes();
        let place = match name.as_str() {
            "фон" | "background" => &mut look.bg, "панель" | "panel" => &mut look.side, "линия" | "line" => &mut look.line, "текст" | "text" => &mut look.text, "пояснение" | "muted" => &mut look.muted,
            "выделение" | "selection" => &mut look.sel, "наведение" | "hover" => &mut look.hover, "акцент" | "accent" => &mut look.acc, "кнопка" | "button" => &mut look.main,
            "ошибка" | "error" => &mut look.err, "предупреждение" | "warning" => &mut look.warn,
            "ключевые слова" | "keywords" => &mut look.code[0], "строки" | "strings" => &mut look.code[1], "числа" | "numbers" => &mut look.code[2], "комментарии" | "comments" => &mut look.code[3],
            "функции" | "functions" => &mut look.code[4], "директивы" | "directives" => &mut look.code[5], "типы" | "types" => &mut look.code[6],
            _ => return Err(t!("Тема не знает цвета «{name}»", name)),
        };
        *place = Color32::from_rgb(red, green, blue);
    }
    let grounds = [look.bg, look.side];
    let letters = [look.text, look.muted, look.acc, look.err].into_iter().chain(look.code);
    let is_seen = letters.into_iter().all(|ink| contrast(ink, look.bg) >= CONTRAST) && grounds.iter().all(|ground| contrast(look.text, *ground) >= CONTRAST) && contrast(Color32::WHITE, look.main) >= CONTRAST;
    if is_seen { Ok(look) } else { Err(t!("В теме «{name}» есть буквы, которые плохо видны на фоне", name = about.name)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str) -> (Store, PathBuf) {
        let folder = std::env::temp_dir().join(format!("registr-studio-plugins-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        (Store::of(&folder), folder)
    }
    fn code_of(file: &str) -> &'static str { BUNDLED.iter().find(|own| own.0 == file).unwrap().1 }
    fn asked(file: &str) -> Rights { plugin::about(code_of(file)).unwrap().rights }

    #[test]
    fn what_is_installed_is_there_the_next_time() {
        let (mut store, folder) = store("kept");
        assert!(store.install("telegram.bsl", code_of("telegram.bsl"), Rights::default()).is_err(), "it asks for the network");
        store.install("telegram.bsl", code_of("telegram.bsl"), asked("telegram.bsl")).unwrap();
        store.fill("telegram.bsl", vec![("Токен бота".into(), "1:a\tb".into())]).unwrap();
        store.install("snippets.bsl", code_of("snippets.bsl"), asked("snippets.bsl")).unwrap();
        store.switch("snippets.bsl", false).unwrap();

        let again = Store::of(&folder);
        assert_eq!(again.all.iter().map(|own| (own.file.as_str(), own.works())).collect::<Vec<_>>(), [("telegram.bsl", true), ("snippets.bsl", false)]);
        assert_eq!(again.all[0].settings, [("Токен бота".to_string(), "1:a b".to_string())]);
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(folder.join("settings.txt")).unwrap().permissions()) & 0o777, 0o600, "the token is for this person only");

        store.remove("telegram.bsl").unwrap();
        assert!(!folder.join("telegram.bsl").exists() && !std::fs::read_to_string(folder.join("settings.txt")).unwrap().contains("1:a"));
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn a_file_that_asks_for_more_waits_for_a_new_word() {
        let (mut store, folder) = store("more");
        store.install("languages.bsl", code_of("languages.bsl"), asked("languages.bsl")).unwrap();
        store.write("languages.bsl", &code_of("languages.bsl").replace("Права: читает модуль", "Права: меняет модуль; интернет: api.example.ru")).unwrap();
        assert!(store.all[0].wants_more() && !store.all[0].works() && !store.all[0].answers(When::Pressed));
        assert_eq!((store.free_name("plugin"), store.free_name("languages")), ("plugin.bsl".into(), "languages-2.bsl".into()));
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn a_theme_gives_colours_that_can_be_read() {
        let own = plugin::about(code_of("samarkand.bsl")).unwrap();
        let look = colors(&own).unwrap();
        assert_eq!((look.bg, look.code[3], look.ctl), (Color32::from_rgb(0x14, 0x20, 0x2b), Color32::from_rgb(0x7f, 0x9f, 0xa8), crate::look::DARK.ctl));
        let with = |name: &str, color: &str| colors(&About { colors: vec![(name.into(), color.into())], is_dark: true, ..About::default() });
        assert!(with("текст", "#202020").is_err() && with("фон", "синий").is_err() && with("небо", "#000000").is_err());

        let (mut store, folder) = store("themes");
        store.install("one.bsl", code_of("samarkand.bsl"), Rights::default()).unwrap();
        store.install("two.bsl", code_of("samarkand.bsl"), Rights::default()).unwrap();
        assert_eq!(store.all.iter().map(|own| own.is_on).collect::<Vec<_>>(), [false, true], "one theme at a time");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
