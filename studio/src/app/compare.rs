//! The page «Сравнение» among the others: opening it, and what a merge does to the open configuration.
use super::*;
use crate::compare::{Act, Note, Panel};
use registr::merge::Links;

impl App {
    /// The page opens, or comes to the front with what was compared.
    pub(super) fn ask_compare_page(&mut self) {
        let Some(root) = self.project.as_ref().map(|p| p.source.xml.clone()) else { return };
        let from = self.place();
        match &mut self.compare { Some(p) if p.root == root => p.look(), x => { let wake = self.ctx.clone(); *x = Some(Panel::new(root, Arc::new(move || wake.request_repaint()))) } }
        let at = self.pages.iter().position(|p| matches!(p, Page::Compare)).unwrap_or_else(|| { self.pages.push(Page::Compare); self.pages.len() - 1 });
        self.select(at);
        (self.focus, self.reveal) = (None, true);
        self.came(from);
    }
    pub fn compare_page(&mut self, l: &crate::look::Look, ui: &mut eframe::egui::Ui) {
        let Some(p) = &mut self.compare else { return };
        match p.draw(ui, l) {
            None => {}
            Some(Act::Close) => self.close(self.cur, false),
            Some(Act::Reread) => self.reread_all(),
            Some(Act::Merge { links }) => self.merge_marked(links),
        }
    }
    /// The files have changed under the window: everything is read again.
    fn reread_all(&mut self) {
        self.load();
        self.look_at_git(None);
        self.past.doubt();
    }
    fn merge_marked(&mut self, links: Links) {
        let edt = self.project.as_ref().is_some_and(|p| p.source.form == Form::Edt);
        let dirty = self.dirty() > 0;
        let Some(p) = &mut self.compare else { return };
        // what is typed would be lost under the new text, or would write over it
        let why = if edt { t!("Объединение пишет в выгрузку XML, а это проект EDT: соедините его средствами git") } else if dirty { t!("Сначала сохраните изменения в открытых вкладках: Ctrl+Shift+S") } else { return p.merge(links) };
        p.note = Some(Note::Bad { text: why.into() });
    }
}
