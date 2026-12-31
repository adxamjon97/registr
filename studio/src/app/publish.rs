//! The page «Публикация» among the others: opening it, and what it is told of the open configuration.
use super::*;
use crate::publication::Panel;

impl App {
    pub(super) fn ask_publish_page(&mut self) {
        let Some(project) = self.project.clone() else { return };
        let from = self.place();
        let base = self.base.trim().to_string();
        let wake = self.ctx.clone();
        self.publication.get_or_insert_with(|| Panel::new(Arc::new(move || wake.request_repaint()))).take(&project, &base);
        let at = self.pages.iter().position(|page| matches!(page, Page::Publish)).unwrap_or_else(|| { self.pages.push(Page::Publish); self.pages.len() - 1 });
        self.select(at);
        (self.focus, self.reveal) = (None, true);
        self.came(from);
    }

    pub fn publish_page(&mut self, look: &crate::look::Look, ui: &mut eframe::egui::Ui) {
        let (Some(panel), Some(project)) = (&mut self.publication, &self.project) else { return };
        panel.take(project, self.base.trim());
        panel.draw(ui, look, self.base.trim());
    }
}
