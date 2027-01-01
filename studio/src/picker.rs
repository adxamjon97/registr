//! Files a module asks for: `ДиалогВыбораФайла`, `НачатьПомещениеФайла`. The dialog of the system has its own thread, so the window goes on.
use eframe::egui::Context;
use registr::later::Files;
use registr::value::Value;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

#[derive(Default)]
pub struct Picker { asked: Vec<(Files, Value)>, open: Option<(Receiver<Option<Vec<PathBuf>>>, Value)> }
impl Picker {
    pub fn ask(&mut self, f: Files, to: Value) { self.asked.push((f, to)) }
    /// Shows the dialogs one after another; gives whom the answer is for and the answer.
    pub fn look(&mut self, ctx: &Context) -> Option<(Value, Value)> {
        if self.open.is_none() && !self.asked.is_empty() {
            let (f, to) = self.asked.remove(0);
            let (tx, rx) = channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || { let _ = tx.send(show(f)); ctx.request_repaint() });
            self.open = Some((rx, to));
        }
        let got = match self.open.as_ref()?.0.try_recv() { Ok(p) => p, Err(TryRecvError::Disconnected) => None, Err(TryRecvError::Empty) => return None };
        let (_, to) = self.open.take()?;
        Some((to, got.filter(|p| !p.is_empty()).map_or(Value::Undefined, |p| registr::later::paths_value(p.iter().map(|p| p.to_string_lossy().into_owned())))))
    }
}
/// `ДиалогВыбораФайла.Выбрать()`: the module waits for the answer, and the window with it.
pub fn wait(f: Files) -> Vec<String> { show(f).unwrap_or_default().iter().map(|p| p.to_string_lossy().into_owned()).collect() }
fn show(f: Files) -> Option<Vec<PathBuf>> {
    let mut d = crate::saving::opening();
    if !f.title.is_empty() { d = d.set_title(&f.title) }
    if !f.dir.is_empty() { d = d.set_directory(&f.dir) }
    if !f.name.is_empty() { d = d.set_file_name(&f.name) }
    for (n, k) in &f.kinds { d = d.add_filter(n, k) }
    match (f.folder, f.save, f.many) { (true, _, _) => d.pick_folder().map(|p| vec![p]), (_, true, _) => d.save_file().map(|p| vec![p]), (_, _, true) => d.pick_files(), _ => d.pick_file().map(|p| vec![p]) }
}
