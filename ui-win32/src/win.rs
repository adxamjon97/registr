use registr::interp::Interp;
use registr::login::{SignIn, Start};
use registr::meta::{Field, Kind};
use registr::ui::{balance, label, list, sections, title, Cell, Choice, Edit, Form, Table, LIMIT};
use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

// styles of labels: windows-sys keeps them in a module this program does not need
const SS_NOPREFIX: u32 = 0x80;
const SS_CENTERIMAGE: u32 = 0x200;

const NAV: usize = 1;
const FIND: usize = 2;
const LIST: usize = 3;
/// Buttons: what they do is their number.
const CREATE: usize = 10;
const OPEN: usize = 11;
const REFRESH: usize = 12;
const POST: usize = 13;
const SAVE: usize = 14;
const CLOSE: usize = 15;
/// Adds a row to the table number `id - ADD`; `DEL` deletes the selected one, `GRID` is the table itself.
const ADD: usize = 1000;
const DEL: usize = 2000;
const GRID: usize = 3000;
const TABS: usize = 1000;
/// Fields with values: `id - EDIT` is their place in `App::ctl`.
const EDIT: usize = 5000;
/// The least height of a table in a form.
const GRID_MIN: i32 = 220;

enum Page { List(usize, Table), Balance(usize, Table), Form(Box<Form>) }
struct App {
    i: Interp, page: Page, note: String,
    main: HWND, panel: HWND, nav: HWND, find: HWND, status: HWND, list: HWND,
    font: HFONT, bold: HFONT, big: HFONT, red: HBRUSH, dpi: u32,
    /// Controls of the page with their places before scrolling: x, y, w, h. A width of 0 takes the rest.
    kids: Vec<(HWND, [i32; 4])>,
    /// Fields of the head, in the order of the form.
    ctl: Vec<HWND>, banner: HWND,
    grids: Vec<HWND>,
    /// The one field open over a cell of a table: table, row, column.
    cell: Option<(HWND, usize, usize, usize)>,
    height: i32, scroll: i32,
    /// Rows of the list that pass the search.
    shown: Vec<usize>, buf: Vec<u16>,
}
thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }
/// Windows calls back while we call it: a message that comes in the middle of our own work gets `None`.
fn app<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> { APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f))) }
fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn text_of(h: HWND) -> String {
    // SAFETY: the buffer has room for the length Windows reports and its zero
    unsafe { let n = GetWindowTextLengthW(h); let mut b = vec![0u16; n as usize + 1]; let n = GetWindowTextW(h, b.as_mut_ptr(), b.len() as i32); String::from_utf16_lossy(&b[..n as usize]) }
}
fn send(h: HWND, m: u32, a: usize, b: isize) -> isize { unsafe { SendMessageW(h, m, a, b) } }
fn message(h: HWND, t: &str, flags: u32) -> i32 { unsafe { MessageBoxW(h, w(t).as_ptr(), w("Registr").as_ptr(), flags) } }

impl App {
    fn px(&self, x: i32) -> i32 { x * self.dpi as i32 / 96 }
    fn child(&self, parent: HWND, class: &str, t: &str, style: u32, ex: u32, id: usize) -> HWND {
        // SAFETY: the strings live until the call returns; Windows copies them
        unsafe {
            let h = CreateWindowExW(ex, w(class).as_ptr(), w(t).as_ptr(), WS_CHILD | WS_VISIBLE | style, 0, 0, 0, 0, parent, id as HMENU, GetModuleHandleW(null()), null());
            SendMessageW(h, WM_SETFONT, self.font as usize, 0);
            h
        }
    }
    fn put(&mut self, class: &str, t: &str, style: u32, id: usize, at: [i32; 4]) -> HWND {
        let ex = if matches!(class, "EDIT" | "SysListView32") { WS_EX_CLIENTEDGE } else { 0 };
        let h = self.child(self.panel, class, t, style, ex, id);
        self.kids.push((h, at));
        h
    }
    fn button(&mut self, t: &str, id: usize, x: &mut i32, y: i32, main: bool) {
        let n = 32 + t.chars().count() as i32 * 7;
        self.put("BUTTON", t, WS_TABSTOP | if main { BS_DEFPUSHBUTTON as u32 } else { 0 }, id, [*x, y, n, 28]);
        *x += n + 8;
    }
    fn fonts(&mut self) {
        // SAFETY: the structure is filled by Windows and its size is given
        unsafe {
            let mut m: NONCLIENTMETRICSW = zeroed();
            m.cbSize = size_of::<NONCLIENTMETRICSW>() as u32;
            SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, m.cbSize, &mut m as *mut _ as _, 0, self.dpi);
            for f in [self.font, self.bold, self.big] { if !f.is_null() { DeleteObject(f); } }
            let mut f = m.lfMessageFont;
            f.lfHeight = -self.px(14);
            self.font = CreateFontIndirectW(&f);
            f.lfWeight = 600;
            self.bold = CreateFontIndirectW(&f);
            f.lfHeight = -self.px(20);
            self.big = CreateFontIndirectW(&f);
        }
    }
    /// Shows the page anew.
    fn build(&mut self) {
        // SAFETY: every handle here was made by this program and is used on its own thread
        unsafe {
            SendMessageW(self.panel, WM_SETREDRAW, 0, 0);
            for (h, _) in self.kids.drain(..) { DestroyWindow(h); }
            self.ctl.clear();
            self.grids.clear();
            // it went with its table
            self.cell = None;
            (self.list, self.banner, self.scroll) = (null_mut(), null_mut(), 0);
            match std::mem::replace(&mut self.page, Page::List(0, Table { title: String::new(), head: vec![], rows: vec![], ids: vec![], sel: 0, cut: false })) {
                Page::Form(f) => { self.form(&f); self.page = Page::Form(f); }
                Page::List(m, t) => { self.table(&t, true); self.page = Page::List(m, t); self.filter(); }
                Page::Balance(m, t) => { self.table(&t, false); self.page = Page::Balance(m, t); self.filter(); }
            }
            self.place();
            if let Page::Form(f) = &self.page {
                let bad = f.tabs.iter().enumerate().find_map(|(t, x)| x.rows.iter().enumerate().find_map(|(r, c)| c.iter().position(|c| c.bad).map(|k| (t, r, k))));
                if let Some((t, r, k)) = bad.filter(|_| f.cells.iter().all(|c| !c.bad)) { self.edit(t, r, k); }
            }
            self.follow();
            SendMessageW(self.panel, WM_SETREDRAW, 1, 0);
            RedrawWindow(self.panel, null(), null_mut(), RDW_ERASE | RDW_INVALIDATE | RDW_ALLCHILDREN);
            SendMessageW(self.status, SB_SETTEXTW, 0, w(&self.note).as_ptr() as isize);
        }
    }
    fn head(&mut self, t: &str) {
        let h = self.put("STATIC", t, SS_NOPREFIX, 0, [16, 12, 0, 28]);
        send(h, WM_SETFONT, self.big as usize, 0);
    }
    fn table(&mut self, t: &Table, edit: bool) {
        self.head(&t.title);
        let mut x = 16;
        if edit { self.button("Создать  Ins", CREATE, &mut x, 48, true); self.button("Открыть  Enter", OPEN, &mut x, 48, false); }
        self.button("Обновить  F5", REFRESH, &mut x, 48, false);
        // the height of 0: down to the edge
        let h = self.grid(LIST, [16, 88, 0, 0]);
        for (k, (n, num)) in t.head.iter().enumerate() { self.column(h, k, n, *num, 160); }
        self.list = h;
    }
    fn filter(&mut self) {
        let need = text_of(self.find).trim().to_lowercase();
        let (Page::List(_, t) | Page::Balance(_, t)) = &self.page else { return };
        self.shown = (0..t.rows.len()).filter(|k| need.is_empty() || t.rows[*k].iter().any(|x| x.to_lowercase().contains(&need))).collect();
        self.note = if t.rows.is_empty() { "Пока ничего нет".into() } else if self.shown.is_empty() { "Ничего не найдено: измените текст поиска".into() } else if t.cut { format!("Показаны первые {LIMIT} строк") } else { format!("Строк: {}", self.shown.len()) };
        send(self.list, LVM_SETITEMCOUNT, self.shown.len(), 0);
        if !self.shown.is_empty() { select(self.list, 0); }
        send(self.status, SB_SETTEXTW, 0, w(&self.note).as_ptr() as isize);
    }
    fn form(&mut self, f: &Form) {
        let doc = self.i.cfg.objects[f.meta].kind == Kind::Document;
        let state = if !f.saved { "новый" } else if f.posted { "проведён" } else { "записан" };
        self.head(&format!("{} ({state})", title(&self.i, f.meta)));
        let mut x = 16;
        self.button(if doc { "Провести и закрыть  Ctrl+Enter" } else { "Записать и закрыть  Ctrl+Enter" }, POST, &mut x, 48, true);
        self.button("Записать  Ctrl+S", SAVE, &mut x, 48, false);
        self.button("Закрыть  Esc", CLOSE, &mut x, 48, false);
        let mut y = 92;
        if let Some((t, m)) = &f.error {
            let n = m.iter().map(|m| m.lines().count()).sum::<usize>() as i32 + 1;
            self.banner = self.put("STATIC", &format!("{t}\r\n{}", m.join("\r\n").replace('\n', "\r\n").replace("\r\r", "\r")), SS_NOPREFIX, 0, [16, y, 0, n * 20 + 4]);
            y += n * 20 + 16;
        }
        for (k, x) in f.fields.iter().enumerate() {
            let left = 16 + (k as i32 % 2) * 416;
            self.put("STATIC", &label(&x.name), SS_NOPREFIX | SS_CENTERIMAGE, 0, [left, y, 108, 26]);
            let mut at = [left + 112, y, 280, 26];
            // the height of a list includes its open part
            if matches!(f.cells[k].edit, Edit::Pick(_)) { at[3] = 300; }
            let h = self.field(self.panel, f, x, &f.cells[k], EDIT + k);
            self.kids.push((h, at));
            self.ctl.push(h);
            if k % 2 == 1 || k + 1 == f.fields.len() { y += 34; }
        }
        for (n, t) in f.tabs.iter().enumerate().take(TABS) {
            y += 12;
            let name = label(&self.i.cfg.objects[f.meta].tabs[t.index].name);
            let h = self.put("STATIC", &name, SS_NOPREFIX | SS_CENTERIMAGE, 0, [16, y, 160, 28]);
            send(h, WM_SETFONT, self.bold as usize, 0);
            let mut x = 184;
            self.button("Добавить строку  Ins", ADD + n, &mut x, y, false);
            self.button("Удалить строку  Del", DEL + n, &mut x, y, false);
            y += 36;
            // the last table takes the rest of the window
            let h = self.grid(GRID + n, [16, y, 0, if n + 1 == f.tabs.len() { 0 } else { GRID_MIN }]);
            self.column(h, 0, "№", false, 48);
            for (k, x) in t.fields.iter().enumerate() { self.column(h, k + 1, &label(&x.name), x.ty.num.is_some(), 180); }
            // SAFETY: the list owns the pictures and frees them; they only make the rows as high as a field
            send(h, LVM_SETIMAGELIST, LVSIL_SMALL as usize, unsafe { ImageList_Create(1, self.px(28), ILC_COLOR, 1, 1) } as isize);
            send(h, LVM_SETITEMCOUNT, t.rows.len(), 0);
            self.grids.push(h);
            y += GRID_MIN;
        }
        self.height = y + 16;
        let k = f.cells.iter().position(|c| c.bad).unwrap_or(0);
        // SAFETY: the handle is alive, it was made above
        if let Some(h) = self.ctl.get(k) { unsafe { SetFocus(*h); } }
    }
    fn grid(&mut self, id: usize, at: [i32; 4]) -> HWND {
        let h = self.put("SysListView32", "", WS_TABSTOP | WS_CLIPCHILDREN | LVS_REPORT | LVS_OWNERDATA | LVS_SINGLESEL | LVS_SHOWSELALWAYS | LVS_NOSORTHEADER, id, at);
        send(h, LVM_SETEXTENDEDLISTVIEWSTYLE, 0, (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_GRIDLINES * (id >= GRID) as u32) as isize);
        h
    }
    fn column(&self, h: HWND, k: usize, name: &str, num: bool, width: i32) {
        let mut n = w(name);
        // SAFETY: a zeroed column is valid, the text outlives the call
        let mut c: LVCOLUMNW = unsafe { zeroed() };
        (c.mask, c.fmt, c.cx, c.pszText) = (LVCF_TEXT | LVCF_FMT | LVCF_WIDTH, if num { LVCFMT_RIGHT } else { LVCFMT_LEFT }, self.px(width), n.as_mut_ptr());
        send(h, LVM_INSERTCOLUMNW, k, &c as *const _ as isize);
    }
    /// Makes a field with its value; the place is given to it later.
    fn field(&self, parent: HWND, f: &Form, x: &Field, c: &Cell, id: usize) -> HWND {
        match &c.edit {
            Edit::Text(s) => {
                let h = self.child(parent, "EDIT", s, WS_TABSTOP | ES_AUTOHSCROLL as u32 | if x.ty.num.is_some() { ES_RIGHT as u32 } else { 0 }, WS_EX_CLIENTEDGE, id);
                if !f.saved && matches!(x.low.as_str(), "номер" | "код") { send(h, EM_SETCUEBANNER, 1, w("Присвоится при записи").as_ptr() as isize); }
                h
            }
            Edit::Flag(b) => { let h = self.child(parent, "BUTTON", "", WS_TABSTOP | BS_AUTOCHECKBOX as u32, 0, id); send(h, BM_SETCHECK, *b as usize, 0); h }
            Edit::Pick(s) => {
                let h = self.child(parent, "COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32, 0, id);
                send(h, CB_ADDSTRING, 0, w("").as_ptr() as isize);
                let o = options(f, x, c);
                for o in &o { send(h, CB_ADDSTRING, 0, w(&o.text).as_ptr() as isize); }
                send(h, CB_SETCURSEL, s.as_ref().and_then(|s| o.iter().position(|o| o == s)).map_or(0, |n| n + 1), 0);
                h
            }
        }
    }
    /// Opens a field over a cell. A row past the end closes the field and leaves the table with the focus.
    fn edit(&mut self, t: usize, r: usize, k: usize) {
        self.close_cell();
        let Page::Form(f) = &self.page else { return };
        let (Some(tab), Some(g)) = (f.tabs.get(t), self.grids.get(t).copied()) else { return };
        // SAFETY: the handles are alive, the rectangle is ours
        unsafe {
            let (Some(x), Some(c)) = (tab.fields.get(k), tab.rows.get(r).and_then(|r| r.get(k))) else { SetFocus(g); return };
            select(g, r);
            send(g, LVM_ENSUREVISIBLE, r, 0);
            let mut at = RECT { left: LVIR_BOUNDS as i32, top: k as i32 + 1, right: 0, bottom: 0 };
            send(g, LVM_GETSUBITEMRECT, r, &mut at as *mut _ as isize);
            let mut all: RECT = zeroed();
            GetClientRect(g, &mut all);
            let by = if at.right > all.right { at.right - all.right } else if at.left < 0 { at.left } else { 0 };
            if by != 0 { send(g, LVM_SCROLL, by as usize, 0); at.left -= by; at.right -= by; }
            let h = self.field(g, f, x, c, EDIT);
            MoveWindow(h, at.left, at.top, at.right - at.left, if matches!(c.edit, Edit::Pick(_)) { self.px(300) } else { at.bottom - at.top }, 1);
            SetFocus(h);
            send(h, EM_SETSEL, 0, -1);
            self.cell = Some((h, t, r, k));
        }
    }
    /// Takes the value of the open cell into the form and closes its field.
    fn close_cell(&mut self) {
        let Some((h, t, r, k)) = self.cell.take() else { return };
        if let Page::Form(f) = &mut self.page {
            if let (Some(x), Some(c)) = (f.tabs[t].fields.get(k).cloned(), f.tabs[t].rows.get(r).and_then(|r| r.get(k)).cloned()) {
                let new = read(h, f, &x, &c);
                if !same(&new, &c.edit) { f.changed = true; f.tabs[t].rows[r][k].edit = new; }
            }
        }
        // SAFETY: the field was made by `edit` and is destroyed once
        unsafe { DestroyWindow(h); }
        send(self.grids[t], LVM_REDRAWITEMS, r, r as isize);
    }
    /// Goes to the next cell or to the one before. Past the last cell `add` makes a new row.
    fn step(&mut self, back: bool, add: bool) {
        let Some((_, t, r, k)) = self.cell else { return };
        let Page::Form(f) = &self.page else { return };
        let (n, rows) = (f.tabs[t].fields.len(), f.tabs[t].rows.len());
        match (r * n + k, back) {
            (0, true) => self.edit(t, rows, 0),
            (i, true) => self.edit(t, (i - 1) / n, (i - 1) % n),
            (i, false) if i + 1 == n * rows && add => self.command(ADD + t),
            (i, false) => self.edit(t, (i + 1) / n, (i + 1) % n),
        }
    }
    /// Takes what was typed from the controls into the form.
    fn collect(&mut self) {
        self.close_cell();
        let Page::Form(f) = &mut self.page else { return };
        for (k, h) in self.ctl.iter().enumerate() {
            let new = read(*h, f, &f.fields[k], &f.cells[k]);
            if !same(&new, &f.cells[k].edit) { f.changed = true; f.cells[k].edit = new; }
        }
    }
    fn place(&mut self) {
        // SAFETY: the handles are alive, the rectangle is ours
        unsafe {
            let mut r: RECT = zeroed();
            GetClientRect(self.panel, &mut r);
            let form = matches!(self.page, Page::Form(_));
            let full = if form { self.px(self.height) } else { 0 };
            self.scroll = self.scroll.clamp(0, (full - r.bottom).max(0));
            let s = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE | SIF_POS, nMin: 0, nMax: (full - 1).max(0), nPage: r.bottom.max(0) as u32, nPos: self.scroll, nTrackPos: 0 };
            SetScrollInfo(self.panel, SB_VERT, &s, 1);
            GetClientRect(self.panel, &mut r);
            for (h, [x, y, cx, cy]) in &self.kids {
                let (x, y) = (self.px(*x), self.px(*y));
                let cx = if *cx == 0 { r.right - x - self.px(16) } else { self.px(*cx) };
                let cy = if *cy == 0 { (r.bottom.max(full) - y - self.px(16)).max(self.px(if form { GRID_MIN } else { 0 })) } else { self.px(*cy) };
                SetWindowPos(*h, null_mut(), x, y - self.scroll, cx.max(0), cy.max(0), SWP_NOZORDER | SWP_NOACTIVATE);
            }
            if !self.list.is_null() {
                let n = send(send(self.list, LVM_GETHEADER, 0, 0) as HWND, HDM_GETITEMCOUNT, 0, 0).max(1);
                GetClientRect(self.list, &mut r);
                for k in 0..n { send(self.list, LVM_SETCOLUMNWIDTH, k as usize, r.right as isize / n); }
            }
        }
    }
    fn size(&mut self) {
        // SAFETY: as above
        unsafe {
            let mut r: RECT = zeroed();
            GetClientRect(self.main, &mut r);
            send(self.status, WM_SIZE, 0, 0);
            let mut s: RECT = zeroed();
            GetWindowRect(self.status, &mut s);
            let (left, top, bottom) = (self.px(208), self.px(44), r.bottom - (s.bottom - s.top));
            MoveWindow(self.find, self.px(8), self.px(9), left - self.px(16), self.px(26), 1);
            MoveWindow(self.nav, 0, top, left, bottom - top, 1);
            MoveWindow(self.panel, left, 0, r.right - left, bottom, 1);
        }
        self.place();
    }
    fn go(&mut self, m: usize) {
        let r = if matches!(self.i.cfg.objects[m].kind, Kind::Accum | Kind::Ledger) { balance(&self.i, m).map(|t| Page::Balance(m, t)) } else { list(&self.i, m).map(|t| Page::List(m, t)) };
        match r { Ok(p) => self.page = p, Err(x) => { self.note = x; send(self.status, SB_SETTEXTW, 0, w(&self.note).as_ptr() as isize); return; } }
        self.build();
        // SAFETY: the list was made by `build`
        unsafe { SetFocus(self.list); }
    }
    fn open(&mut self, m: usize, id: Option<[u8; 16]>) {
        match Form::open(&self.i, m, id) { Ok(f) => { self.page = Page::Form(f.into()); self.note.clear() } Err(x) => self.note = x }
        self.build();
    }
    fn write(&mut self, post: bool) {
        self.collect();
        let Page::Form(f) = &mut self.page else { return };
        let doc = self.i.cfg.objects[f.meta].kind == Kind::Document;
        let mode = if !doc { None } else if post || f.posted { Some("Проведение") } else { Some("Запись") };
        let ok = f.write(&self.i, mode);
        let (m, clean) = (f.meta, f.error.is_none());
        self.note = if ok { format!("{}: {}", title(&self.i, m), if mode == Some("Проведение") { "проведено" } else { "записано" }) } else { "Не записано: причина указана в форме".into() };
        if ok && post && clean { self.go(m) } else { self.build() }
    }
    fn command(&mut self, id: usize) {
        match id {
            CREATE => if let Page::List(m, _) = self.page { self.open(m, None) },
            OPEN => if let Page::List(m, t) = &self.page {
                let k = selected(self.list);
                if let Some(Some(id)) = self.shown.get(k).and_then(|k| t.ids.get(*k)) { let (m, id) = (*m, *id); self.open(m, Some(id)); }
            },
            REFRESH => if let Page::List(m, _) | Page::Balance(m, _) = self.page { self.go(m) },
            POST => self.write(true),
            SAVE => self.write(false),
            CLOSE => if let Page::Form(f) = &self.page { let m = f.meta; self.go(m) },
            FIND => { self.filter(); send(self.list, LVM_REDRAWITEMS, 0, self.shown.len() as isize); }
            i if (ADD..ADD + TABS).contains(&i) => {
                self.close_cell();
                let Page::Form(f) = &mut self.page else { return };
                let Some(n) = f.tabs.get(i - ADD).map(|t| t.rows.len()) else { return };
                f.add_row(i - ADD);
                f.changed = true;
                send(self.grids[i - ADD], LVM_SETITEMCOUNT, n + 1, 0);
                self.edit(i - ADD, n, 0);
            }
            i if (DEL..DEL + TABS).contains(&i) => {
                self.close_cell();
                let Page::Form(f) = &mut self.page else { return };
                let Some(t) = f.tabs.get_mut(i - DEL) else { return };
                let (g, r) = (self.grids[i - DEL], selected(self.grids[i - DEL]));
                if r >= t.rows.len() { return; }
                t.rows.remove(r);
                let n = t.rows.len();
                f.changed = true;
                send(g, LVM_SETITEMCOUNT, n, 0);
                if n > 0 { select(g, r.min(n - 1)); }
                // SAFETY: the table is alive while the form is shown
                unsafe { SetFocus(g); }
            }
            _ => {}
        }
    }
    /// Scrolls so that the field with the focus is seen.
    fn follow(&mut self) {
        // SAFETY: the handles are alive, the rectangle is ours
        unsafe {
            let on = GetFocus();
            let Some((_, at)) = self.kids.iter().find(|k| k.0 == on) else { return };
            if !matches!(self.page, Page::Form(_)) { return; }
            let mut r: RECT = zeroed();
            GetClientRect(self.panel, &mut r);
            let (top, low) = (self.px(at[1] - 16), self.px(at[1] + 48));
            let to = if top < self.scroll { top } else if low > self.scroll + r.bottom { low - r.bottom } else { return };
            self.scroll_to(to);
        }
    }
    fn scroll_to(&mut self, y: i32) {
        let old = self.scroll;
        self.scroll = y;
        self.place();
        // SAFETY: the panel is alive; moved controls leave traces unless all is painted anew
        if self.scroll != old { unsafe { RedrawWindow(self.panel, null(), null_mut(), RDW_ERASE | RDW_INVALIDATE | RDW_ALLCHILDREN); } }
    }
}
fn select(h: HWND, k: usize) {
    // SAFETY: a zeroed item is valid; the list reads only the state
    let mut i: LVITEMW = unsafe { zeroed() };
    (i.state, i.stateMask) = (LVIS_SELECTED | LVIS_FOCUSED, LVIS_SELECTED | LVIS_FOCUSED);
    send(h, LVM_SETITEMSTATE, k, &i as *const _ as isize);
}
fn selected(h: HWND) -> usize { send(h, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize) as usize }
/// What is typed in a field.
fn read(h: HWND, f: &Form, x: &Field, c: &Cell) -> Edit {
    match &c.edit {
        Edit::Text(_) => Edit::Text(text_of(h)),
        Edit::Flag(_) => Edit::Flag(send(h, BM_GETCHECK, 0, 0) == BST_CHECKED as isize),
        Edit::Pick(_) => { let n = send(h, CB_GETCURSEL, 0, 0); Edit::Pick(if n < 1 { None } else { options(f, x, c).get(n as usize - 1).cloned() }) }
    }
}
fn shown(e: &Edit) -> String { match e { Edit::Text(s) => s.clone(), Edit::Flag(b) => if *b { "Да".into() } else { String::new() }, Edit::Pick(p) => p.as_ref().map(|p| p.text.clone()).unwrap_or_default() } }
/// Items of a drop-down list. The one already chosen may be past the first 500: it goes last.
fn options(f: &Form, x: &Field, c: &Cell) -> Vec<Choice> {
    let mut o = f.options(x);
    if let Edit::Pick(Some(s)) = &c.edit { if !o.contains(s) { o.push(s.clone()); } }
    o
}
fn same(a: &Edit, b: &Edit) -> bool {
    match (a, b) { (Edit::Text(a), Edit::Text(b)) => a == b, (Edit::Flag(a), Edit::Flag(b)) => a == b, (Edit::Pick(a), Edit::Pick(b)) => a == b, _ => false }
}
/// Whether the form may be left: asks when something typed is not written. The question runs outside of `app`.
fn leave(h: HWND) -> bool {
    let changed = app(|a| { a.collect(); matches!(&a.page, Page::Form(f) if f.changed) }).unwrap_or(false);
    !changed || message(h, "Изменения не записаны. Закрыть форму без них?", MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES
}

extern "system" fn main_proc(h: HWND, m: u32, a: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: the pointers in the messages come from Windows and are valid while the message is handled
    unsafe {
        match m {
            WM_SIZE => { app(App::size); return 0; }
            WM_COMMAND => {
                let (id, code) = (a & 0xffff, (a >> 16) as u32);
                match id {
                    FIND => if code == EN_CHANGE { app(|a| a.command(FIND)); },
                    CLOSE => if leave(h) { app(|a| a.command(CLOSE)); },
                    // a button; notices of fields are not needed: they are read when the form is written
                    CREATE..=SAVE => { app(|a| a.command(id)); }
                    _ if code == BN_CLICKED && (ADD..GRID).contains(&id) => { app(|a| a.command(id)); }
                    _ => {}
                }
                return 0;
            }
            WM_NOTIFY => {
                let n = &*(l as *const NMHDR);
                match (n.idFrom, n.code) {
                    (NAV, TVN_SELCHANGINGW) => {
                        // the selection before the window is ready, or from the program itself
                        let ready = app(|_| ()).is_some();
                        return if ready && !leave(h) { 1 } else { 0 };
                    }
                    (NAV, TVN_SELCHANGEDW) => { let k = (*(l as *const NMTREEVIEWW)).itemNew.lParam; if k >= 0 { app(|a| { SetWindowTextW(a.find, w("").as_ptr()); a.go(k as usize) }); } }
                    (LIST, LVN_GETDISPINFOW) => {
                        let i = &mut (*(l as *mut NMLVDISPINFOW)).item;
                        let ok = app(|a| if let Page::List(_, t) | Page::Balance(_, t) = &a.page {
                            if let Some(s) = a.shown.get(i.iItem as usize).and_then(|k| t.rows[*k].get(i.iSubItem as usize)) { if i.mask & LVIF_TEXT != 0 { a.buf = w(s); i.pszText = a.buf.as_mut_ptr(); } }
                        });
                        if ok.is_none() { InvalidateRect(n.hwndFrom, null(), 0); }
                    }
                    (g, LVN_GETDISPINFOW) if (GRID..GRID + TABS).contains(&g) => {
                        let i = &mut (*(l as *mut NMLVDISPINFOW)).item;
                        let ok = app(|a| if let Page::Form(f) = &a.page {
                            let Some(row) = f.tabs.get(g - GRID).and_then(|t| t.rows.get(i.iItem as usize)) else { return };
                            if i.mask & LVIF_TEXT == 0 { return; }
                            a.buf = w(&match i.iSubItem { 0 => (i.iItem + 1).to_string(), k => row.get(k as usize - 1).map(|c| shown(&c.edit)).unwrap_or_default() });
                            i.pszText = a.buf.as_mut_ptr();
                        });
                        // painted in the middle of our own work: paint again when it is over
                        if ok.is_none() { InvalidateRect(n.hwndFrom, null(), 0); }
                    }
                    (g, NM_CLICK) if (GRID..GRID + TABS).contains(&g) => { let i = &*(l as *const NMITEMACTIVATE); if i.iItem >= 0 { app(|a| a.edit(g - GRID, i.iItem as usize, (i.iSubItem as usize).max(1) - 1)); } }
                    // the open field does not move with the rows
                    (g, LVN_BEGINSCROLL) if (GRID..GRID + TABS).contains(&g) => { app(App::close_cell); }
                    (LIST, NM_DBLCLK) => { app(|a| a.command(OPEN)); }
                    _ => {}
                }
                return 0;
            }
            WM_CLOSE => { if leave(h) { DestroyWindow(h); } return 0; }
            WM_DPICHANGED => {
                let r = &*(l as *const RECT);
                app(|x| { x.collect(); x.dpi = (a & 0xffff) as u32; x.fonts(); for h in [x.nav, x.find, x.status] { send(h, WM_SETFONT, x.font as usize, 1); } x.build(); });
                SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                return 0;
            }
            WM_GETMINMAXINFO => { let i = &mut *(l as *mut MINMAXINFO); let d = GetDpiForWindow(h).max(96) as i32; i.ptMinTrackSize = POINT { x: 800 * d / 96, y: 480 * d / 96 }; return 0; }
            WM_DESTROY => { PostQuitMessage(0); return 0; }
            _ => {}
        }
        DefWindowProcW(h, m, a, l)
    }
}
extern "system" fn panel_proc(h: HWND, m: u32, a: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: as in `main_proc`
    unsafe {
        match m {
            WM_COMMAND | WM_NOTIFY => return SendMessageW(GetParent(h), m, a, l),
            WM_CTLCOLORSTATIC => {
                let c = app(|x| if x.banner == l as HWND { SetTextColor(a as HDC, 0x001e26b3); SetBkColor(a as HDC, 0x00e9ebfc); x.red } else { SetBkMode(a as HDC, TRANSPARENT as i32); GetSysColorBrush(COLOR_WINDOW) });
                return c.unwrap_or(GetSysColorBrush(COLOR_WINDOW)) as isize;
            }
            WM_VSCROLL | WM_MOUSEWHEEL => {
                app(|x| {
                    let mut r: RECT = zeroed();
                    GetClientRect(h, &mut r);
                    let line = x.px(32);
                    let by = if m == WM_MOUSEWHEEL { -((a >> 16) as i16 as i32) * line / 40 } else {
                        match (a & 0xffff) as i32 {
                            SB_LINEUP => -line, SB_LINEDOWN => line, SB_PAGEUP => -r.bottom, SB_PAGEDOWN => r.bottom,
                            SB_THUMBTRACK | SB_THUMBPOSITION => { let mut s: SCROLLINFO = zeroed(); (s.cbSize, s.fMask) = (size_of::<SCROLLINFO>() as u32, SIF_TRACKPOS); GetScrollInfo(h, SB_VERT, &mut s); s.nTrackPos - x.scroll }
                            _ => 0,
                        }
                    };
                    x.scroll_to(x.scroll + by);
                });
                return 0;
            }
            _ => {}
        }
        DefWindowProcW(h, m, a, l)
    }
}
/// Keys that work anywhere in the window. By the key, not by the letter: the layout does not matter.
fn key(main: HWND, m: &MSG) -> bool {
    if m.message != WM_KEYDOWN { return false; }
    // SAFETY: asks for the state of a key
    let ctrl = unsafe { GetKeyState(VK_CONTROL as i32) } < 0;
    let Some((form, list, cell, grid)) = app(|a| (matches!(a.page, Page::Form(_)), a.list, a.cell, a.grids.iter().position(|g| *g == m.hwnd))) else { return false };
    let k = m.wParam as u16;
    if let Some((h, t, r, _)) = cell.filter(|c| c.0 == m.hwnd && !ctrl) {
        // an open list has its own Enter and Esc
        let open = send(h, CB_GETDROPPEDSTATE, 0, 0) != 0;
        // SAFETY: asks for the state of a key
        let back = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
        match k {
            VK_TAB => { app(|a| a.step(back, false)); return true; }
            VK_RETURN if !open => { app(|a| a.step(back, true)); return true; }
            VK_ESCAPE if !open => { app(|a| a.edit(t, usize::MAX, 0)); return true; }
            VK_INSERT => { app(|a| a.command(ADD + t)); return true; }
            VK_UP | VK_DOWN if !open && send(h, CB_GETCOUNT, 0, 0) == 0 => { app(|a| { let (_, _, _, c) = a.cell?; let to = if k == VK_UP { r.checked_sub(1)? } else { r + 1 }; if let Page::Form(f) = &a.page { if to < f.tabs[t].rows.len() { a.edit(t, to, c) } } Some(()) }); return true; }
            _ => {}
        }
        return false;
    }
    let id = match k {
        VK_RETURN | VK_F2 if !ctrl && grid.is_some() => { app(|a| { let t = grid.unwrap_or(0); a.edit(t, selected(m.hwnd), 0) }); return true; }
        VK_DELETE if grid.is_some() => DEL + grid.unwrap_or(0),
        VK_INSERT if grid.is_some() => ADD + grid.unwrap_or(0),
        VK_RETURN if ctrl && form => POST,
        VK_S if ctrl && form => SAVE,
        VK_F if ctrl => { app(|a| unsafe { SetFocus(a.find); }); return true; }
        VK_INSERT if !ctrl => if form { ADD } else { CREATE },
        VK_F5 if !form => REFRESH,
        VK_ESCAPE if form => CLOSE,
        VK_RETURN if !form && m.hwnd == list => OPEN,
        _ => return false,
    };
    // SAFETY: the window is alive while its messages are read
    unsafe { SendMessageW(main, WM_COMMAND, id, 0); }
    true
}

// ---- the screen of entry: a base with users asks who works. The state is `registr::login::SignIn`, this only shows it.

/// Buttons of the screen: `IDOK` and `IDCANCEL`, so that Enter and Esc anywhere in the window come to them.
const G_OK: usize = 1;
const G_CANCEL: usize = 2;
const G_NAME: usize = 3;
const G_PASSWORD: usize = 4;
struct Gate { sign: Box<SignIn>, name: HWND, password: HWND, said: HWND, /** The base, once the person has entered. */ done: Option<Interp> }
thread_local! { static GATE: RefCell<Option<Gate>> = const { RefCell::new(None) }; }
fn gated<T>(f: impl FnOnce(&mut Gate) -> T) -> Option<T> { GATE.with(|g| g.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f))) }
/// The font of messages of the system, `height` points high at 96 dpi.
fn font_of(dpi: u32, height: i32) -> HFONT {
    // SAFETY: the structure is filled by Windows and its size is given
    unsafe {
        let mut m: NONCLIENTMETRICSW = zeroed();
        m.cbSize = size_of::<NONCLIENTMETRICSW>() as u32;
        SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS, m.cbSize, &mut m as *mut _ as _, 0, dpi);
        let mut f = m.lfMessageFont;
        f.lfHeight = -(height * dpi as i32 / 96);
        CreateFontIndirectW(&f)
    }
}
/// Asks for the name and the password in a window of its own, until they are right. `None`: the person left.
fn gate(sign: Box<SignIn>, shown: &str) -> Result<Option<Interp>, String> {
    // SAFETY: plain window creation on one thread; the class structures and strings live until the calls return
    unsafe {
        let inst = GetModuleHandleW(null());
        let class = w("RegistrGate");
        let mut c: WNDCLASSEXW = zeroed();
        (c.cbSize, c.lpfnWndProc, c.hInstance, c.hCursor, c.lpszClassName, c.hbrBackground) = (size_of::<WNDCLASSEXW>() as u32, Some(gate_proc as WNDPROC_), inst, LoadCursorW(null_mut(), IDC_ARROW), class.as_ptr(), (COLOR_BTNFACE + 1) as HBRUSH);
        if RegisterClassExW(&c) == 0 { return Err("Windows не создал класс окна".into()); }
        let dpi = GetDpiForSystem().max(96);
        let px = |x: i32| x * dpi as i32 / 96;
        let (cw, ch) = (px(440), px(320));
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let h = CreateWindowExW(WS_EX_DLGMODALFRAME | WS_EX_CONTROLPARENT, class.as_ptr(), w(&format!("{shown} - Registr")).as_ptr(), WS_CAPTION | WS_SYSMENU, (sw - cw) / 2, (sh - ch) / 2, cw, ch, null_mut(), null_mut(), inst, null());
        if h.is_null() { return Err("Windows не создал окно".into()); }
        let font = font_of(dpi, 14);
        let mut r: RECT = zeroed();
        GetClientRect(h, &mut r);
        let child = |class: &str, t: &str, style: u32, ex: u32, id: usize, at: [i32; 4]| {
            let c = CreateWindowExW(ex, w(class).as_ptr(), w(t).as_ptr(), WS_CHILD | WS_VISIBLE | style, px(at[0]), px(at[1]), if at[2] == 0 { r.right - 2 * px(20) } else { px(at[2]) }, px(at[3]), h, id as HMENU, inst, null());
            SendMessageW(c, WM_SETFONT, font as usize, 0);
            c
        };
        child("STATIC", "В базе есть пользователи. Кто работает?", SS_NOPREFIX, 0, 0, [20, 16, 0, 20]);
        child("STATIC", "Имя пользователя", SS_NOPREFIX, 0, 0, [20, 48, 0, 18]);
        // a list to choose from, and a field to type any other name
        let name = child("COMBOBOX", "", WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWN as u32 | CBS_AUTOHSCROLL as u32, 0, G_NAME, [20, 68, 0, 200]);
        for n in &sign.names { SendMessageW(name, CB_ADDSTRING, 0, w(n).as_ptr() as isize); }
        SetWindowTextW(name, w(&sign.name).as_ptr());
        child("STATIC", "Пароль", SS_NOPREFIX, 0, 0, [20, 108, 0, 18]);
        let password = child("EDIT", "", WS_TABSTOP | ES_PASSWORD as u32 | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, G_PASSWORD, [20, 128, 0, 26]);
        send(password, EM_SETCUEBANNER, 1, w("Пусто, если пароля нет").as_ptr() as isize);
        let said = child("STATIC", &sign.error, SS_NOPREFIX, 0, 0, [20, 168, 0, 40]);
        let (bw, by) = (110, (r.bottom - px(20) - px(30)) * 96 / dpi as i32);
        let right = r.right * 96 / dpi as i32 - 20;
        child("BUTTON", "Войти", WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 0, G_OK, [right - 2 * bw - 8, by, bw, 30]);
        child("BUTTON", "Выйти", WS_TABSTOP, 0, G_CANCEL, [right - bw, by, bw, 30]);
        SetFocus(if sign.name.trim().is_empty() { name } else { password });
        GATE.with(|g| *g.borrow_mut() = Some(Gate { sign, name, password, said, done: None }));
        ShowWindow(h, SW_SHOW);
        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(h, &m) != 0 { continue; }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        DeleteObject(font);
        UnregisterClassW(class.as_ptr(), inst);
        Ok(GATE.with(|g| g.borrow_mut().take()).and_then(|g| g.done))
    }
}
extern "system" fn gate_proc(h: HWND, m: u32, a: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: as in `main_proc`
    unsafe {
        match m {
            WM_COMMAND => {
                match a & 0xffff {
                    G_OK => {
                        // the password goes from the field to the base and is gone from both; a wrong one is told under the field
                        let entered = gated(|g| {
                            (g.sign.name, g.sign.password) = (text_of(g.name), text_of(g.password));
                            SetWindowTextW(g.password, w("").as_ptr());
                            match g.sign.enter() {
                                Some(i) => { g.done = Some(i); true }
                                None => { SetWindowTextW(g.said, w(&g.sign.error).as_ptr()); SetFocus(if g.sign.name.trim().is_empty() { g.name } else { g.password }); false }
                            }
                        });
                        if entered == Some(true) { DestroyWindow(h); }
                    }
                    G_CANCEL => { DestroyWindow(h); }
                    _ => {}
                }
                return 0;
            }
            WM_CTLCOLORSTATIC => {
                if gated(|g| g.said == l as HWND).unwrap_or(false) { SetTextColor(a as HDC, 0x001e26b3); }
                SetBkMode(a as HDC, TRANSPARENT as i32);
                return GetSysColorBrush(COLOR_BTNFACE) as isize;
            }
            WM_CLOSE => { DestroyWindow(h); return 0; }
            WM_DESTROY => { PostQuitMessage(0); return 0; }
            _ => {}
        }
        DefWindowProcW(h, m, a, l)
    }
}

fn start(cfg: &str, base: &str) -> Result<HWND, String> {
    // the password of an address must not get to the screen
    let shown = if base.contains("://") { "PostgreSQL" } else { base.rsplit(['/', '\\']).next().unwrap_or(base) };
    let i = match SignIn::start(std::path::Path::new(cfg), base)? { Start::Open(i) => i, Start::Ask(s) => match gate(s, shown)? { Some(i) => i, None => return Err(String::new()) } };
    let s = sections(&i);
    let first = s.first().and_then(|s| s.1.first()).copied().ok_or("В конфигурации нет документов и справочников")?;
    let user = i.user_name();
    let caption = if user.is_empty() { format!("{shown} - Registr") } else { format!("{shown}, {user} - Registr") };
    // SAFETY: plain window creation; the class structures and strings live until the calls return
    unsafe {
        InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_LISTVIEW_CLASSES | ICC_TREEVIEW_CLASSES | ICC_BAR_CLASSES });
        let inst = GetModuleHandleW(null());
        for (n, p) in [("Registr", main_proc as WNDPROC_), ("RegistrPanel", panel_proc)] {
            let n = w(n);
            let mut c: WNDCLASSEXW = zeroed();
            (c.cbSize, c.lpfnWndProc, c.hInstance, c.hCursor, c.lpszClassName, c.hbrBackground) = (size_of::<WNDCLASSEXW>() as u32, Some(p), inst, LoadCursorW(null_mut(), IDC_ARROW), n.as_ptr(), (COLOR_WINDOW + 1) as HBRUSH);
            if RegisterClassExW(&c) == 0 { return Err("Windows не создал класс окна".into()); }
        }
        let main = CreateWindowExW(WS_EX_CONTROLPARENT, w("Registr").as_ptr(), w(&caption).as_ptr(), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, 1280, 720, null_mut(), null_mut(), inst, null());
        if main.is_null() { return Err("Windows не создал окно".into()); }
        let dpi = GetDpiForWindow(main).max(96);
        let empty = Table { title: String::new(), head: vec![], rows: vec![], ids: vec![], sel: 0, cut: false };
        let mut a = App { i, page: Page::List(first, empty), note: String::new(), main, panel: null_mut(), nav: null_mut(), find: null_mut(), status: null_mut(), list: null_mut(),
            font: null_mut(), bold: null_mut(), big: null_mut(), red: CreateSolidBrush(0x00e9ebfc), dpi, kids: vec![], ctl: vec![], grids: vec![], cell: None, banner: null_mut(), height: 0, scroll: 0, shown: vec![], buf: vec![] };
        a.fonts();
        a.find = a.child(main, "EDIT", "", WS_TABSTOP | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE, FIND);
        send(a.find, EM_SETCUEBANNER, 1, w("Поиск, Ctrl+F").as_ptr() as isize);
        a.nav = a.child(main, "SysTreeView32", "", WS_TABSTOP | TVS_SHOWSELALWAYS | TVS_FULLROWSELECT | TVS_HASBUTTONS | TVS_LINESATROOT, 0, NAV);
        a.panel = a.child(main, "RegistrPanel", "", WS_CLIPCHILDREN | WS_VSCROLL, WS_EX_CONTROLPARENT, 0);
        a.status = a.child(main, "msctls_statusbar32", "", SBARS_SIZEGRIP, 0, 0);
        let mut on = 0;
        for (n, items) in s {
            let add = |parent: isize, t: &str, k: isize| {
                let mut t = w(t);
                let mut i: TVINSERTSTRUCTW = zeroed();
                (i.hParent, i.hInsertAfter) = (parent, TVI_LAST);
                let mut x: TVITEMW = zeroed();
                (x.mask, x.pszText, x.lParam, x.state, x.stateMask) = (TVIF_TEXT | TVIF_PARAM | TVIF_STATE, t.as_mut_ptr(), k, TVIS_EXPANDED, TVIS_EXPANDED);
                i.Anonymous.item = x;
                send(a.nav, TVM_INSERTITEMW, 0, &i as *const _ as isize)
            };
            let top = add(TVI_ROOT, n, -1);
            for m in items { let h = add(top, &title(&a.i, m), m as isize); if m == first { on = h; } }
        }
        let nav = a.nav;
        a.size();
        APP.with(|x| *x.borrow_mut() = Some(a));
        send(nav, TVM_SELECTITEM, TVGN_CARET as usize, on);
        ShowWindow(main, SW_SHOWDEFAULT);
        Ok(main)
    }
}
#[allow(non_camel_case_types)]
type WNDPROC_ = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

pub fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [cfg, base] = &a[..] else { message(null_mut(), "Запуск: registr-win32 <папка конфигурации> <файл базы>", MB_ICONINFORMATION); std::process::exit(2) };
    // an empty error: the person left the screen of entry
    let main = match start(cfg, base) { Ok(h) => h, Err(x) if x.is_empty() => return, Err(x) => { message(null_mut(), &x, MB_ICONERROR); std::process::exit(1) } };
    // SAFETY: the usual loop of messages of one thread
    unsafe {
        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if key(main, &m) { continue; }
            if IsDialogMessageW(main, &m) != 0 {
                if m.message == WM_KEYDOWN && m.wParam as u16 == VK_TAB { app(App::follow); }
                continue;
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    // closes the base
    APP.with(|a| a.borrow_mut().take());
}
