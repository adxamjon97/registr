//! How the studio looks. One filled button in the window; other commands are in «…» and in the palette; a panel is seen only when it is needed.
use registr::tr::tr;
use crate::app::{App, Ask, Bottom, Cmd, Page, Side, hide_password, keys, row, short};
use crate::edit;
use crate::git::Mark;
use crate::icons;
use crate::object;
use crate::scheme;
use crate::code_map as map;
use crate::look::{self, Line, Look, ROW, SMALL, TEXT, bold, icon_button, line, main_button, mono, sans, text};
use crate::project::{self, What};
use eframe::egui::{self, Align, Color32, Frame, Id, Key, Layout, Margin, Modifiers, Panel, Pos2, Rect, ScrollArea, Sense, Stroke, Ui, ViewportCommand, pos2, vec2};
use registr::meta::{Field, Kind, Role};

/// The sign: three marks and the letter R, in a square of 64.
const BARS: [[f32; 4]; 3] = [[8.0, 8.0, 12.0, 13.0], [8.0, 25.5, 12.0, 13.0], [8.0, 43.0, 12.0, 13.0]];
const AMBER: Color32 = Color32::from_rgb(0xe3, 0x9a, 0x1f);
/// Is a point of the square inside the letter?
fn letter(x: f32, y: f32) -> bool {
    let bowl = |r: f32| { let (dx, dy) = (x - 39.0, y - 24.0); if x < 39.0 { x >= 24.0 && dy.abs() <= r } else { dx * dx + dy * dy <= r * r } };
    let leg = (38.0..=56.0).contains(&y) && { let left = 33.0 + (y - 40.0) * 10.0 / 16.0; x >= left && x <= left + 14.0 };
    bowl(16.0) && !bowl(4.0) || leg
}
pub fn logo(size: usize) -> egui::IconData {
    let mut rgba = Vec::with_capacity(size * size * 4);
    for i in 0..size * size {
        let (mut n, mut c) = (0u32, [0u32; 3]);
        // sixteen points of a pixel, for smooth edges
        for k in 0..16 {
            let at = |p: usize, k: usize| (p as f32 + (k as f32 + 0.5) / 4.0) * 64.0 / size as f32;
            let (x, y) = (at(i % size, k % 4), at(i / size, k / 4));
            let color = if BARS.iter().any(|b| x >= b[0] && x <= b[0] + b[2] && y >= b[1] && y <= b[1] + b[3]) { AMBER } else if letter(x, y) { Color32::from_rgb(0x2f, 0x7f, 0xa8) } else { continue };
            n += 1;
            for (s, v) in c.iter_mut().zip([color.r(), color.g(), color.b()]) { *s += v as u32 }
        }
        rgba.extend(c.map(|c| c.checked_div(n).unwrap_or(0) as u8));
        rgba.push((n * 255 / 16) as u8);
    }
    egui::IconData { rgba, width: size as u32, height: size as u32 }
}
pub fn sign(ui: &mut Ui, dark: bool) -> egui::Response {
    let id = Id::unique(("logo", dark));
    let t = ui.data(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let i = logo(48);
        let mut img = egui::ColorImage::from_rgba_unmultiplied([48, 48], &i.rgba);
        // the letter is of the colour of the text
        let (from, to) = (Color32::from_rgb(0x2f, 0x7f, 0xa8), look::of(dark).text);
        for p in img.pixels_mut() { if p.a() > 0 && p.b() > p.r() { *p = to.gamma_multiply(p.a() as f32 / from.a() as f32) } }
        let t = ui.ctx().load_texture("logo", img, Default::default());
        ui.data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    let (r, e) = ui.allocate_exact_size(vec2(48.0, 32.0), Sense::hover());
    ui.painter().image(t.id(), Rect::from_center_size(r.center(), vec2(22.0, 22.0)), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
    e
}

pub fn draw(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    if !look::ready(&ctx, app.dark) { return }
    app.receive();
    app.watch_change();
    if ctx.input(|i| i.viewport().close_requested()) && !app.quit() { ctx.send_viewport_cmd(ViewportCommand::CancelClose) }
    if app.leave { app.end(); ctx.send_viewport_cmd(ViewportCommand::Close) }
    let l = look::of(app.dark);
    if app.project.is_none() { return start(app, l, ui) }
    if app.ask == Ask::No && app.object.is_none() && app.windows.active.is_none() && !app.palette.open && !app.helper.asking() && !app.extends.open() && !app.tongue_ask.is_open() && !app.sides.is_open() {
        if app.helper.escape(&ctx) || app.book.panel.escape(&ctx) { app.focus = Some("code") }
        shortcuts(app, &ctx)
    }
    let plain = Frame::NONE.fill(l.side);
    Panel::top("top").exact_size(crate::chrome::HEIGHT).show_separator_line(false).frame(plain.inner_margin(Margin { right: 4, ..Margin::ZERO })).show(ui, |ui| top(app, l, ui));
    Panel::bottom("status").exact_size(28.0).show_separator_line(false).frame(plain.inner_margin(Margin::symmetric(12, 0))).show(ui, |ui| status(app, l, ui));
    Panel::left("rail").exact_size(48.0).resizable(false).show_separator_line(false).frame(plain.inner_margin(Margin::symmetric(8, 4))).show(ui, |ui| rail(app, l, ui));
    app.one_panel(ctx.content_rect().width());
    let v = app.helper.draw(ui, l, false);
    app.aided(v);
    app.draw_reference(ui, l);
    // a narrow window has no place for both
    let tight = (app.helper.open || app.book.panel.open) && ctx.content_rect().width() < 1000.0;
    if let Some(s) = app.side.filter(|_| !tight) {
        Panel::left("side").resizable(true).default_size(276.0).size_range(200.0..=520.0).show_separator_line(false).frame(plain.inner_margin(Margin { left: 8, right: 8, top: 0, bottom: 8 })).show(ui, |ui| match s { Side::Tree => tree(app, l, ui), Side::Find => find(app, l, ui), Side::Git => changes(app, l, ui) });
    }
    egui::CentralPanel::default().frame(Frame::NONE.fill(l.bg).stroke(Stroke::new(1.0, l.line)).corner_radius(egui::CornerRadius { nw: 8, ..egui::CornerRadius::ZERO })).show(ui, |ui| {
        if let Some(b) = app.bottom { Panel::bottom("bottom").resizable(true).default_size(200.0).size_range(100.0..=500.0).frame(Frame::NONE.inner_margin(Margin::symmetric(8, 4))).show(ui, |ui| bottom(app, l, ui, b)); }
        if app.setting_seen { setting(app, l, ui) } else { work(app, l, ui) }
    });
    app.point_window(l, &ctx);
    app.draw_windows(l, page, over);
    if app.windows.active.is_none() { over(app, l, &ctx) }
}
/// What stands over the pages of the window under the keyboard: the palette, questions, the place of the keyboard.
fn over(app: &mut App, l: &Look, ctx: &egui::Context) {
    if app.palette.open { palette(app, l, ctx) }
    if let Some(c) = app.later.take() { app.command(c); ctx.request_repaint() }
    if let Some(a) = &mut app.object { if let Some(x) = object::ask(ctx, l, a) { app.answer_object(x); ctx.request_repaint() } return }
    // while a question is on the screen nothing under it takes the keyboard
    if app.ask != Ask::No { question(app, l, ctx); if app.ask == Ask::No { ctx.request_repaint() } return }
    if app.extends_window(l, ctx) { return }
    if app.tongue_window(l, ctx) { return }
    if app.side_window(l, ctx) { return }
    if app.layout_window(l, ctx) { return }
    if app.plugin_window(l, ctx) { return }
    if app.helper.asking() { let v = app.helper.questions(ctx, l); app.aided(v); return }
    if let Some(f) = app.focus.take() { ctx.memory_mut(|m| m.request_focus(if f == "code" { app.pane() } else { Id::unique(f) })); ctx.request_repaint() }
}
pub fn shortcuts(app: &mut App, ctx: &egui::Context) {
    app.code_keys();
    app.tempo_keys();
    let writes = ctx.text_edit_focused();
    if app.sheet().is_some() || app.scheme().is_some() || app.form_page().is_some() || app.role().is_some() || app.builder().is_some() {
        if !writes { for (k, m, c) in [(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT, Cmd::Redo), (Key::Z, Modifiers::COMMAND, Cmd::Undo), (Key::Y, Modifiers::COMMAND, Cmd::Redo)] { if ctx.input_mut(|i| i.consume_key(m, k)) { app.command(c) } } }
        // a field gives its text when it loses the keyboard
        else { for c in [Cmd::SaveAll, Cmd::Save, Cmd::CloseTab, Cmd::Run] { if let Some((m, k)) = row(c).3 { if ctx.input_mut(|i| i.consume_key(m, k)) { app.later = Some(c); ctx.memory_mut(|m| if let Some(f) = m.focused() { m.surrender_focus(f) }) } } } }
    }
    // Ctrl+Alt+S would be taken for Ctrl+S
    app.plugin_keys(ctx);
    for c in crate::app::COMMANDS { if let Some((m, k)) = c.3 { if ctx.input_mut(|i| i.consume_key(m, k)) { app.command(c.0) } } }
}
fn start(app: &mut App, l: &Look, ui: &mut Ui) {
    egui::CentralPanel::default().frame(Frame::NONE.fill(l.bg)).show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.set_max_width(440.0);
            ui.add_space((ui.available_height() - 260.0).max(24.0) / 2.0);
            sign(ui, app.dark);
            ui.add_space(8.0);
            ui.label(egui::RichText::new(t!("Откройте конфигурацию")).font(bold(20.0)));
            ui.add_space(16.0);
            let a = look::field(ui, l, "cfg", t!("Папка выгрузки в XML"), &mut app.cfg_path);
            ui.add_space(8.0);
            let b = look::field(ui, l, "base", t!("База: файл или postgres://… (можно не заполнять)"), &mut app.base);
            ui.add_space(12.0);
            let enter = (a.lost_focus() || b.lost_focus()) && ui.input(|i| i.key_pressed(Key::Enter));
            if main_button(ui, l, icons::FOLDER_OPEN, t!("Открыть"), "Enter").clicked() || enter { app.load() }
            if !app.failure.is_empty() { ui.add_space(12.0); ui.label(egui::RichText::new(&app.failure).color(l.err)); }
        });
    });
}
fn top(app: &mut App, l: &Look, ui: &mut Ui) {
    let full = ui.max_rect();
    crate::chrome::bar(ui, full);
    ui.horizontal_centered(|ui| {
        sign(ui, app.dark);
        if let Some(p) = &app.project { ui.label(egui::RichText::new(&p.name).font(bold(TEXT))).on_hover_text(t!("{root}\nБаза: {base}", root = p.root.display(), base = hide_password(&app.base))); }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(crate::chrome::width());
            let m = icon_button(ui, l, icons::ELLIPSIS, t!("Ещё"), false);
            egui::Popup::menu(&m).width(280.0).show(|ui| {
                for c in [Some(Cmd::Save), Some(Cmd::SaveAll), Some(Cmd::Reload), None, Some(Cmd::FindHere), Some(Cmd::FindAll), Some(Cmd::Definition), Some(Cmd::Usages), Some(Cmd::Reference), None, Some(Cmd::Query), Some(Cmd::Tidy), Some(Cmd::Style), None, Some(Cmd::When), Some(Cmd::Until), Some(Cmd::Faults), Some(Cmd::Measure), None, Some(Cmd::Compare), Some(Cmd::Publish), Some(Cmd::Pocket), Some(Cmd::Endpoints), Some(Cmd::Export), Some(Cmd::Extensions), Some(Cmd::Panel), Some(Cmd::Theme), Some(Cmd::Commands), Some(Cmd::Quit)] {
                    let Some(c) = c else { ui.separator(); continue };
                    if c == Cmd::Panel { view_menu(app, l, ui) }
                    let r = row(c);
                    ui.add_enabled_ui(app.can(c), |ui| if line(ui, l, Line { icon: r.1, label: tr(r.2), note: &keys(r), ..Default::default() }).clicked() { app.command(c) });
                }
                if let Some(c) = crate::bases::languages(ui, l, app.lang) { app.speak(c) }
            });
            let on = app.session.is_some();
            if main_button(ui, l, if on { icons::SQUARE } else { icons::PLAY }, if on { t!("Остановить") } else { t!("Запустить") }, if on { "Shift+F5" } else { "F5" }).clicked() { app.command(if on { Cmd::Stop } else { Cmd::Run }) }
            if on {
                app.faults_button(l, ui);
                app.measure_button(l, ui);
                for c in if app.stopped() { &[Cmd::Out, Cmd::Into, Cmd::Over, Cmd::Run][..] } else { &[Cmd::Pause] } { let r = row(*c); if icon_button(ui, l, r.1, &format!("{} {}", if *c == Cmd::Run { t!("Продолжить") } else { tr(r.2) }, keys(r)), false).clicked() { app.command(*c) } }
            }
            // the search stands in the middle of the window when there is room
            let room = ui.available_rect_before_wrap();
            let w = 420.0f32.min(room.width() - 32.0);
            if w > 120.0 {
                let x = (full.center().x - w / 2.0).clamp(room.left() + 16.0, room.right() - w - 16.0);
                let r = Rect::from_min_size(pos2(x, full.center().y - 16.0), vec2(w, 32.0));
                let b = ui.interact(r, Id::unique("find-all"), Sense::click());
                b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t!("Найти объект, метод или команду")));
                ui.painter().rect_filled(r, 6.0, if b.hovered() { l.sel } else { l.hover });
                look::icon(ui, pos2(r.left() + 19.0, r.center().y), icons::SEARCH, 17.0, l.muted);
                text(ui, pos2(r.left() + 38.0, r.center().y), t!("Найти объект, метод или команду"), sans(TEXT), l.muted, w - 100.0);
                ui.painter().text(pos2(r.right() - 10.0, r.center().y), egui::Align2::RIGHT_CENTER, "Ctrl+P", sans(SMALL), l.muted);
                if b.clicked() { app.command(Cmd::Palette) }
            }
        });
    });
}
/// The line «Вид модуля» of the menu and what opens beside it.
fn view_menu(app: &mut App, l: &Look, ui: &mut Ui) {
    let view = line(ui, l, Line { icon: icons::EYE, label: t!("Вид модуля"), note: "›", ..Default::default() });
    egui::containers::menu::SubMenu::new().show(ui, &view, |ui| {
        ui.set_width(320.0);
        for c in App::VIEW {
            let Some(c) = c else { ui.separator(); continue };
            let (r, on) = (row(c), app.seen_now(c));
            let icon = match on { Some(true) => icons::CHECK, Some(false) => " ", None => r.1 };
            let note = if c == Cmd::Wide { app.sight.wide.to_string() } else { keys(r) };
            ui.add_enabled_ui(app.can(c), |ui| if line(ui, l, Line { icon, label: tr(r.2), note: &note, on: on == Some(true), ..Default::default() }).clicked() { app.command(c) });
        }
    });
}
fn rail(app: &mut App, l: &Look, ui: &mut Ui) {
    ui.spacing_mut().item_spacing.y = 4.0;
    let (git, on_graph, on_plugins) = (app.git.is_some(), app.on_graph(), app.on_plugins());
    let mut one = |ui: &mut Ui, i, name, s: Side| if icon_button(ui, l, i, name, app.side == Some(s)).clicked() {
        app.side = if app.side == Some(s) { None } else { Some(s) };
        match app.side { Some(Side::Find) => app.focus = Some("search"), Some(Side::Git) => app.look_at_git(None), _ => {} }
    };
    one(ui, icons::FILES, t!("Конфигурация"), Side::Tree);
    let mut graph = false;
    graph |= icon_button(ui, l, icons::WAYPOINTS, t!("Граф"), on_graph).clicked();
    one(ui, icons::SEARCH, t!("Поиск Ctrl+Shift+F"), Side::Find);
    if git {
        one(ui, icons::GIT_BRANCH, t!("Изменения"), Side::Git);
    }
    let is_plugins = icon_button(ui, l, icons::BLOCKS, t!("Плагины"), on_plugins).clicked();
    if graph { app.command(Cmd::Graph) }
    if is_plugins { app.command(Cmd::Plugins) }
    if icon_button(ui, l, icons::SPARKLES, t!("Помощник Ctrl+I"), app.helper.open).clicked() { app.press_helper() }
    if icon_button(ui, l, icons::BOOK_OPEN, t!("Справочник языка F1"), app.book.panel.open).clicked() { app.press_reference() }
}
/// The settings of the helper stand where modules are seen.
fn setting(app: &mut App, l: &Look, ui: &mut Ui) {
    let Some(p) = &mut app.setting else { return };
    let (mut act, mut back) = (None, false);
    Frame::NONE.inner_margin(Margin { left: 20, right: 20, top: 8, bottom: 8 }).show(ui, |ui| {
        back = look::link(ui, l, icons::ARROW_LEFT, t!("Назад")).clicked();
        ui.add_space(4.0);
        act = p.draw(ui, l)
    });
    if back { app.setting_seen = false; if !p.dirty() { app.setting = None } }
    if let Some(a) = act { app.set(a) }
}
fn status(app: &mut App, l: &Look, ui: &mut Ui) {
    let small = |ui: &mut Ui, i: &str, t: &str, c: Color32, hint: &str| {
        let g = ui.painter().layout_no_wrap(t.into(), sans(SMALL), l.muted);
        let (r, b) = ui.allocate_exact_size(vec2(g.size().x + 36.0, 24.0), Sense::click());
        if b.hovered() { ui.painter().rect_filled(r, 4.0, l.hover); }
        look::icon(ui, pos2(r.left() + 14.0, r.center().y), i, 14.0, c);
        ui.painter().galley(pos2(r.left() + 26.0, r.center().y - g.size().y / 2.0), g, l.muted);
        b.on_hover_text(hint)
    };
    ui.horizontal_centered(|ui| {
        if let Some(g) = &app.git { if small(ui, icons::GIT_BRANCH, &g.branch.clone(), l.muted, t!("Ветка и изменения")).clicked() { app.side = Some(Side::Git); app.look_at_git(None) } }
        let all = app.problems.iter().flatten();
        let (warn, err) = all.fold((0, 0), |(w, e), p| if p.warn { (w + 1, e) } else { (w, e + 1) });
        if warn + err > 0 && small(ui, icons::TRIANGLE_ALERT, &(warn + err).to_string(), if err > 0 { l.err } else { l.warn }, t!("Показать замечания")).clicked() { app.bottom = if app.bottom == Some(Bottom::Problems) { None } else { Some(Bottom::Problems) } }
        if let Some(s) = app.scheme() { scheme::status(ui, l, s) }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(s) = app.scheme() { scheme::zoom(ui, l, s) }
            if let Some((_, d)) = app.doc() { let (a, b) = d.text.place(); ui.label(egui::RichText::new(t!("Стр. {a}, кол. {b}", a, b)).size(SMALL).color(l.muted)); }
            if let Some(now) = app.shown_tongue() {
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing.x = 2.0;
                for (tongue, name) in crate::tongues::ALL.into_iter().rev() {
                    let is_on = tongue == now;
                    let text = egui::RichText::new(name).size(SMALL).color(if is_on { l.text } else { l.muted });
                    let button = egui::Button::new(text).fill(if is_on { l.sel } else { Color32::TRANSPARENT }).stroke(Stroke::NONE).corner_radius(5);
                    if ui.add(button).on_hover_text(t!("Язык, на котором показан код")).clicked() { app.set_tongue(tongue) }
                }
                ui.add_space(8.0);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if let Some(t) = app.author_here() { ui.label(egui::RichText::new(t).size(SMALL).color(l.muted)); ui.add_space(8.0) }
                ui.add(egui::Label::new(egui::RichText::new(app.built_for().as_ref().unwrap_or(&app.status)).size(SMALL).color(l.muted)).truncate())
            });
        });
    });
}
fn tree(app: &mut App, l: &Look, ui: &mut Ui) {
    let (object, module, map) = match app.pages.get(app.cur) { Some(Page::Object(o, _)) => (Some(*o), None, None), Some(Page::Module(f, _)) => (None, Some(*f), None), Some(Page::Scheme(o, _)) => (None, None, Some(*o)), Some(Page::Query(f, _) | Page::Form(f, _)) => (None, Some(*f), None), Some(Page::Plugins(_) | Page::Role(_) | Page::Tempo | Page::Compare | Page::Publish | Page::Pocket | Page::Endpoints | Page::Graph | Page::Windows | Page::Layout(_)) | None => (None, None, None) };
    let layout = match (app.pages.get(app.cur), &app.project) { (Some(Page::Layout(page)), Some(project)) => project.layout(&page.name), _ => None };
    let role = match (app.pages.get(app.cur), &app.project) { (Some(Page::Role(r)), Some(p)) => p.roles.iter().position(|n| *n == r.name), _ => None };
    let (mut act, mut make, mut uses, mut side) = (None, None, None, None);
    let mut layout_of = None;
    let may_add = app.project.as_ref().is_some_and(|p| p.source.form == registr::source::Form::Xml);
    let (own, p) = (app.own(), app.project.clone());
    let here = app.doc().map(|(file, doc)| (file, doc.text.caret.0 + 1));
    ScrollArea::vertical().id_salt("tree").auto_shrink(false).show_rows(ui, ROW, app.tree.len() + may_add as usize, |ui, rows| {
        for i in rows {
            let Some(n) = app.tree.get(i) else { if let Some(act) = add_side(ui, l) { side = Some(act) } continue };
            if let What::Head(which) = n.what { if let Some(act) = side_head(app, l, ui, n, which) { side = Some(act) } continue }
            let on = match n.what { What::Head(_) => false, What::Object(o) => object == Some(o), What::Module(f) | What::Form(f) => module == Some(f), What::Scheme(o) => map == Some(o), What::Role(r) => role == Some(r), What::Layout(own) => layout == Some(own), What::Spot { file, line, end } => here.is_some_and(|(own, now)| own == file && line <= now && now <= end), What::Folder => false };
            // objects of one level stand on one line, with an arrow or without
            let depth = n.depth + (n.fold.is_none() && n.depth == 1) as usize;
            let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), ROW));
            let kind = if own && n.depth == 0 && n.id == n.label { Kind::ALL.into_iter().find(|k| k.title() == n.label && registr::change::NEW.contains(k)) } else { None };
            let named = match n.what { What::Object(o) if own => p.as_ref().map(|p| (p.cfg.objects[o].kind, p.cfg.objects[o].name.clone())), _ => None };
            let dirty = match n.what { What::Object(o) => app.pages.iter().any(|x| matches!(x, Page::Object(y, _) if *y == o) && x.dirty()), What::Module(f) | What::Form(f) => app.pages.iter().any(|x| matches!(x, Page::Module(y, _) | Page::Form(y, _) if *y == f) && x.dirty()), What::Scheme(o) => app.pages.iter().any(|x| matches!(x, Page::Scheme(y, _) if *y == o) && x.dirty()), What::Role(r) => app.pages.iter().any(|x| matches!(x, Page::Role(y) if p.as_ref().is_some_and(|p| p.roles.get(r) == Some(&y.name))) && x.dirty()), What::Layout(own) => app.pages.iter().any(|page| matches!(page, Page::Layout(page) if page.dirty() && p.as_ref().is_some_and(|project| project.layouts.get(own).is_some_and(|layout| layout.name == page.name)))), What::Folder | What::Head(_) | What::Spot { .. } => false };
            let small = Rect::from_center_size(pos2(row.right() - 16.0, row.center().y), vec2(26.0, 26.0));
            let menu = Id::unique(("tree", &n.id));
            let near = ui.rect_contains_pointer(row) || egui::Popup::is_id_open(ui.ctx(), menu.with("popup"));
            let button = near && (kind.is_some() || named.is_some()) || kind.is_some() && n.fold == Some(true);
            let r = line(ui, l, Line { leaf: n.fold.is_none() && (matches!(n.what, What::Spot { .. }) || n.depth > 1 && matches!(n.what, What::Module(_) | What::Form(_) | What::Scheme(_) | What::Layout(_))), depth, fold: n.fold, icon: n.icon, label: &if matches!(n.what, What::Object(_) | What::Spot { .. }) || n.depth == 1 { n.label.clone() } else { n.label.strip_prefix("Форма ").map_or_else(|| tr(&n.label).to_string(), |name| t!("Форма {n}", n = name)) }, note: if button { "    " } else { &n.note }, on, tint: None });
            if !button && !dirty && n.depth == 1 && app.is_taken(&n.id) { look::icon(ui, small.center(), icons::PUZZLE, 15.0, l.acc); }
            if button {
                let b = ui.interact(small, menu, Sense::click());
                if b.hovered() { ui.painter().rect_filled(small, 5.0, l.sel); }
                look::icon(ui, small.center(), if kind.is_some() { icons::PLUS } else { icons::ELLIPSIS }, 15.0, if b.hovered() { l.text } else { l.muted });
                let name = kind.map_or(t!("Действия"), object::new_label);
                b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                let b = b.on_hover_text(name);
                if let (Some(k), true) = (kind, b.clicked()) { make = Some((k, None)) }
                if let Some((k, name)) = named {
                    egui::Popup::menu(&b).id(menu.with("popup")).width(220.0).show(|ui| {
                        if registr::change::NEW.contains(&k) && line(ui, l, Line { icon: icons::COPY, label: t!("Скопировать"), ..Default::default() }).clicked() { make = Some((k, Some(name.clone()))) }
                        if let What::Object(object) = n.what { if line(ui, l, Line { icon: icons::LAYOUT_TEMPLATE, label: t!("Новый макет"), ..Default::default() }).clicked() { layout_of = Some(object) } }
                        if line(ui, l, Line { icon: icons::TEXT_SEARCH, label: t!("Где используется"), ..Default::default() }).clicked() { uses = Some((k, name.clone(), false)) }
                        if line(ui, l, Line { icon: icons::TRASH_2, tint: Some(l.err), label: t!("Удалить"), ..Default::default() }).clicked() { uses = Some((k, name.clone(), true)) }
                    });
                }
            } else if dirty { ui.painter().circle_filled(pos2(row.right() - 16.0, row.center().y), 3.5, l.warn); }
            if r.clicked() {
                let arrow = n.what != What::Folder && n.fold.is_some() && r.interact_pointer_pos().is_some_and(|p| p.x < r.rect.left() + 26.0 + n.depth as f32 * 16.0);
                act = Some((n.clone(), arrow));
            }
        }
    });
    if let Some((n, arrow)) = act { if arrow { app.unfold(&n.id) } else { app.click(&n) } }
    match side { Some(SideAct::Fold(id)) => app.unfold(&id), Some(SideAct::Switch(n)) => app.switch_side(n), Some(SideAct::New) => app.ask_side(), Some(SideAct::Pick) => app.pick_side(), None => {} }
    if let Some((k, from)) = make { app.ask_new(k, from) }
    if layout_of.is_some() { app.ask_layout(layout_of) }
    if let Some((k, n, d)) = uses { app.ask_uses(k, n, d) }
}
/// What was pressed in the lines of extensions.
enum SideAct { Fold(String), Switch(usize), New, Pick }
/// The first line of the configuration or of an extension; the second one has a switch.
fn side_head(app: &App, l: &Look, ui: &mut Ui, node: &project::Node, which: Option<usize>) -> Option<SideAct> {
    let (place, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    if which.is_some() && response.hovered() { ui.painter().rect_filled(place, 6.0, l.hover); }
    let middle = place.center().y;
    let mut left = place.left() + 8.0;
    if let Some(is_open) = node.fold { look::icon(ui, pos2(left + 6.0, middle), if is_open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, 13.0, l.muted); left += 20.0 }
    look::icon(ui, pos2(left + 8.0, middle), node.icon, 16.0, l.acc);
    text(ui, pos2(left + 24.0, middle), &node.label, bold(TEXT), l.text, place.right() - left - 80.0);
    let Some(side) = which else { ui.painter().text(pos2(place.right() - 8.0, middle), egui::Align2::RIGHT_CENTER, &node.note, sans(SMALL), l.muted); return None };

    let spot = Rect::from_center_size(pos2(place.right() - 24.0, middle), vec2(36.0, 24.0));
    let is_on = app.is_lit(side);
    let switch = ui.interact(spot, ui.scope_id().with(("side", side)), Sense::click()).on_hover_text(if is_on { t!("Работает вместе с программой") } else { t!("Выключено") });
    let track = Rect::from_center_size(spot.center(), vec2(30.0, 16.0));
    ui.painter().rect_filled(track, 8.0, if is_on { l.main } else { l.ctl });
    ui.painter().circle_filled(pos2(if is_on { track.right() - 8.0 } else { track.left() + 8.0 }, middle), 6.0, Color32::WHITE);
    look::focus(ui, &switch, l);
    let name = node.label.clone();
    switch.widget_info(move || egui::WidgetInfo::selected(egui::Role::CheckBox, true, is_on, &name));
    if switch.clicked() { return Some(SideAct::Switch(side)) }
    look::named(response, egui::Role::Button, &node.label).clicked().then(|| SideAct::Fold(node.id.clone()))
}
/// The last line of the tree.
fn add_side(ui: &mut Ui, l: &Look) -> Option<SideAct> {
    let button = line(ui, l, Line { icon: icons::PLUS, tint: Some(l.acc), label: t!("Добавить расширение"), ..Default::default() });
    let mut act = None;
    egui::Popup::menu(&button).width(240.0).show(|ui| {
        if line(ui, l, Line { icon: icons::PUZZLE, label: t!("Новое расширение"), ..Default::default() }).clicked() { act = Some(SideAct::New) }
        if line(ui, l, Line { icon: icons::FOLDER_OPEN, label: t!("Папка с расширением…"), ..Default::default() }).clicked() { act = Some(SideAct::Pick) }
    });
    act
}
fn hits(app: &App, l: &Look, ui: &mut Ui, h: &[project::Hit]) -> Option<usize> {
    let p = app.project.clone()?;
    let mut go = None;
    ScrollArea::vertical().id_salt("hits").auto_shrink(false).show_rows(ui, ROW, h.len(), |ui, rows| for i in rows { if line(ui, l, Line { label: &h[i].text, note: &format!("{}, {}", short(&p.files[h[i].file].title), h[i].line), ..Default::default() }).clicked() { go = Some(i) } });
    go
}
fn find(app: &mut App, l: &Look, ui: &mut Ui) {
    if look::field(ui, l, "search", t!("Найти в модулях"), &mut app.query).changed() { app.search() }
    ui.add_space(8.0);
    if app.found.is_empty() && !app.query.trim().is_empty() { ui.label(egui::RichText::new(t!("Ничего не найдено")).color(l.muted)); }
    if let Some(i) = hits(app, l, ui, &app.found) { let h = app.found[i].clone(); app.go(h.file, h.line, h.col) }
}
fn changes(app: &mut App, l: &Look, ui: &mut Ui) {
    let (Some(g), Some(p)) = (app.git.clone(), app.project.clone()) else { return };
    if g.files.is_empty() { ui.label(egui::RichText::new(t!("Изменений нет")).color(l.muted)); return }
    let enter = look::field(ui, l, "message", t!("Что изменено"), &mut app.message).lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    ui.add_space(8.0);
    if main_button(ui, l, icons::CHECK, t!("Зафиксировать"), t!("Записать изменения в git")).clicked() || enter { app.commit() }
    ui.add_space(8.0);
    let mut go = None;
    ScrollArea::vertical().id_salt("changes").auto_shrink(false).show_rows(ui, ROW, g.files.len(), |ui, rows| for i in rows {
        let (m, f) = &g.files[i];
        let module = p.files.iter().position(|x| x.path == *f);
        let name = module.map_or_else(|| f.strip_prefix(&p.root).unwrap_or(f).display().to_string(), |i| p.files[i].shown());
        let (icon, note, tint) = match m { Mark::New => (icons::PLUS, t!("новый"), l.acc), Mark::Changed => (icons::PENCIL, t!("изменён"), l.warn), Mark::Gone => (icons::TRASH_2, t!("удалён"), l.err) };
        if line(ui, l, Line { icon, tint: Some(tint), label: &name, note, ..Default::default() }).clicked() { go = module }
    });
    if let Some(f) = go { app.go(f, 0, 0) }
}
fn work(app: &mut App, l: &Look, ui: &mut Ui) {
    if app.pages.is_empty() {
        ui.vertical_centered(|ui| { ui.add_space(ui.available_height() * 0.4); ui.label(egui::RichText::new(t!("Выберите объект слева или нажмите Ctrl+P")).color(l.muted)); });
        return;
    }
    let (mut pick, mut close, mut go, mut build) = (None, None, None, false);
    let bar = Rect::from_min_size(ui.available_rect_before_wrap().min, vec2(ui.available_width(), ROW + 8.0));
    let side = Rect::from_min_max(pos2(bar.right() - 76.0, bar.top() + 4.0), pos2(bar.right() - 8.0, bar.bottom() - 4.0));
    let is_split = app.windows.split.is_some();
    ui.scope_builder(egui::UiBuilder::new().max_rect(side).layout(Layout::right_to_left(Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (icon, which, on) in [(icons::APP_WINDOW, Cmd::NewWindow, false), (icons::COLUMNS_2, Cmd::Split, is_split)] { let r = row(which); if icon_button(ui, l, icon, &format!("{} {}", tr(r.2), keys(r)), on).clicked() { app.later = Some(which) } }
    });
    Frame::NONE.inner_margin(Margin { left: 8, right: 84, top: 4, bottom: 4 }).show(ui, |ui| ScrollArea::horizontal().id_salt("tabs").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for i in 0..app.pages.len() {
            let (ic, title, dirty) = app.title(i);
            let on = i == app.cur;
            let g = ui.painter().layout_no_wrap(title.clone(), sans(TEXT), if on { l.text } else { l.muted });
            let (r, b) = ui.allocate_exact_size(vec2(g.size().x + 62.0, ROW), Sense::click());
            if on || b.hovered() { ui.painter().rect_filled(r, 6.0, if on { l.sel } else { l.hover }); }
            look::icon(ui, pos2(r.left() + 18.0, r.center().y), ic, 16.0, l.muted);
            ui.painter().galley(pos2(r.left() + 34.0, r.center().y - g.size().y / 2.0), g, l.text);
            // the dot of a changed module becomes a cross under the pointer
            let x = Rect::from_center_size(pos2(r.right() - 14.0, r.center().y), vec2(24.0, 24.0));
            let c = ui.interact(x, b.id.with("close"), Sense::click());
            c.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t!("Закрыть {title}", title)));
            if dirty && !c.hovered() { ui.painter().circle_filled(x.center(), 4.0, l.warn); } else if on || b.hovered() || c.hovered() { look::icon(ui, x.center(), icons::X, 14.0, if c.hovered() { l.text } else { l.muted }) }
            if c.on_hover_text(t!("Закрыть Ctrl+W")).clicked() || b.middle_clicked() { close = Some(i) } else if b.clicked() { pick = Some(i) }
            if on && app.reveal { b.scroll_to_me(None) }
        }
        // the map and the module of a process stand side by side, open or not
        if let Some((w, icon, name)) = app.beside() { if other_tab(ui, l, icon, name, false).clicked() { go = Some(w) } }
        if app.has_past() && other_tab(ui, l, icons::GIT_COMMIT_HORIZONTAL, t!("История"), app.past.open).on_hover_text(t!("Кто и когда менял строку, {keys}", keys = keys(row(Cmd::Past)))).clicked() { app.command(Cmd::Past) }
        // a query under the caret has its builder there
        if app.at_query() { let r = row(Cmd::Query); if other_tab(ui, l, icons::DATABASE, t!("Запрос"), false).on_hover_text(format!("{} {}", tr(r.2), keys(r))).clicked() { build = true } }
    })));
    if let Some(i) = pick { let from = app.place(); app.select(i); app.came(from) }
    if build { app.command(Cmd::Query) }
    match go { Some(What::Module(f)) => app.go(f, 0, 0), Some(What::Scheme(o)) => app.go_scheme(o), Some(What::Form(f)) => app.go_form(f), _ => {} }
    app.same_code();
    app.built();
    if let Some(i) = close { return app.close(i, false) }
    halves(app, l, ui)
}
/// One page, or two side by side: a press in the other half makes it the active one.
fn halves(app: &mut App, l: &Look, ui: &mut Ui) {
    let Some(split) = app.windows.split else { return page(app, l, ui) };
    let whole = ui.available_rect_before_wrap();
    let middle = whole.center().x.round();
    ui.painter().vline(middle, whole.y_range(), Stroke::new(1.0, l.line));
    let (left, right) = (Rect::from_min_max(whole.min, pos2(middle - 1.0, whole.bottom())), Rect::from_min_max(pos2(middle + 1.0, whole.top()), whole.max));
    let (own, other) = if split.is_right { (right, left) } else { (left, right) };
    let salt = |place: Rect| ("half", place.left() == right.left());

    let back = std::mem::replace(&mut app.cur, split.other);
    app.windows.quiet = true;
    let now = app.windows.split.replace(crate::app::windows::Split { other: back, is_right: !split.is_right });
    ui.scope_builder(egui::UiBuilder::new().max_rect(other).id_salt(salt(other)), |ui| { ui.set_clip_rect(other.intersect(ui.clip_rect())); page(app, l, ui) });
    (app.cur, app.windows.split, app.windows.quiet) = (back, now, false);
    ui.scope_builder(egui::UiBuilder::new().max_rect(own).id_salt(salt(own)), |ui| { ui.set_clip_rect(own.intersect(ui.clip_rect())); page(app, l, ui) });
    // the press itself has done its work in that half already
    let pressed = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
    if pressed.is_some_and(|at| other.contains(at)) && app.windows.split.is_some() { app.turn_split(); app.focus = Some("code") }
}
/// The page on the screen, without the tabs.
pub fn page(app: &mut App, l: &Look, ui: &mut Ui) {
    match app.pages.get_mut(app.cur) { Some(Page::Module(..)) => module(app, l, ui), Some(Page::Object(o, s)) => { let o = *o; match (s, app.project.clone()) { (Some(s), Some(p)) => for x in object::show(ui, l, s, &p, o) { app.done(x) }, _ => object(app, l, ui, o) } }, Some(Page::Scheme(o, s)) => { let o = *o; if let Some(p) = app.project.clone() { let v = scheme::show(ui, l, s, &p, o); app.drawn(v) } } Some(Page::Form(f, s)) => { let f = *f; if let Some(p) = app.project.clone() { let v = crate::form_edit::show(ui, l, s, &p, f); app.formed(f, v) } } Some(Page::Query(_, b)) => if let Some(t) = crate::builder::view::show(ui, l, b, &app.base) { app.status = t }, Some(Page::Role(r)) => for x in crate::role::view::show(ui, l, r, &app.base) { app.command(match x { crate::role::view::Out::Save => Cmd::Save, crate::role::view::Out::Undo => Cmd::Undo, crate::role::view::Out::Redo => Cmd::Redo }) }, Some(Page::Layout(page)) => if let Some(project) = app.project.clone() { let asked = crate::layout_edit::show(ui, l, page, &project, &app.base); app.laid(asked) }, Some(Page::Compare) => app.compare_page(l, ui), Some(Page::Publish) => app.publish_page(l, ui), Some(Page::Pocket) => app.pocket_page(l, ui), Some(Page::Windows) => crate::windows_page::show(app, l, ui), Some(Page::Plugins(_)) => app.plugins_page(l, ui), Some(Page::Graph) => app.graph_page(l, ui), Some(Page::Endpoints) => app.endpoints_page(l, ui), Some(Page::Tempo) => if let Some(a) = app.tempo.draw(ui, l) { app.tempo_act(a) }, None => {} }
}
/// A tab without a cross: another side of what is on the screen.
fn other_tab(ui: &mut Ui, l: &Look, icon: &str, name: &str, on: bool) -> egui::Response {
    let g = ui.painter().layout_no_wrap(name.into(), sans(TEXT), if on { l.text } else { l.muted });
    let (r, b) = ui.allocate_exact_size(vec2(g.size().x + 44.0, ROW), Sense::click());
    if on || b.hovered() { ui.painter().rect_filled(r, 6.0, if on { l.sel } else { l.hover }); }
    look::icon(ui, pos2(r.left() + 18.0, r.center().y), icon, 16.0, l.muted);
    ui.painter().galley(pos2(r.left() + 34.0, r.center().y - g.size().y / 2.0), g, l.muted);
    look::focus(ui, &b, l);
    look::named(b, egui::Role::Button, name)
}
fn module(app: &mut App, l: &Look, ui: &mut Ui) {
    app.watch_authors();
    app.draw_past(ui, l);
    if app.draw_compare(ui, l, app.reveal) { return app.escape_past(false) }
    let quiet = app.windows.quiet;
    let (stop, reveal, popup) = (app.stop_line(), !quiet && std::mem::take(&mut app.reveal), !quiet && !app.complete.rows.is_empty());
    let none = Default::default();
    let name = app.name().unwrap_or_default();
    crate::module_head::show(app, l, ui);
    let whole = if quiet { ui.available_rect_before_wrap() } else { app.beside_main(ui, l) };
    let come = if quiet { None } else { app.come_lines() };
    let pane = app.pane();
    let (from, numbers) = (app.place(), app.numbers());
    let (cur, seen) = (app.cur, app.helper.module == app.change_of());
    let blame = app.project.as_ref().zip(app.doc()).and_then(|(p, (f, _))| app.past.blame(&p.files[f].path)).filter(|_| app.sight.author || app.sight.authors || app.past.open).cloned();
    let now = crate::blame::now();
    let of = |line| blame.as_ref().and_then(|b| crate::app::said(b, line, now, l));
    let authors = edit::Authors { all: app.sight.authors, of: &of };
    let Some(Page::Module(f, d)) = app.pages.get_mut(cur) else { return };
    let show = edit::Show { id: pane, still: false, differs: come.as_ref().map(|lines| (lines, true)), first: None, marks: app.problems.get(*f).map_or(&[], |v| v), points: app.points.get(&name).unwrap_or(&none), stop, popup, reveal, change: None, times: numbers.as_ref().map(|(b, k)| &b.beside[*k].sides[..]), sight: app.sight, who: blame.as_ref().map(|_| &authors), burdens: &d.burdens, explained: d.explained.as_deref() };
    let map_place = (app.sight.map && whole.width() > 560.0).then(|| Rect::from_min_max(pos2(whole.right() - map::WIDE, whole.top()), whole.max));
    let first = map_place.and_then(|place| { let rows = d.text.rows(); map::show(ui, l, place, d.text.lines(), |row| rows.line(row), d.rows) });
    let area = map_place.map_or(whole, |place| Rect::from_min_max(whole.min, pos2(place.left(), whole.bottom())));
    let show = edit::Show { first, ..show };
    let new: Vec<String>;
    let show = match app.helper.change().filter(|_| seen) { Some((_, c)) => { new = if c.text.is_empty() { vec![] } else { c.text.trim_end_matches('\n').split('\n').map(|x| x.trim_end_matches('\r').to_string()).collect() }; edit::Show { change: Some((c.from, c.to, &new)), ..show } } None => show };
    let did = ui.scope_builder(egui::UiBuilder::new().max_rect(area).id_salt(("module", *f)), |ui| edit::show(ui, l, &mut d.text, &show)).inner;
    if d.rows != did.seen { d.rows = did.seen; ui.ctx().request_repaint() }
    if let Some(name) = &did.burden { d.explained = if d.explained.as_ref() == Some(name) { None } else { Some(name.clone()) } }
    // a press here makes this half the active one, the rest comes with the next frame
    if quiet { return }
    app.hint_after(&did);
    app.draw_hint(ui, l, &did, area);
    app.escape_past(popup);
    app.author_pressed(&did);
    if did.edited { app.edited() } else if did.moved || popup && !did.focused && app.focus.is_none() { app.complete.rows.clear() }
    if did.clicked { app.came(from) }
    if let Some(n) = did.gutter { app.point(n) }
    if let Some((n, at)) = did.menu { app.ask_point(n, Some(at)) }
    if let (Some(m), Some(c)) = (&mut app.marking, did.caret) { m.at.get_or_insert(c.left_bottom()); }
    if let Some(k) = did.popup { app.complete_key(k) }
    if let (false, Some(c)) = (app.complete.rows.is_empty(), did.caret) {
        let h = app.complete.rows.len().min(9) as f32 * ROW + 10.0;
        let y = if c.bottom() + h > area.bottom() { c.top() - h } else { c.bottom() + 2.0 };
        let mut take = None;
        egui::Area::new(Id::unique("complete")).order(egui::Order::Foreground).fixed_pos(pos2((c.left() - 32.0).max(area.left()), y)).show(ui.ctx(), |ui| Frame::popup(ui.style()).inner_margin(4).show(ui, |ui| {
            // descriptions of the reference want more room than kinds of names
            let long = app.complete.rows.iter().any(|r| r.1.chars().count() > 24);
            ui.set_width(if long { 620.0f32.min(area.width() - 24.0).max(380.0) } else { 380.0 });
            // the list must not stay as low as the one before it
            let high = app.complete.rows.len().min(9) as f32 * ROW;
            ScrollArea::vertical().max_height(high).min_scrolled_height(high).show(ui, |ui| for (i, (name, note)) in app.complete.rows.iter().enumerate() {
                let r = line(ui, l, Line { label: name, note, on: i == app.complete.at, ..Default::default() });
                if i == app.complete.at { r.scroll_to_me(None) }
                if r.clicked() { take = Some(i) }
            });
        }));
        if let Some(i) = take { app.take_completion(i) }
    }
}
fn object(app: &mut App, l: &Look, ui: &mut Ui, o: usize) {
    let Some(p) = app.project.clone() else { return };
    let m = &p.cfg.objects[o];
    let mut act: Option<What> = None;
    ScrollArea::vertical().id_salt(("object", o)).auto_shrink(false).show(ui, |ui| {
        let side = ((ui.available_width() - 872.0) / 2.0).max(24.0);
        Frame::NONE.inner_margin(Margin { left: side as i8, right: 24, top: 12, bottom: 32 }).show(ui, |ui| {
            ui.set_max_width(872.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(24.0, 32.0), Sense::hover());
                look::icon(ui, r.center(), project::icon(m.kind), 22.0, l.acc);
                ui.label(egui::RichText::new(&m.name).font(bold(20.0)));
                if !m.synonym.is_empty() && m.synonym != m.name { ui.label(egui::RichText::new(&m.synonym).color(l.muted)); }
            });
            let fields = |ui: &mut Ui, title: &str, f: &[&Field]| {
                if f.is_empty() { return }
                section(ui, title);
                for f in f { field(ui, l, project::type_icon(&f.ty), &f.name, &p.ty(&f.ty), f.required) }
            };
            let of = |role| m.fields.iter().filter(|f| f.role == role).collect::<Vec<_>>();
            fields(ui, t!("Измерения"), &of(Role::Dim));
            fields(ui, if m.kind == registr::meta::Kind::Constant { t!("Тип") } else { t!("Ресурсы") }, &of(Role::Res));
            fields(ui, t!("Реквизиты"), &of(Role::Attr));
            for t in &m.tabs { fields(ui, &t.name, &t.fields.iter().filter(|f| f.role != Role::Std).collect::<Vec<_>>()) }
            if !m.values.is_empty() {
                section(ui, if m.predefined.is_empty() { t!("Значения") } else { t!("Предопределённые") });
                for v in &m.values { field(ui, l, icons::LIST, &v.0, &v.1, false) }
            }
            let mut links = |ui: &mut Ui, title: &str, v: &[usize]| {
                if v.is_empty() { return }
                section(ui, title);
                for i in v { let x = &p.cfg.objects[*i]; if line(ui, l, Line { icon: project::icon(x.kind), label: &x.name, note: x.kind.ru(), ..Default::default() }).clicked() { act = Some(What::Object(*i)) } }
            };
            links(ui, t!("Движения"), &m.registers);
            links(ui, t!("Документы"), &m.documents);
            section(ui, t!("Модули"));
            if m.kind == Kind::Process && line(ui, l, Line { icon: icons::WORKFLOW, label: t!("Карта маршрута"), ..Default::default() }).clicked() { act = Some(What::Scheme(o)) }
            for f in p.modules(o) { if line(ui, l, Line { icon: icons::BRACES, label: p.files[f].part(), note: if p.files[f].path.exists() { "" } else { t!("создать") }, ..Default::default() }).clicked() { act = Some(What::Module(f)) } }
        });
    });
    match act { Some(What::Object(o)) => app.go_object(o), Some(What::Module(f)) => app.go(f, 0, 0), Some(What::Scheme(o)) => app.go_scheme(o), _ => {} }
}
fn section(ui: &mut Ui, title: &str) { ui.add_space(20.0); ui.label(egui::RichText::new(title).font(bold(TEXT))); ui.add_space(6.0) }
/// A row of a table of fields: icon, name, type, a mark of a required one.
fn field(ui: &mut Ui, l: &Look, ic: &str, name: &str, ty: &str, required: bool) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
    look::rule(ui, r, l);
    let y = r.center().y;
    look::icon(ui, pos2(r.left() + 18.0, y), ic, 16.0, l.muted);
    let half = r.width() * 0.42;
    text(ui, pos2(r.left() + 44.0, y), name, sans(TEXT), l.text, half - 56.0);
    text(ui, pos2(r.left() + half, y), ty, sans(TEXT), l.muted, r.width() - half - 44.0);
    if required { look::icon(ui, pos2(r.right() - 20.0, y), icons::CHECK, 16.0, l.muted); ui.interact(Rect::from_center_size(pos2(r.right() - 20.0, y), vec2(32.0, 32.0)), ui.scope_id().with((name, ty)), Sense::hover()).on_hover_text(t!("Обязательно для заполнения")); }
}
fn bottom(app: &mut App, l: &Look, ui: &mut Ui, b: Bottom) {
    // the panel keeps its height when there is little in it
    ui.set_min_height(ui.available_height());
    let close = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let mut all = vec![(Bottom::Problems, t!("Замечания")), (Bottom::Output, t!("Вывод"))];
        if app.session.is_some() { all.insert(0, (Bottom::Debug, t!("Отладка"))) }
        if !app.usages_of.is_empty() { all.push((Bottom::Usages, if app.are_remarks { t!("Замечания плагина") } else { t!("Где используется") })) }
        for (x, t) in all {
            let g = ui.painter().layout_no_wrap(t.into(), sans(13.0), if x == b { l.text } else { l.muted });
            let (r, resp) = ui.allocate_exact_size(g.size() + vec2(20.0, 10.0), Sense::click());
            if x == b || resp.hovered() { ui.painter().rect_filled(r, 6.0, if x == b { l.sel } else { l.hover }); }
            ui.painter().galley(r.center() - g.size() / 2.0, g, l.text);
            if resp.clicked() { app.bottom = Some(x) }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| icon_button(ui, l, icons::X, t!("Скрыть Ctrl+J"), false).clicked()).inner
    }).inner;
    if close { app.bottom = None; return }
    let mut go = None;
    match b {
        Bottom::Problems => {
            let Some(p) = app.project.clone() else { return };
            let n = app.all_problems().count();
            if n == 0 { ui.label(egui::RichText::new(t!("Замечаний нет")).color(l.muted)); }
            ScrollArea::vertical().id_salt("problems").auto_shrink(false).show_rows(ui, ROW, n, |ui, rows| for (f, x) in app.all_problems().skip(rows.start).take(rows.len()) {
                let r = line(ui, l, Line { icon: if x.warn { icons::TRIANGLE_ALERT } else { icons::CIRCLE_X }, tint: Some(if x.warn { l.warn } else { l.err }), label: &x.text, note: &t!("{title}, строка {line}", title = p.files[f].title, line = x.line), ..Default::default() });
                if r.clicked() { go = Some((f, x.line, x.from.max(1))) }
            });
        }
        Bottom::Usages => if let Some(i) = hits(app, l, ui, &app.usages) { let h = &app.usages[i]; go = Some((h.file, h.line, h.col)) },
        Bottom::Output => output(app, l, ui),
        Bottom::Debug => debug(app, l, ui),
    }
    if let Some((f, a, b)) = go { app.go(f, a, b) }
}
fn output(app: &mut App, l: &Look, ui: &mut Ui) {
    ScrollArea::vertical().id_salt("output").auto_shrink(false).stick_to_bottom(true).show_rows(ui, 20.0, app.output.len(), |ui, rows| for i in rows {
        ui.add(egui::Label::new(egui::RichText::new(&app.output[i]).font(mono(13.0)).color(if app.output[i].starts_with('›') { l.muted } else { l.text })).selectable(true).truncate());
    });
}
fn debug(app: &mut App, l: &Look, ui: &mut Ui) {
    if !app.stopped() { ui.label(egui::RichText::new(t!("Программа работает. Она остановится на точке останова или по кнопке «Пауза»")).color(l.muted)); return }
    let mut level = None;
    if let Some(x) = &app.fault { ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover()); look::icon(ui, r.center(), icons::CIRCLE_ALERT, 16.0, l.err); ui.add(egui::Label::new(egui::RichText::new(x.replace('\n', " ")).color(l.err)).truncate()) }); }
    ui.columns(3, |c| {
        look::heading(&mut c[0], l, t!("Переменные"));
        app.vars.draw(&mut c[0], l);
        look::heading(&mut c[1], l, t!("Стек"));
        let (p, s) = (app.project.clone(), app.session.as_ref());
        ScrollArea::vertical().id_salt("stack").auto_shrink(false).show(&mut c[1], |ui| {
          for (i, x) in s.iter().flat_map(|s| s.levels.iter().enumerate()) {
            let own = s.is_some_and(|s| s.level == i);
            // a line of a text that is no module: the line itself is shown, the whole of it on hovering
            if !x.code.is_empty() {
                let at = x.code.lines().nth((x.line as usize).saturating_sub(1)).unwrap_or("").trim();
                if line(ui, l, Line { icon: icons::BRACES, label: &x.method, note: &format!("{}: {at}", x.line), on: own, ..Default::default() }).on_hover_text(egui::RichText::new(&x.code).font(mono(13.0))).clicked() { level = Some(i) }
                continue
            }
            let title = p.as_ref().and_then(|p| Some(p.files[p.file(&x.module)?].shown())).unwrap_or(x.module.clone());
            if line(ui, l, Line { icon: icons::BRACES, label: &x.method, note: &format!("{}, {}", short(&title), x.line), on: own, ..Default::default() }).clicked() { level = Some(i) }
          }
          if let Some(s) = s.filter(|s| !s.job.is_empty()) { line(ui, l, Line { icon: icons::CLOCK, label: t!("Фоновое задание"), note: &s.job, ..Default::default() }).on_hover_text(&s.job); }
        });
        look::heading(&mut c[2], l, t!("Вычислить"));
        let ui = &mut c[2];
        if look::field(ui, l, "eval", t!("Выражение, Enter"), &mut app.eval).lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) { app.evaluate() }
        ui.add_space(4.0);
        output(app, l, ui);
    });
    app.ask_vars();
    if let Some(i) = level { app.level(i) }
}
fn palette(app: &mut App, l: &Look, ctx: &egui::Context) {
    let (up, down, enter, esc) = ctx.input_mut(|i| (i.consume_key(Modifiers::NONE, Key::ArrowUp), i.consume_key(Modifiers::NONE, Key::ArrowDown), i.consume_key(Modifiers::NONE, Key::Enter), i.consume_key(Modifiers::NONE, Key::Escape)));
    let n = app.palette.rows.len().max(1);
    if up { app.palette.at = (app.palette.at + n - 1) % n }
    if down { app.palette.at = (app.palette.at + 1) % n }
    if enter { return app.choose(app.palette.at) }
    let w = 600.0f32.min(ctx.content_rect().width() - 32.0);
    let mut pick = None;
    let area = egui::Area::new(Id::unique("palette-area")).order(egui::Order::Foreground).anchor(egui::Align2::CENTER_TOP, [0.0, 6.0]).show(ctx, |ui| Frame::popup(ui.style()).inner_margin(8).show(ui, |ui| {
        ui.set_width(w);
        if look::field(ui, l, "palette", t!("Объект, метод или команда. Начало: > команда, : строка, @ метод, / текст"), &mut app.palette.text).changed() { app.palette.at = 0; app.fill_palette() }
        ui.add_space(6.0);
        if app.palette.rows.is_empty() { ui.label(egui::RichText::new(t!("Ничего не найдено")).color(l.muted)); }
        let list = ScrollArea::vertical().max_height((ctx.content_rect().height() - 120.0).min(12.0 * ROW));
        list.show(ui, |ui| for (i, c) in app.palette.rows.iter().enumerate() {
            let r = line(ui, l, Line { icon: c.icon, label: &c.label, note: &c.note, on: i == app.palette.at, ..Default::default() });
            if i == app.palette.at && (up || down) { r.scroll_to_me(None) }
            if r.clicked() { pick = Some(i) }
        });
    }));
    let outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p)));
    if let Some(i) = pick { app.choose(i) } else if esc || outside && app.focus != Some("palette") { app.palette.open = false; app.focus = Some("code") }
}
fn question(app: &mut App, l: &Look, ctx: &egui::Context) {
    let Some((t, yes, no)) = app.question() else { return };
    let mut a = None;
    let m = egui::Modal::new(Id::unique("question")).frame(Frame::popup(&ctx.global_style()).inner_margin(20)).show(ctx, |ui| {
        ui.set_width(420.0);
        ui.label(egui::RichText::new(t).size(15.0));
        ui.add_space(20.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let y = main_button(ui, l, if app.ask == Ask::Left { icons::UNDO_2 } else { icons::SAVE }, yes, "Enter");
            if ui.memory(|m| m.focused().is_none()) || app.focus.is_some() { app.focus = None; y.request_focus() }
            if y.clicked() { a = Some(Some(true)) }
            if ui.button(no).clicked() { a = Some(Some(false)) }
            if ui.button(t!("Отмена")).clicked() { a = Some(None) }
        });
    });
    if let Some(a) = a { app.answer(a) } else if m.should_close() { app.answer(None) }
}
