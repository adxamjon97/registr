//! The builder of queries as a page: it takes a text from under the caret and puts it back as one step of the history.
use super::*;
use crate::builder::{Builder, Place};

impl App {
    /// The builder on the screen, with the file of its module.
    pub fn builder(&mut self) -> Option<(usize, &mut Builder)> { if let Page::Query(f, b) = self.pages.get_mut(self.cur)? { Some((*f, b)) } else { None } }
    /// Where the text of the builder goes; what was said last is more important.
    pub fn built_for(&mut self) -> Option<String> {
        if !self.status.is_empty() { return None }
        let p = self.project.clone()?;
        let (f, b) = self.builder()?;
        Some(t!("{module}, строка {n}", module = p.files[f].titled(&p.cfg), n = b.place.from.0 + 1))
    }
    /// The caret stands in the text of a query.
    pub fn at_query(&self) -> bool { self.doc().is_some_and(|(_, d)| Place::at(d.text.lines(), d.text.caret).is_some_and(|p| p.is_query())) }
    /// Opens the text under the caret, or an empty query for an empty place. What it cannot show by parts stays as it is, and the reason is told.
    pub(super) fn build_query(&mut self) {
        let Some((file, d)) = self.doc() else { return };
        let Some(place) = Place::here(d.text.lines(), d.text.caret) else { self.status = t!("Поставьте курсор в текст запроса или на пустую строку").into(); return };
        let same = |x: &Page| matches!(x, Page::Query(f, b) if *f == file && b.place.from == place.from && b.place.raw == place.raw);
        if let Some(i) = self.pages.iter().position(same) { return self.select(i) }
        let Some(p) = self.project.clone() else { return };
        match Builder::open(p.cfg.clone(), place) {
            Ok(mut b) => {
                // the page has a tree of its own; that of the configuration comes back after it
                if self.side == Some(Side::Tree) { b.side = self.side.take() }
                self.pages.push(Page::Query(file, Box::new(b))); self.status.clear(); self.select(self.pages.len() - 1)
            }
            Err(x) => self.status = t!("Конструктор не откроет этот запрос, текст не изменён: {x}", x),
        }
    }
    /// Before a page is drawn: what the builder was asked for in the last frame. The module is drawn at once then and takes the keyboard.
    pub fn built(&mut self) {
        let Some((_, b)) = self.builder() else { return };
        let (put, shut) = (b.soon == 1, std::mem::take(&mut b.shut));
        b.soon = b.soon.saturating_sub(1);
        if put { self.put_query(self.cur, false); } else if shut { self.close(self.cur, false) }
    }
    /// Puts the text into its module. `keep`: the page stays. `false`: nothing was written, and the reason is told.
    pub(super) fn put_query(&mut self, i: usize, keep: bool) -> bool {
        let (cur, Some(Page::Query(file, b))) = (self.cur, self.pages.get(i)) else { return true };
        if !b.bad.is_empty() && (b.dirty() || b.place.raw.is_empty()) { self.status = b.bad.clone(); return false }
        let (file, place, new) = (*file, b.place.clone(), b.dirty().then(|| b.place.written(&b.text)));

        self.jump(file, 0, 0);
        let Some(d) = self.doc_mut() else { return false };
        let at = place.find(d.text.lines());
        if new.is_some() && at.is_none() {
            self.select(i);
            self.status = t!("Этого текста в модуле больше нет: его изменили. Скопируйте запрос и вставьте сами").into();
            return false
        }
        if let Some(at) = &at {
            if let Some(new) = &new { d.text.put(at.from, at.to, new) }
            d.text.go(at.from.0 + 1, 1);
        }
        if let (Some(at), Some(new)) = (at, new) {
            // the quote of the new text is where the page finds it the next time
            let head = &new[..new.find('"').map_or(0, |n| n + 1)];
            let quote = match head.rsplit_once('\n') { Some((a, b)) => (at.from.0 + a.matches('\n').count() + 1, b.len()), None => (at.from.0, at.from.1 + head.len()) };
            let place = Place::at(d.text.lines(), quote);
            self.edited();
            self.complete.rows.clear();
            self.reveal = true;
            self.status = t!("Запрос вставлен в модуль. Ctrl+Z вернёт как было").into();
            if let (Some(Page::Query(_, b)), Some(p)) = (self.pages.get_mut(i), place) { b.placed(p) }
        }
        if keep { self.select(cur); return true }
        let module = self.cur;
        if let Page::Query(_, b) = self.pages.remove(i) { self.side = self.side.or(b.side) }
        self.select(if i < module { module - 1 } else { module });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Stand, stand};
    use super::*;
    use crate::builder::{What as Leaf, canvas, package::blocks};
    use registr::query_draft::{Join, Sum, Way};

    /// The module of `Продажа` with the caret at a line, counted from 1.
    fn at(name: &str, line: usize) -> Stand {
        let mut s = stand(name);
        let f = s.app.project.as_ref().unwrap().file("Документ.Продажа.ObjectModule").expect("no module");
        s.app.go(f, line, 5);
        s.turn();
        s
    }
    fn b(s: &mut Stand) -> &mut Builder { let t = s.app.status.clone(); s.app.builder().unwrap_or_else(|| panic!("no builder: {t}")).1 }
    fn put(s: &mut Stand) { b(s).soon = 1; s.turn() }
    fn set(s: &mut Stand, from: &str, to: &str) { let t = s.code().replace(from, to); let d = s.app.doc_mut().unwrap(); d.text = Text::new(&t); s.app.edited(); s.turn() }

    #[test]
    fn a_query_comes_back_as_it_was() {
        let mut s = at("query-same", 28);
        let was = s.code();
        assert!(s.app.at_query());
        s.key(CTRL_SHIFT, Key::Q);
        assert_eq!((b(&mut s).now.items.len(), b(&mut s).cur, b(&mut s).dirty(), b(&mut s).faults.len()), (2, 1, false, 0));
        put(&mut s);
        assert!(s.code() == was && s.app.pages.len() == 1 && !s.app.pages[0].dirty());
        assert_eq!(s.app.doc().unwrap().1.text.place().0, 24);
    }
    #[test]
    fn a_change_is_one_step_of_the_history() {
        let mut s = at("query-change", 35);
        let was = s.code();
        s.app.command(Cmd::Query);
        assert!(b(&mut s).edit(|q, p| { q.add_field(p, "О.Товар")?; q.add_test(p, "О.Товар <> &Кроме")?; let r = q.rows(p)[0].clone(); q.set_way(&r, Some(Way::Down)); Ok(()) }));
        put(&mut s);
        let now = s.code();
        // the first query keeps every letter, the lines keep their edge
        assert!(now.contains("\t\"ВЫБРАТЬ РАЗЛИЧНЫЕ\n\t|\tСтроки.Товар КАК Товар\n\t|ПОМЕСТИТЬ ВТ_Товары\n\t|ИЗ\n\t|\tДокумент.Продажа.Товары КАК Строки\n\t|ГДЕ\n\t|\tСтроки.Ссылка = &Ссылка\n\t|;\n\t|ВЫБРАТЬ\n"), "{now}");
        assert!(now.contains("КАК НеХватает,\n\t|  О.Товар КАК Товар\n") && now.contains("О.Товар <> &Кроме") && now.contains("УПОРЯДОЧИТЬ ПО\n\t|  Имя УБЫВ\";\n\tЗапрос.УстановитьПараметр(\"Ссылка\""), "{now}");
        assert!(s.app.pages.len() == 1 && s.app.pages[0].dirty());
        s.key(CTRL, Key::Z);
        assert_eq!(s.code(), was);
        assert!(!s.app.pages[0].dirty());
    }
    #[test]
    fn steps_of_the_page_go_back_too() {
        let mut s = at("query-back", 28);
        s.app.command(Cmd::Query);
        let was = b(&mut s).text.clone();
        // half of an expression is refused
        for x in ["О.Товар +", "+", "О.Товар, 1", "О.Товар ИЗ"] { assert!(!b(&mut s).edit(|q, p| q.add_field(p, x).map(|_| ())) && !b(&mut s).dirty(), "{x}") }
        b(&mut s).add_query(Some("ВТ_Товары".into()));
        assert!(b(&mut s).text.trim_end().ends_with("УНИЧТОЖИТЬ ВТ_Товары"));
        s.turn();
        s.key(CTRL, Key::Z);
        assert!(b(&mut s).text == was && !b(&mut s).dirty());
        s.key(CTRL_SHIFT, Key::Z);
        assert!(b(&mut s).dirty());
        // a change that is not put is asked about
        s.app.command(Cmd::CloseTab);
        assert!(matches!(s.app.ask, Ask::Close(1)));
        s.app.answer(Some(false));
        assert!(s.app.pages.len() == 1 && !s.app.pages[0].dirty());
    }
    #[test]
    fn what_is_not_understood_stays() {
        let mut s = at("query-refuse", 28);
        set(&mut s, "О.КоличествоОстаток < 0\"", "О.КоличествоОстаток < 0\n\t|{ГДЕ О.Товар}\"");
        let was = s.code();
        s.app.go(s.app.doc().unwrap().0, 28, 5);
        s.app.command(Cmd::Query);
        assert!(s.app.pages.len() == 1 && s.code() == was && s.app.status.contains("текст не изменён"), "{}", s.app.status);
        // other strings and statements are no queries
        let line = was.lines().position(|l| l.contains("УстановитьПараметр(\"Ссылка\"")).unwrap() + 1;
        for col in [2, 32] { s.app.go(s.app.doc().unwrap().0, line, col); s.app.command(Cmd::Query); assert!(s.app.pages.len() == 1 && s.app.status.contains("Поставьте курсор"), "{}", s.app.status) }
    }
    #[test]
    fn an_empty_line_takes_a_new_query() {
        let mut s = at("query-new", 28);
        set(&mut s, "\tДвижения.Записать();\n", "\tДвижения.Записать();\n\n");
        let was = s.code();
        let line = was.lines().position(|l| l.contains("Движения.Записать()")).unwrap() + 2;
        s.app.go(s.app.doc().unwrap().0, line, 1);
        s.app.command(Cmd::Query);
        // nothing is chosen: there is nothing to put
        put(&mut s);
        assert_eq!(s.app.pages.len(), 2);
        let x = b(&mut s);
        canvas::drop_leaf(x, &Leaf::Field("Справочник.Товары".into(), "Наименование".into()));
        canvas::drop_leaf(x, &Leaf::Field("РегистрНакопления.Остатки.Остатки".into(), "КоличествоОстаток".into()));
        assert!(x.shown().unwrap().links.len() == 1 && x.faults.is_empty(), "{} {:?}", x.text, x.faults.len());
        x.edit(|q, p| { q.parts[p].links[0].kind = Join::Left; let r = q.rows(p)[1].clone(); q.set_row(p, &r, &r.expr, Some(Sum::Sum)) });
        put(&mut s);
        let now = s.code();
        assert!(now.contains("\tДвижения.Записать();\n\tЗапрос = Новый Запрос();\n\tЗапрос.Текст =\n\t\"\n\t  |ВЫБРАТЬ\n") && now.contains("СГРУППИРОВАТЬ ПО\n") && now.contains("\n\t  |\";\n"), "{now}");
        // the module is laid out by the same rules: nothing is left to do
        assert!(s.app.status.contains("Ctrl+Z"));
        s.key(CTRL, Key::Z);
        assert_eq!(s.code(), was);
    }
    #[test]
    fn a_text_that_was_moved_is_found() {
        let mut s = at("query-moved", 28);
        s.app.command(Cmd::Query);
        b(&mut s).edit(|q, p| { q.parts[p].top = Some(5); Ok(()) });
        s.app.select(0);
        set(&mut s, "\tЗапрос = Новый Запрос;", "\t// выше\n\t// ещё выше\n\tЗапрос = Новый Запрос;");
        s.app.select(1);
        put(&mut s);
        assert!(s.code().contains("ВЫБРАТЬ ПЕРВЫЕ 5") && s.code().contains("ещё выше\n") && s.app.pages.len() == 1, "{}", s.app.status);

        // another one was typed there meanwhile: nothing is overwritten, the page stays
        s.app.go(s.app.doc().unwrap().0, 30, 5);
        s.app.command(Cmd::Query);
        b(&mut s).edit(|q, p| { q.parts[p].top = Some(7); Ok(()) });
        s.app.select(0);
        set(&mut s, "ВТ_Товары", "ВТ_Другие");
        let was = s.code();
        s.app.select(1);
        put(&mut s);
        assert!(b(&mut s).dirty() && s.app.status.contains("больше нет"), "{}", s.app.status);
        s.app.select(0);
        assert_eq!(s.code(), was);
    }
    #[test]
    fn save_puts_and_keeps_the_page() {
        let mut s = at("query-save", 28);
        s.app.command(Cmd::Query);
        b(&mut s).edit(|q, p| { q.parts[p].top = Some(5); Ok(()) });
        s.turn();
        s.key(CTRL, Key::S);
        assert!(!b(&mut s).dirty() && s.app.pages.len() == 2 && s.app.pages.iter().all(|p| !p.dirty()));
        let p = s.app.project.clone().unwrap();
        let Page::Query(f, _) = &s.app.pages[1] else { panic!() };
        assert!(std::fs::read_to_string(&p.files[*f].path).unwrap().contains("ВЫБРАТЬ ПЕРВЫЕ 5"));
        // the same place opens the same page, and the next change finds it
        b(&mut s).edit(|q, p| { q.parts[p].top = None; Ok(()) });
        put(&mut s);
        assert!(s.app.pages.len() == 1 && !s.code().contains("ПЕРВЫЕ 5"));
    }
    #[test]
    fn unions_and_inner_queries_are_built() {
        let mut s = at("query-union", 28);
        s.app.command(Cmd::Query);
        let x = b(&mut s);
        x.edit(|q, _| { let p = q.add_part(); q.parts[p].all = true; Ok(()) });
        x.part = 1;
        canvas::drop_leaf(x, &Leaf::Table("Справочник.Товары".into()));
        assert_eq!(x.shown().unwrap().sources.len(), 1);
        x.edit(|q, p| { let r = q.rows(p)[0].clone(); q.set_row(p, &r, "Товары.Наименование", None) });
        assert!(x.text.contains("ОБЪЕДИНИТЬ ВСЕ") && x.text.contains("Товары.Наименование") && x.faults.is_empty(), "{}", x.text);
        for _ in 0..2 { s.turn() }
        put(&mut s);
        assert!(s.code().contains("\t|ОБЪЕДИНИТЬ ВСЕ\n"));
    }
    #[test]
    fn the_map_shows_who_reads_whom() {
        let read = |t: &str| blocks(&registr::query_draft::Batch::read(t).unwrap());
        let one = "ВЫБРАТЬ Т.Ссылка КАК С ПОМЕСТИТЬ А ИЗ Справочник.Товары КАК Т;";
        let v = read(&format!("{one} ВЫБРАТЬ 1 КАК Н ПОМЕСТИТЬ Б; ВЫБРАТЬ А.С ИЗ А КАК А ГДЕ 1 В (ВЫБРАТЬ Б.Н ИЗ Б КАК Б); УНИЧТОЖИТЬ А; ВЫБРАТЬ А.С ИЗ А КАК А"));
        assert_eq!(v.iter().map(|b| (b.level, b.reads.clone())).collect::<Vec<_>>(), [(0, vec![]), (0, vec![]), (1, vec![0, 1]), (2, vec![0]), (0, vec![])]);
        assert!(v[..4].iter().all(|b| b.lacks.is_empty()) && v[4].lacks == ["А"]);
    }
    #[test]
    fn every_state_is_drawn_in_both_themes() {
        let mut s = at("query-draw", 28);
        s.app.command(Cmd::Query);
        for dark in [true, false] {
            s.app.dark = dark;
            for map in [false, true] { b(&mut s).map = map; s.turn() }
            b(&mut s).map = false;
            // there is no base yet: the page says so and does not make one
            let (ctx, base) = (s.app.ctx.clone(), s.app.base.clone());
            b(&mut s).run(&ctx, &base);
            let t = Instant::now();
            while b(&mut s).trial.runs() { s.turn(); assert!(t.elapsed() < Duration::from_secs(20)); std::thread::sleep(Duration::from_millis(5)) }
            assert!(matches!(&b(&mut s).trial.done, Some(Err(x)) if x.contains("F5")) && !Path::new(&base).exists());
            s.turn();
        }
    }
    /// How fast it is where there are thousands of objects; `REGISTR_CFG` names the dump.
    #[test]
    #[ignore]
    fn a_large_configuration() {
        let cfg = Arc::new(registr::meta::load(Path::new(&std::env::var("REGISTR_CFG").unwrap())).unwrap());
        let lines: Vec<String> = "\tЗ = \"ВЫБРАТЬ\n\t|\tТ.Ссылка КАК Ссылка\n\t|ИЗ\n\t|\tСправочник.Пользователи КАК Т\";".lines().map(String::from).collect();
        let time = |what: &str, f: &mut dyn FnMut()| { let t = Instant::now(); f(); println!("{what}: {:?}", t.elapsed()) };
        let mut b = None;
        time("open", &mut || b = Some(Builder::open(cfg.clone(), Place::at(&lines, (1, 4)).unwrap()).unwrap()));
        let b = b.as_mut().unwrap();
        time("change", &mut || assert!(b.edit(|q, p| q.add_field(p, "Т.Наименование").map(|_| ()))));
        time("all registers", &mut || { for k in [registr::meta::Kind::Info, registr::meta::Kind::Catalog] { b.unfold(k.title()) } });
        for t in ["с", "ссыл", "Пользователь"] { time(&format!("find {t}"), &mut || { b.find = t.into(); b.grow(); print!("{} ", b.tree.len()) }) }
        time("again", &mut || b.grow());
        time("change while it is sought", &mut || assert!(b.edit(|q, p| q.add_field(p, "Т.Код").map(|_| ()))));
    }
}
