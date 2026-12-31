//! The language that words of the code are shown in: the file keeps its own, only what was changed on the screen is written anew.
use crate::app::{App, Doc, Page};
use crate::project::Text as Disk;
use crate::text::Text;
use registr::tongue::{self, Own, Tongue, View};

/// What an editor shows of a file that is in another language.
pub struct Seen { view: View, own: Own, /** What stands in the editor when nothing is changed. */ text: String }

/// The language of a module.
pub fn of(text: &str) -> Tongue { if tongue::uzbek(text).is_some() { Tongue::Uzbek } else { Tongue::of(text) } }

pub const ALL: [(Tongue, &str); 3] = [(Tongue::Uzbek, "Özbekça"), (Tongue::Russian, "Русский"), (Tongue::English, "English")];

impl Seen {
    /// `None`: the file is in this language already.
    fn new(text: &str, wanted: Option<Tongue>, own: &Own) -> Option<Box<Seen>> {
        let view = wanted.filter(|wanted| *wanted != of(text)).map(|wanted| View::open(text, wanted, own))?;
        Some(Box::new(Seen { text: view.text(), view, own: own.clone() }))
    }
}

impl Doc {
    pub fn open(disk: Disk, wanted: Option<Tongue>, own: &Own) -> Doc {
        let mut doc = Doc::plain(disk);
        doc.take(wanted, own);
        doc
    }

    /// The text of the disk in the language that is wanted; what was typed is gone.
    fn take(&mut self, wanted: Option<Tongue>, own: &Own) {
        self.seen = Seen::new(&self.disk().text, wanted, own);
        let text = self.kept().to_string();
        self.show(&text);
    }

    /// What stands in the editor when nothing is changed.
    pub fn kept(&self) -> &str { self.seen.as_ref().map_or(&self.disk().text, |seen| &seen.text) }

    /// The text for the file.
    pub fn file_text(&self) -> String {
        let text = self.text.text();
        match &self.seen { Some(seen) => seen.view.back(&text, &seen.own), None => text }
    }

    /// Puts a text of the file into the editor, as one step that may be undone.
    pub fn put_file_text(&mut self, text: &str) {
        let shown = match &self.seen { Some(seen) => tongue::translate(text, of(text), seen.view.tongue, &seen.own), None => text.to_string() };
        self.text.act(crate::text::Do::All, false);
        self.text.insert(&shown);
    }

    /// The same module in another language; what is typed stays, the steps of the history do not.
    fn turn(&mut self, wanted: Option<Tongue>, own: &Own) {
        let (place, typed) = (self.text.place(), self.dirty.then(|| self.file_text()));
        self.take(wanted, own);
        if let Some(typed) = typed {
            let shown = match &self.seen { Some(seen) => tongue::translate(&typed, of(&typed), seen.view.tongue, &seen.own), None => typed };
            self.text = Text::new(&shown);
        }
        self.dirty = !self.text.is(self.kept());
        self.text.go(place.0, place.1);
    }

    /// After a saving: the text of the editor is that of the file.
    pub fn saved(&mut self) {
        if let Some(seen) = self.seen.take() {
            let text = self.disk().text.clone();
            self.seen = Seen::new(&text, Some(seen.view.tongue), &seen.own);
            // a word may have come back in other letters: the editor shows the file as it is
            let place = self.text.place();
            if !self.text.is(self.kept()) { let text = self.kept().to_string(); self.show(&text); self.text.go(place.0, place.1) }
        }
        self.dirty = false;
    }
}

impl App {
    /// Names of the common modules: their methods are not words of the language.
    pub fn own_names(&self) -> Own {
        let modules = self.project.iter().flat_map(|project| project.files.iter().filter(|file| file.common()).map(|file| file.title.to_lowercase())).collect();
        Own { modules, ..Own::default() }
    }

    /// The language that the module on the screen is shown in.
    pub fn shown_tongue(&self) -> Option<Tongue> { self.doc().map(|(_, doc)| doc.seen.as_ref().map_or_else(|| of(&doc.disk().text), |seen| seen.view.tongue)) }

    pub fn set_tongue(&mut self, wanted: Tongue) {
        if self.shown_tongue() == Some(wanted) { return }
        self.sight.tongue = Some(wanted);
        let own = self.own_names();
        // a map of a business process writes its code itself: its module stays as in the file
        let of_maps: Vec<usize> = self.pages.iter().filter_map(|page| if let Page::Scheme(_, scheme) = page { Some(scheme.file) } else { None }).collect();
        for page in &mut self.pages { if let Page::Module(file, doc) = page { doc.turn(Some(wanted).filter(|_| !of_maps.contains(file)), &own) } }
        self.complete.rows.clear();
        self.keep_sight();
        self.reveal = true;
        self.status = t!("Файл остаётся на своём языке, меняется только вид").into();
    }

    /// Modules of open maps are shown as they are in the file.
    pub fn plain_code(&mut self, file: usize) {
        let own = self.own_names();
        for page in &mut self.pages { if let Page::Module(other, doc) = page { if *other == file && doc.seen.is_some() { doc.turn(None, &own) } } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(text: &str) -> Doc { Doc::open(Disk { text: text.into(), bom: false, crlf: false }, Some(Tongue::Uzbek), &Own::default()) }

    #[test]
    fn the_file_keeps_its_language() {
        let file = "Процедура А()\n\tесли Б Тогда В(); КонецЕсли;\nКонецПроцедуры\n";
        let mut one = doc(file);
        assert_eq!(one.text.text(), "Amal А()\n\tAgar Б Unda В(); AgarTamom;\nAmalTamom\n", "shown in Uzbek");
        assert_eq!((one.file_text().as_str(), one.dirty), (file, false), "nothing is changed");
        one.text.go(3, 1);
        one.text.insert("  Qaytar;\n");
        one.dirty = true;
        assert_eq!(one.file_text(), file.replace("КонецПроцедуры", "  Возврат;\nКонецПроцедуры"), "the new line is in Russian, the others keep their letters");
        one.turn(Some(Tongue::English), &Own::default());
        assert!(one.dirty && one.text.text().contains("  Return;\nEndProcedure"), "what is typed goes to another language: {}", one.text.text());
        one.turn(None, &Own::default());
        assert!(one.dirty && one.text.text().contains("  Возврат;\nКонецПроцедуры"), "and to that of the file");
    }
}
