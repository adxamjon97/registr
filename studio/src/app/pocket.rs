//! The page «Сборка для телефона» among the others.
use super::*;
use crate::pocket::Panel;

impl App {
    pub(super) fn ask_pocket_page(&mut self) {
        if self.project.is_none() { return }
        let from = self.place();
        let at = self.pages.iter().position(|page| matches!(page, Page::Pocket)).unwrap_or_else(|| { self.pages.push(Page::Pocket); self.pages.len() - 1 });
        self.select(at);
        (self.focus, self.reveal) = (None, true);
        self.came(from);
    }

    pub fn pocket_page(&mut self, look: &crate::look::Look, ui: &mut eframe::egui::Ui) {
        let Some(project) = &self.project else { return };
        let wake = self.ctx.clone();
        let panel = self.pocket.get_or_insert_with(|| Panel::new(Arc::new(move || wake.request_repaint())));
        panel.take(&project.root, &project.root, &project.name);
        panel.draw(ui, look, self.base.trim());
    }
}
