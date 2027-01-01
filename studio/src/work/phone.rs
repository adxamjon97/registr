//! The window of a user on a phone: sections stand at the bottom, a list of things takes the whole screen. The mock-up is `docs/telefon.html`.
use super::*;
use crate::phone;

/// What lies over the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sheet { Section, All }
/// So many places are at the bottom, with the first page and the list of all.
const PLACES: usize = 4;
const HIGH: f32 = 56.0;
/// With a keyboard on the screen there is place only for the page.
const LEAST: f32 = 420.0;

impl Work {
    pub(super) fn is_phone(&self, ctx: &Context) -> bool { !self.view.mode.is_bare() && phone::is_phone(ctx) }
    /// A thing that is written now has its own button there.
    fn has_places(&self, ctx: &Context) -> bool {
        let is_thing = !self.over.is_empty() || matches!(self.page, Page::Form(_)) || self.preview.is_some() || self.pdf.is_some() || self.paper.is_some();
        (self.view.sheet.is_some() || !is_thing) && ctx.content_rect().height() > LEAST
    }
    /// Back from a list is the first page, as the button of a phone is understood; `true`: what lies over a page closes by Esc.
    pub(crate) fn goes_back(&mut self) -> bool {
        if self.view.sheet.take().is_some() { return false }
        let is_plain = self.over.is_empty() && self.asked.is_empty() && self.leave.is_none() && self.preview.is_none() && self.pdf.is_none() && self.paper.is_none() && !self.help && !self.helper.open;
        if !is_plain || !self.homed || matches!(self.page, Page::Form(_) | Page::Home(_) | Page::Start) { return true }
        self.to_home();
        false
    }
    pub(crate) fn is_first_page(&self, ctx: &Context) -> bool {
        self.view.sheet.is_none() && matches!(self.page, Page::Home(_) | Page::Start) && self.over.is_empty() && self.asked.is_empty() && self.leave.is_none() && !self.help && !self.helper.open && !fields::busy(ctx)
    }
    /// Where the person is, to see whether a press has led away.
    fn spot(&self) -> (usize, usize, usize, usize, std::mem::Discriminant<Page>) { (self.at, self.tabs.len(), self.over.len(), self.here(), std::mem::discriminant(&self.page)) }

    pub(super) fn places(&mut self, look: &Look, ui: &mut Ui) {
        if !self.has_places(&ui.ctx().clone()) { return }
        let frame = Frame::NONE.fill(look.side).inner_margin(Margin::symmetric(4, 4));
        Panel::bottom("places").exact_size(HIGH).show_separator_line(true).frame(frame).show(ui, |ui| {
            let sections = PLACES - 1 - usize::from(self.homed);
            let mut places: Vec<(&str, String, bool)> = vec![];
            let is_home = self.view.sheet.is_none() && matches!(self.page, Page::Home(_)) && self.over.is_empty();
            if self.homed { places.push((icons::HOUSE, t!("Главная").into(), is_home)) }
            let is_in = self.view.sheet == Some(Sheet::Section) || self.view.sheet.is_none() && !is_home && !matches!(self.page, Page::Log(_) | Page::Contact(_) | Page::Devices(_));
            places.extend(self.parts.iter().take(sections).enumerate().map(|(at, part)| (section_icon(&self.i, part), part.title.clone(), is_in && self.section == at)));
            places.push((icons::MENU, t!("Всё").into(), self.view.sheet == Some(Sheet::All)));
            let mut chosen = None;
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.columns(places.len(), |columns| for (at, (ui, (sign, words, is_on))) in columns.iter_mut().zip(&places).enumerate() {
                let (rect, answer) = ui.allocate_exact_size(vec2(ui.available_width(), HIGH - 8.0), Sense::click());
                let colour = if *is_on { look.acc } else { look.muted };
                icon(ui, pos2(rect.center().x, rect.top() + 14.0), sign, 20.0, colour);
                let wide = ui.painter().layout_no_wrap(words.clone(), sans(SMALL), colour).size().x.min(rect.width() - 6.0);
                text(ui, pos2(rect.center().x - wide / 2.0, rect.bottom() - 10.0), words, sans(SMALL), colour, wide + 0.5);
                look::focus(ui, &answer, look);
                if look::named(answer, egui::Role::Button, words).clicked() { chosen = Some(at) }
            });
            let Some(at) = chosen else { return };
            if self.homed && at == 0 { self.view.sheet = None; self.to_home() }
            else if at + 1 == places.len() { self.view.sheet = (self.view.sheet != Some(Sheet::All)).then_some(Sheet::All) }
            else { (self.section, self.view.sheet) = (at - usize::from(self.homed), Some(Sheet::Section)) }
        });
    }
    /// The list over the page; `false`: there is none.
    pub(super) fn sheet(&mut self, look: &Look, ui: &mut Ui) -> bool {
        let Some(sheet) = self.view.sheet else { return false };
        let before = self.spot();
        Frame::NONE.inner_margin(Margin::symmetric(8, 8)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            match sheet {
                Sheet::Section => self.sections(look, ui),
                Sheet::All => { ScrollArea::vertical().id_salt("all").auto_shrink(false).show(ui, |ui| self.all_places(look, ui)); }
            }
        });
        if self.spot() != before || self.help || self.extends.is_some() || self.helper.open || self.leave.is_some() { self.view.sheet = None; ui.ctx().request_repaint() }
        true
    }
    fn all_places(&mut self, look: &Look, ui: &mut Ui) {
        let (mut to, mut shut, mut section) = (None, None, None);
        if self.tabs.len() > 1 {
            caption(ui, look, t!("Открыто"));
            for at in 0..self.tabs.len() {
                let face = if at == self.at { self.face() } else { self.tabs[at].face.clone() };
                let name = face.names.last().cloned().unwrap_or_else(|| t!("Новая вкладка").into());
                let line = line(ui, look, Line { icon: face.icon, label: &name, on: at == self.at, ..Default::default() });
                if !self.pinned(at) {
                    let cross = egui::Rect::from_center_size(pos2(line.rect.right() - 18.0, line.rect.center().y), vec2(36.0, line.rect.height()));
                    let answer = ui.interact(cross, Id::unique(("phone shut", at)), Sense::click());
                    icon(ui, cross.center(), icons::X, 16.0, look.muted);
                    if look::named(answer, egui::Role::Button, &t!("Закрыть: {name}", name = name)).clicked() { shut = Some(at); continue }
                }
                if line.clicked() { to = Some(at) }
            }
        }
        caption(ui, look, t!("Разделы"));
        for (at, part) in self.parts.iter().enumerate() {
            if line(ui, look, Line { icon: section_icon(&self.i, part), label: &part.title, on: at == self.section, ..Default::default() }).clicked() { section = Some(at) }
        }
        caption(ui, look, t!("Программа"));
        self.low(look, ui);
        if let Some(at) = shut { self.close_tab(at) } else if let Some(at) = to { self.view.sheet = None; self.turn(at) }
        if let Some(at) = section { (self.section, self.view.sheet) = (at, Some(Sheet::Section)) }
    }
}
