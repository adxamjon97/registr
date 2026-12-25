//! A document as it will be printed: white pages of A4 with a header on each. The browser prints the same pages.
use crate::icons;
use crate::look::{Look, TEXT, bold, icon_button, main_button, plain_button, sans};
use crate::sheets::Draw;
use eframe::egui::{self, Align, Align2, Color32, Context, Id, Key, Layout, Modifiers, Rect, RichText, ScrollArea, Sense, Ui, pos2, vec2};
use registr::objects::Obj;
use registr::pages::{EDGE, Paged, turned};
use registr::sheet::{Data, sheet};
use registr::sheet_out;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

pub struct Preview { title: String, zoom: f32, pub error: String, /** Where the document was saved. */ saved: String, /** A file is being chosen: it waits for the person in its own thread. */ asked: Option<Receiver<Option<PathBuf>>>, paged: Paged, doc: Rc<Obj> }

fn pages_word(n: usize) -> &'static str { match (n % 10, n % 100) { (1, x) if x != 11 => "страница", (2..=4, x) if !(12..=14).contains(&x) => "страницы", _ => "страниц" } }

impl Preview {
    pub fn of(doc: Rc<Obj>, title: &str) -> Option<Preview> {
        let s = sheet(&doc)?;
        Some(Preview { title: title.into(), zoom: 0.8, error: String::new(), saved: String::new(), asked: None, paged: Paged::of(s, turned(s)), doc: doc.clone() })
    }
    fn turn(&mut self, wide: bool) { if self.paged.wide != wide { if let Some(s) = sheet(&self.doc) { self.paged = Paged::of(s, wide) } } }
    fn print(&mut self) {
        let pages: Vec<&Data> = self.paged.pages.iter().map(|p| &p.0).collect();
        self.error = open(&sheet_out::paper(&pages, &self.title, self.paged.wide, self.paged.scale)).err().unwrap_or_default();
    }
    /// Asks where to save the pages as PDF.
    fn ask(&mut self, ctx: &Context) {
        if self.asked.is_some() { return }
        let name = format!("{}.pdf", self.title.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], " "));
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || { let _ = tx.send(rfd::FileDialog::new().set_file_name(name).add_filter("PDF", &["pdf"]).save_file()); ctx.request_repaint() });
        self.asked = Some(rx);
    }
    fn save(&mut self, mut p: PathBuf) {
        if p.extension().is_none() { p.set_extension("pdf"); }
        (self.saved, self.error) = match std::fs::write(&p, registr::pdf::write(&self.paged, &self.title)) { Ok(()) => (format!("Сохранено: {}", p.display()), String::new()), Err(e) => (String::new(), format!("{}: {e}", p.display())) };
    }
    /// True: the person goes back.
    pub fn keys(&mut self, ctx: &Context) -> bool {
        let hit = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if hit(Modifiers::COMMAND, Key::P) { self.print() }
        if hit(Modifiers::COMMAND, Key::Minus) { self.zoom = (self.zoom - 0.1).max(0.3) }
        if hit(Modifiers::COMMAND, Key::Plus) || hit(Modifiers::COMMAND, Key::Equals) { self.zoom = (self.zoom + 0.1).min(2.0) }
        hit(Modifiers::NONE, Key::Escape)
    }
    pub fn draw(&mut self, ui: &mut Ui, l: &Look) -> bool {
        let mut back = false;
        if let Some(x) = &self.asked { match x.try_recv() { Ok(p) => { self.asked = None; if let Some(p) = p { self.save(p) } } Err(TryRecvError::Disconnected) => self.asked = None, Err(TryRecvError::Empty) => {} } }
        let n = self.paged.pages.len();
        egui::Frame::NONE.inner_margin(egui::Margin::symmetric(16, 8)).show(ui, |ui| ui.horizontal(|ui| {
            back = icon_button(ui, l, icons::ARROW_LEFT, "Назад Esc", false).clicked();
            ui.label(RichText::new(&self.title).font(bold(TEXT)));
            ui.label(RichText::new(format!("{n} {}, A4{}", pages_word(n), if self.paged.scale < 0.995 { format!(", масштаб {:.0}%", self.paged.scale * 100.0) } else { String::new() })).color(l.muted));
            if !self.error.is_empty() { ui.label(RichText::new(&self.error).color(l.err)); }
            if !self.saved.is_empty() { ui.label(RichText::new(&self.saved).color(l.muted)); }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if main_button(ui, l, icons::PRINTER, "Печать", "Ctrl+P").clicked() { self.print() }
                if plain_button(ui, l, icons::FILE_DOWN, "PDF", "Сохранить в файл PDF").clicked() { self.ask(ui.ctx()) }
                ui.add_space(8.0);
                if icon_button(ui, l, icons::ZOOM_IN, "Крупнее Ctrl++", false).clicked() { self.zoom = (self.zoom + 0.1).min(2.0) }
                ui.add_sized([44.0, 32.0], egui::Label::new(RichText::new(format!("{:.0}%", self.zoom * 100.0)).color(l.muted)));
                if icon_button(ui, l, icons::ZOOM_OUT, "Мельче Ctrl+−", false).clicked() { self.zoom = (self.zoom - 0.1).max(0.3) }
                ui.add_space(8.0);
                if icon_button(ui, l, icons::RECTANGLE_HORIZONTAL, "Альбомная", self.paged.wide).clicked() { self.turn(true) }
                if icon_button(ui, l, icons::RECTANGLE_VERTICAL, "Книжная", !self.paged.wide).clicked() { self.turn(false) }
            });
        }));
        let desk = if l.dark { Color32::from_rgb(0x14, 0x15, 0x16) } else { Color32::from_rgb(0xdf, 0xe1, 0xe3) };
        let (w, h) = self.paged.size();
        let (page, gap) = (vec2(w, h) * self.zoom, 24.0);
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, desk);
        ScrollArea::both().id_salt(Id::unique("preview")).auto_shrink(false).show_viewport(ui, |ui, view| {
            let (all, _) = ui.allocate_exact_size(vec2((page.x + 2.0 * gap).max(ui.available_width()), n as f32 * (page.y + gap) + gap), Sense::hover());
            let first = ((view.top() - gap) / (page.y + gap)).max(0.0) as usize;
            for (k, (d, lay)) in self.paged.pages.iter().enumerate().skip(first) {
                let r = Rect::from_min_size(pos2(all.center().x - page.x / 2.0, all.top() + gap + k as f32 * (page.y + gap)), page);
                if r.top() > ui.clip_rect().bottom() { break }
                ui.painter().rect_filled(r, 0.0, Color32::WHITE);
                let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                lay.draw(&p, d, 0, lay.rows(), r.min + vec2(EDGE, EDGE) * self.zoom, self.paged.scale * self.zoom, false);
                p.text(r.max - vec2(EDGE, EDGE / 2.0) * self.zoom, Align2::RIGHT_CENTER, format!("{} из {n}", k + 1), sans(10.7 * self.zoom), Color32::BLACK);
            }
        });
        back
    }
}
/// The page opens in the browser, which prints it.
fn open(text: &str) -> Result<(), String> {
    let p = std::env::temp_dir().join(format!("registr-print-{}-{}.html", std::process::id(), registr::value::now()));
    let mut f = std::fs::OpenOptions::new();
    // others on this computer must not read it
    #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; f.mode(0o600); }
    f.write(true).create_new(true).open(&p).and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes())).map_err(|e| format!("{}: {e}", p.display()))?;
    crate::launch::open(&p)
}
#[cfg(test)]
mod tests {
    use super::*;
    use registr::sheet::{Cell, Row, Sheet, Style};
    fn doc(rows: usize) -> Sheet {
        let style = Rc::new(Style { border: [Some(1); 4], ..Default::default() });
        let row = |t: String, level| Row { cells: [(0, Cell { text: t, style: style.clone(), ..Default::default() })].into(), height: Some(60.0), level, ..Default::default() };
        let mut d = Data::default();
        d.rows.push(Row { cells: [(0, Cell { text: "Отчёт".into(), ..Default::default() })].into(), height: Some(60.0), ..Default::default() });
        d.rows.push(row("Шапка".into(), None));
        d.rows.extend((0..rows).map(|k| row(format!("{k}"), Some((k % 10 != 0) as u8))));
        let s = Sheet::new(d);
        s.props.borrow_mut().insert("фиксациясверху", registr::value::Value::int(2));
        s
    }
    #[test]
    fn every_page_has_the_header_and_no_row_is_lost() {
        let s = doc(120);
        let p = Paged::of(&s, false);
        // 20 pixels a row, 1033 a page
        assert_eq!(p.pages.iter().map(|p| p.0.rows.len()).collect::<Vec<_>>(), [51, 51, 22]);
        assert_eq!((p.pages[1].0.rows[0].cells[&0].text.as_str(), p.pages[1].0.rows[1].cells[&0].text.as_str()), ("Шапка", "49"));
        // what is folded is not printed
        s.folded.borrow_mut().extend((0..12).map(|k| 2 + k * 10));
        assert_eq!(Paged::of(&s, true).pages.iter().map(|p| p.0.rows.len()).collect::<Vec<_>>(), [14]);
        let h = sheet_out::paper(&[&p.pages[0].0, &p.pages[1].0], "Отчёт", true, 0.5);
        assert!(h.contains("size:A4 landscape") && h.contains("zoom:0.500") && h.contains("2 из 2") && h.matches("Шапка").count() == 2);
    }
    #[test]
    fn the_pages_are_saved_as_pdf() {
        let mut p = Preview::of(Rc::new(Obj::Sheet(doc(120))), "Отчёт").unwrap();
        let to = std::env::temp_dir().join(format!("registr-preview-{}", std::process::id()));
        p.save(to.clone());
        let to = to.with_extension("pdf");
        let f = std::fs::read(&to).unwrap();
        assert!(p.error.is_empty() && p.saved.ends_with(".pdf") && f.starts_with(b"%PDF") && String::from_utf8_lossy(&f).contains("/Count 3/"));
        std::fs::remove_file(to).unwrap();
        p.save("/no such folder/x.pdf".into());
        assert!(p.saved.is_empty() && !p.error.is_empty());
    }
}
