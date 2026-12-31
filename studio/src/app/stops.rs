//! Points of the open configuration: putting, changing and sending them to the program; stops at errors and at the caret.
use super::*;
use crate::look::{self, Look};
use crate::stops::{Act, Mark, Marking};
use eframe::egui::{self, Pos2};
use registr::debug::{Point, Stops};

impl App {
    /// The nearest line with a statement, from `l` down: a point stands only there.
    fn near(&mut self, l: usize) -> Option<usize> {
        let p = self.project.clone()?;
        let (f, d) = self.doc()?;
        let near = match registr::parser::parse_module("", &d.text.text(), &p.context(f)) {
            Ok(m) => registr::parser::stop_lines(&m).range(l as u32..).next().map(|x| *x as usize),
            Err(_) => Some(l),
        };
        if near.is_none() { self.status = t!("Ниже этой строки нет операторов").into() }
        near
    }

    /// Puts a point at the line or takes it away.
    pub fn point(&mut self, l: usize) {
        let Some(name) = self.name() else { return };
        self.marking = None;
        if self.points.get_mut(&name).and_then(|m| m.remove(&l)).is_none() {
            let Some(l) = self.near(l) else { return };
            self.points.entry(name).or_default().entry(l).or_default();
        }
        self.send_points();
    }

    /// The window of a point. By the keys (`at` is not known) a point is put when there is none; by the mouse it is a menu.
    pub fn ask_point(&mut self, l: usize, at: Option<Pos2>) {
        let Some(name) = self.name() else { return };
        let mark = self.points.get(&name).and_then(|m| m.get(&l)).cloned();
        if mark.is_none() && at.is_none() { return self.new_point(l, None) }

        if mark.is_some() { self.focus = Some("point-when") }
        self.marking = Some(Marking::new(name, l, at, mark));
    }

    fn new_point(&mut self, l: usize, at: Option<Pos2>) {
        let (Some(name), Some(l)) = (self.name(), self.near(l)) else { return };
        let mark = self.points.entry(name.clone()).or_default().entry(l).or_default().clone();
        self.focus = Some("point-when");
        self.marking = Some(Marking::new(name, l, at, Some(mark)));
        self.send_points();
    }

    pub fn point_window(&mut self, l: &Look, ctx: &Context) {
        let Some(act) = self.marking.as_mut().and_then(|m| m.draw(l, ctx)) else { return };
        let Some(m) = self.marking.take() else { return };
        ctx.request_repaint();
        self.focus = Some("code");

        match act {
            Act::Close => {}
            Act::Save(x) => self.change_point(&m, |p| *p = x),
            Act::Off => self.change_point(&m, |p| p.off = !p.off),
            Act::Point => self.point(m.line),
            Act::When => self.new_point(m.line, m.at),
            Act::RunTo => self.run_to(m.line),
        }
    }

    fn change_point(&mut self, m: &Marking, f: impl FnOnce(&mut Mark)) {
        if let Some(p) = self.points.get_mut(&m.module).and_then(|x| x.get_mut(&m.line)) { f(p) }
        self.send_points();
    }

    /// Goes on until this line; without a program starts one.
    pub(super) fn run_to(&mut self, l: usize) {
        let (Some(name), Some(l)) = (self.name(), self.near(l)) else { return };
        self.until = Some((name, l));
        self.send_points();
        if self.stopped() || self.session.is_none() { self.run_or_go() }
    }

    /// All that the program has to stop at. The line of `run_to` goes instead of a point that stands there.
    pub(super) fn stops(&self) -> Stops {
        let until = self.until.as_ref();
        let own = self.points.iter().flat_map(|(n, m)| m.iter().map(move |(l, p)| (n, l, p)));
        let own = own.filter(|(n, l, p)| !p.off && until.is_none_or(|u| (&u.0, &u.1) != (*n, *l)));
        let points = own.map(|(n, l, p)| Point { module: n.clone(), line: *l as u32, when: p.when.clone(), nth: p.nth, say: p.say.clone() });
        let once = until.map(|(n, l)| Point { module: n.clone(), line: *l as u32, ..Point::default() });

        Stops { points: points.chain(once).collect(), faults: self.faults.then(|| self.fault_text.trim().to_string()) }
    }

    pub(super) fn send_points(&self) { if let Some(s) = &self.session { s.link.points(self.stops()) } }

    /// The switch of stops at errors in the bar, with the text they may be chosen by.
    pub fn faults_button(&mut self, l: &Look, ui: &mut egui::Ui) {
        let b = look::icon_button(ui, l, icons::CIRCLE_ALERT, t!("Останавливаться при ошибке"), self.faults);
        let mut changed = false;
        egui::Popup::menu(&b).width(320.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            changed |= look::check(ui, l, &mut self.faults, t!("Останавливаться при ошибке"), l.text).changed();
            ui.add_space(4.0);
            changed |= look::field(ui, l, "fault-text", t!("Только ошибки с этим текстом"), &mut self.fault_text).changed();
        });
        if changed { self.send_points() }
    }
}
