//! The page «HTTP-сервисы» among the others: opening it, and going to the function of a row.
use super::*;
use crate::endpoints::{Out, Panel};
use crate::modules::service_module;

impl App {
    pub(super) fn ask_endpoints_page(&mut self) {
        let Some(project) = self.project.clone() else { return };
        let from = self.place();
        let base = self.base.trim().to_string();
        let wake = self.ctx.clone();
        self.endpoints.get_or_insert_with(|| Panel::new(Arc::new(move || wake.request_repaint()))).take(&project, &base);
        let at = self.pages.iter().position(|page| matches!(page, Page::Endpoints)).unwrap_or_else(|| { self.pages.push(Page::Endpoints); self.pages.len() - 1 });
        self.select(at);
        (self.focus, self.reveal) = (None, true);
        self.came(from);
    }

    pub fn endpoints_page(&mut self, look: &crate::look::Look, ui: &mut eframe::egui::Ui) {
        let (Some(panel), Some(project)) = (&mut self.endpoints, &self.project) else { return };
        panel.take(project, self.base.trim());
        let server = self.publication.as_ref().map_or_else(|| "http://localhost:8080".into(), crate::publication::Panel::outside);
        match panel.draw(ui, look, &server) {
            Some(Out::Open { service, line }) => self.go_service(&service, line),
            Some(Out::Make { service, handler }) => self.make_handler(&service, &handler),
            None => {}
        }
    }

    fn go_service(&mut self, service: &str, line: usize) {
        match self.project.as_ref().and_then(|project| project.file(&service_module(service))) {
            Some(file) => { self.go(file, line, 1); self.focus = Some("code") }
            None => self.status = t!("У сервиса {name} нет модуля", name = service),
        }
    }

    /// The function goes to the end of the module and is not saved: a person looks at it first.
    fn make_handler(&mut self, service: &str, handler: &str) {
        self.go_service(service, 0);
        let is_there = self.name().is_some_and(|name| name == service_module(service));
        let Some(doc) = self.doc_mut().filter(|_| is_there) else { return };
        let old = doc.text.text();
        let gap = if old.trim().is_empty() { "" } else { "\n" };
        let code = format!("{gap}\nФункция {handler}(Запрос)\n\n\tОтвет = Новый HTTPСервисОтвет(200);\n\tВозврат Ответ;\n\nКонецФункции\n");
        let last = doc.text.lines().len();
        doc.text.go(last, usize::MAX);
        doc.text.insert(if old.ends_with('\n') || old.is_empty() { &code[1..] } else { &code });
        self.edited();
        self.reveal = true;
    }
}
