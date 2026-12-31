//! What draws the window. OpenGL comes first. Windows without a driver of the video card has only OpenGL 1.1: there the program starts once more with Direct3D 12, which Windows can also count on the processor, and remembers it.
use eframe::NativeOptions;
use eframe::egui::Context;
use std::path::PathBuf;
use std::time::Duration;

/// A file for a picture of the window: it is saved once the window has settled, then the program ends. For checks on computers nobody sits at.
const SHOT: &str = "REGISTR_SHOT";
const SETTLED: Duration = Duration::from_secs(4);

/// The way of drawing for this start.
pub fn prepare(options: &mut NativeOptions) {
    options.renderer = eframe::Renderer::Glow;
    #[cfg(windows)]
    windows::prepare(options);
}

/// The window did not open. Tries the other way of drawing, else tells the person: a program without a console must not end in silence.
pub fn failed(error: &eframe::Error) -> ! {
    eprintln!("registr-studio: {error}");
    #[cfg(windows)]
    windows::failed(error);
    std::process::exit(1)
}

/// The window is there.
pub fn opened(ctx: &Context) {
    #[cfg(windows)]
    windows::remember();
    let Some(file) = std::env::var_os(SHOT).map(PathBuf::from) else { return };
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SETTLED);
        ctx.request_screenshot(move |image| {
            let colours: Vec<u8> = image.pixels().iter().flat_map(|pixel| [pixel.r(), pixel.g(), pixel.b()]).collect();
            let [width, height] = image.resolution();
            let saved = std::fs::write(&file, registr::picture::to_png(width, height, &colours));
            if let Err(error) = &saved { eprintln!("registr-studio: {}: {error}", file.display()) }
            std::process::exit(i32::from(saved.is_err()))
        });
        ctx.request_repaint();
    });
}

#[cfg(windows)]
mod windows {
    use super::*;

    /// The way of drawing this start is asked for: one of the two below.
    const DRAW: &str = "REGISTR_DRAW";
    const DIRECT: &str = "direct3d";
    const OPEN: &str = "opengl";

    /// Is there when Direct3D has worked where OpenGL has not: the next start does not try in vain.
    fn note() -> PathBuf { crate::bases::crash().with_file_name("direct3d") }
    fn asked() -> Option<String> { std::env::var(DRAW).ok().map(|name| name.to_lowercase()) }
    fn direct() -> bool { asked().map_or_else(|| note().exists(), |name| name == DIRECT) }

    pub fn prepare(options: &mut NativeOptions) {
        if !direct() { return }
        options.renderer = eframe::Renderer::Wgpu;
        if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup { setup.instance_descriptor.backends = wgpu::Backends::DX12 }
    }
    pub fn remember() {
        if asked().is_none_or(|name| name != DIRECT) { return }
        let note = note();
        let _ = note.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(note, "");
    }
    pub fn failed(error: &eframe::Error) {
        if asked().is_none() {
            let other = if direct() { OPEN } else { DIRECT };
            let _ = std::fs::remove_file(note());
            if let Some(code) = again(other) { std::process::exit(code) }
        }
        // a new version that is only being checked tells the program that asks
        if std::env::args().any(|word| word == "--health") { return }
        let text = format!("{}\n\n{error}", t!("Окно не открылось. Установите драйвер видеокарты с сайта её производителя и запустите программу ещё раз."));
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Registr").set_description(text).show();
    }
    /// The same command line drawn in another way; the code it ended with. The window cannot be tried twice in one process.
    fn again(way: &str) -> Option<i32> {
        let status = std::process::Command::new(std::env::current_exe().ok()?).args(std::env::args_os().skip(1)).env(DRAW, way).status().ok()?;
        Some(status.code().unwrap_or(1))
    }
}
