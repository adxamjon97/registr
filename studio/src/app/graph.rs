//! The page «Граф» among the others.
use super::*;
use crate::graph_view::Out;

impl App {
    pub(super) fn go_graph(&mut self) {
        let from = self.place();
        let at = self.pages.iter().position(|page| matches!(page, Page::Graph)).unwrap_or_else(|| { self.pages.push(Page::Graph); self.pages.len() - 1 });
        self.select(at);
        self.focus = None;
        self.came(from);
    }

    /// Whether the graph is on the screen.
    pub fn on_graph(&self) -> bool { !self.setting_seen && matches!(self.pages.get(self.cur), Some(Page::Graph)) }

    pub fn graph_page(&mut self, look: &crate::look::Look, ui: &mut eframe::egui::Ui) {
        let Some(project) = self.project.clone() else { return };
        self.graph.take(&project, ui.ctx());
        match self.graph.draw(ui, look) {
            Some(Out::Object(object)) => self.go_object(object),
            Some(Out::Module(module)) => self.go(module, 0, 0),
            None => {}
        }
    }
}
