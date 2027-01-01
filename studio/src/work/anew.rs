//! The program that the configurator has started begins anew when modules are saved: what was open comes back.
use super::*;

/// Links to what was open, a line for each; the one that was seen begins with `*`.
pub const RETURN: &str = "REGISTR_RETURN";

impl Work {
    /// The way back to what a tab shows.
    fn link_of(&self, page: &Page, over: &[Managed]) -> Option<String> {
        let thing = |value: Value| if let Value::Ref(meta, id) = value { (id != [0; 16]).then(|| self.i.link_to(meta, &id, "")) } else { None };
        if let Some(form) = over.last() { return self.i.main_value(&form.f).ok().and_then(|own| self.i.get(&own, "ссылка").ok()).and_then(thing) }
        match page {
            Page::Form(form) => self.i.get(form.object(), "ссылка").ok().and_then(thing).or_else(|| Some(self.i.link_to_list(form.meta))),
            Page::List(list) => Some(self.i.link_to_list(list.feed.meta)),
            Page::Balance(meta, _) | Page::Own(meta, _) => Some(self.i.link_to_list(*meta)),
            Page::Report(report) => Some(self.i.link_to_list(report.meta())),
            _ => None,
        }
    }
    fn open_links(&self) -> Vec<String> {
        let link = |tab: usize| if tab == self.at { self.link_of(&self.page, &self.over).map(|link| format!("*{link}")) } else { self.link_of(&self.tabs[tab].page, &self.tabs[tab].over) };
        (0..self.tabs.len()).filter_map(link).collect()
    }
    /// Lets everything go when nothing here waits for the person.
    pub fn begin_with_new_texts(&mut self, ctx: &egui::Context) {
        if !std::mem::replace(&mut self.hears_new_texts, true) {
            let window = ctx.clone();
            self.i.on_new_texts(move || window.request_repaint());
        }
        if self.quit || !self.i.has_new_texts() || !self.may_start_anew() { return }
        self.gather();
        let open: Vec<String> = std::iter::once(self.user.0.clone()).chain(self.open_links()).collect();
        self.i.begins_anew(&open);
        // the configuration is not asked: the person does not leave
        (self.sure, self.quit) = (true, true);
    }
    /// Opens what was open before.
    pub(super) fn open_again(&mut self, links: &str) {
        let mut seen = None;
        for link in links.lines() {
            // a list that is only looked at would give way to the next one
            if !self.bare() { self.beside_tab() }
            self.follow(link.trim_start_matches('*'));
            if link.starts_with('*') { seen = Some(self.at) }
        }
        if let Some(tab) = seen { self.turn(tab) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_open_comes_back() {
        let begin = || Work::open(Path::new("../examples/savdo"), ":memory:", "Проба", false, Login::Env).unwrap();
        let mut work = begin();
        let meta = |work: &Work, name: &str| work.i.cfg.objects.iter().position(|object| object.name == name).unwrap();
        let (units, goods) = (meta(&work, "Единицы"), meta(&work, "Товары"));
        work.go(units);
        work.visit(goods, true);
        work.turn(0);
        let links = work.open_links();
        assert_eq!(links, ["*e1cib/list/Справочник.Единицы", "e1cib/list/Справочник.Товары"]);

        let mut again = begin();
        again.open_again(&links.join("\n"));
        assert_eq!((again.here(), again.open_links()[again.open_links().len() - 2..].to_vec()), (units, links), "{}", again.note);
        assert!(!again.i.has_new_texts(), "nobody has started it");
    }
}
