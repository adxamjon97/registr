//! Navigation links: where they lead, how they are copied, and the dialog that asks for one.
use super::*;
use crate::input::Dialog;
use registr::links::Goal;

/// A page of the world outside is for the browser of the system. The address goes to it as it is, no shell reads it.
fn browse(url: &str) -> std::io::Result<()> {
    use std::process::{Command, Stdio};
    let mut c = if cfg!(windows) { let mut c = Command::new("rundll32"); c.arg("url.dll,FileProtocolHandler"); c } else { Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }) };
    let mut p = c.arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    // somebody has to wait for it, but not the window
    std::thread::spawn(move || { let _ = p.wait(); });
    Ok(())
}
/// A link as others take it: the base stands before it, as in 1C.
fn whole(base: &str, link: &str) -> String {
    match base.split_once("://") {
        Some((_, r)) => format!("e1c://server/{}#{link}", r.rsplit_once('@').map_or(r, |r| r.1).split('?').next().unwrap_or("")),
        None if base.is_empty() || base == ":memory:" => link.into(),
        None => { let p = std::fs::canonicalize(base).map_or(base.to_string(), |p| p.to_string_lossy().into_owned()); format!("e1c://filev/{}#{link}", p.trim_start_matches(r"\\?\").trim_start_matches('/').replace(":\\", "/").replace('\\', "/")) }
    }
}
fn looks(t: &str) -> bool { let t = t.trim(); !t.contains('\n') && t.chars().count() < 2000 && (t.contains("e1cib/") || t.starts_with("http://") || t.starts_with("https://")) }

impl Work {
    /// Goes where a link leads, or says why it does not.
    pub(super) fn follow(&mut self, link: &str) {
        match self.i.goal(link) {
            Ok(Goal::Thing(m, id)) => if self.tab_of((m, id)) { self.reach = true } else { self.to_recent((m, id), false) },
            Ok(Goal::Section(m)) => self.visit(m, false),
            Ok(Goal::Form(name)) => self.open_form(&name),
            Ok(Goal::Web(url)) => if cfg!(test) { self.note = t!("Браузер: {url}", url) } else if let Err(x) = browse(&url) { self.note = t!("Не открылся браузер: {x}. Адрес: {url}", x, url) },
            Err(x) => self.note = x,
        }
    }
    /// The thing is open already: it is only shown.
    fn tab_of(&mut self, x: Obj) -> bool {
        let of = |i: &Interp, w: &Managed| i.main_value(&w.f).ok().and_then(|v| if let Value::Obj(o) = &v { if let registr::objects::Obj::Data(d) = &**o { Some((d.meta, d.id.get())) } else { None } } else { None }) == Some(x);
        self.over.last().is_some_and(|w| of(&self.i, w))
    }
    pub(super) fn copy_link(&mut self, ctx: &Context, link: &str) { ctx.copy_text(whole(&self.base, link)); self.note = t!("Ссылка скопирована. Shift+F11 откроет её в другом окне").into() }
    /// Shift+F11.
    pub(super) fn ask_link(&mut self, ctx: &Context, t: &str) {
        let f = registr::meta::std_field(t!("Ссылка"), registr::meta::Ty { str: Some(0), ..Default::default() });
        self.jump = Some(Box::new(Dialog::new(&self.i, registr::input::Input { title: t!("Перейти по ссылке").into(), kinds: vec![(String::new(), f)], at: 0, value: Value::str(t), lines: false })));
        // a link that is on the clipboard is there at once
        if t.is_empty() { ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste) }
    }
    /// The dialog is over everything; true: it is there.
    pub(super) fn jumping(&mut self, l: &Look, ctx: &Context) -> bool {
        let Some(d) = &mut self.jump else { return false };
        if let Some(v) = d.draw(ctx, l, &self.i) { self.jump = None; if let Value::Str(t) = &v { if !t.trim().is_empty() { self.follow(&t.clone()) } } ctx.request_repaint() }
        true
    }
    /// What the clipboard gives to a dialog that has just opened.
    pub(super) fn jump_paste(&mut self, ctx: &Context) {
        if self.jump.is_none() { return }
        let Some(t) = ctx.input(|k| k.events.iter().find_map(|e| if let egui::Event::Paste(s) = e { Some(s.trim().to_string()) } else { None })) else { return };
        if looks(&t) { ctx.input_mut(|k| k.events.retain(|e| !matches!(e, egui::Event::Paste(_)))); self.ask_link(ctx, &t) }
        else if self.jump.as_ref().is_some_and(|d| d.empty()) && !ctx.input(|k| k.modifiers.command) { ctx.input_mut(|k| k.events.retain(|e| !matches!(e, egui::Event::Paste(_)))) }
    }
}
#[cfg(test)]
mod tests {
    use super::whole;
    #[test]
    fn a_link_tells_its_base_but_no_password() {
        assert_eq!(whole("postgres://ali:secret@srv:5432/savdo?x=1", "e1cib/list/Документ.Заказ"), "e1c://server/srv:5432/savdo#e1cib/list/Документ.Заказ");
        assert_eq!(whole(":memory:", "e1cib/x"), "e1cib/x");
        assert_eq!(whole("D:\\Base\\b.db", "e1cib/x"), "e1c://filev/D/Base/b.db#e1cib/x");
    }
}
