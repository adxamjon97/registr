//! `--serve <configuration> [<base>] [<address>]`: the window of a user in a browser of any device. This program gives the page and
//! carries windows, `registr::relay`; each window is a process of its own, `remote.rs`.
use registr::relay::{Guest, Leaf, Relay, Rules};
use registr::seal::Seal;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

const ADDRESS: &str = "127.0.0.1:8088";
/// A phone sleeps, a train goes through a tunnel: the window waits so long.
const PATIENCE: Duration = Duration::from_secs(600);
const WINDOWS: usize = 64;
const TICK: Duration = Duration::from_secs(1);

const LEAVES: &[Leaf] = &[
    Leaf { path: "/", kind: "text/html; charset=utf-8", body: include_bytes!("../web/index.html") },
    Leaf { path: "/page.js", kind: "text/javascript; charset=utf-8", body: include_bytes!("../web/page.js") },
    Leaf { path: "/page.css", kind: "text/css; charset=utf-8", body: include_bytes!("../web/page.css") },
    Leaf { path: "/app.webmanifest", kind: "application/manifest+json", body: include_bytes!("../web/app.webmanifest") },
    Leaf { path: "/icon.png", kind: "image/png", body: include_bytes!("../web/icon.png") },
];

/// What a device has chosen is kept under its name: language, colours, the last user.
fn settings(guest: &Guest) -> PathBuf { crate::bases::crash().with_file_name("devices").join(&guest.device) }
/// A new device looks as its system does until its person chooses.
fn prepare(folder: &Path) {
    let bases = folder.join("bases.txt");
    if !bases.exists() && let Err(error) = crate::bases::keep(&bases, "auto\n") { eprintln!("registr-studio: {}: {error}", bases.display()) }
}

pub fn run(configuration: &str, base: String, address: Option<String>) -> Result<(), String> {
    let source = registr::source::Source::find(Path::new(configuration))?;
    if source.estimate().is_ok_and(|estimate| estimate.is_none()) { source.prepare(&Default::default())?; }
    let var = |name: &str| std::env::var(name).unwrap_or_default().trim().to_string();
    let seal = Some(var("REGISTR_HTTP_CERT")).filter(|file| !file.is_empty()).map(|file| Seal::read(&file, &var("REGISTR_HTTP_KEY")).map(Arc::new)).transpose()?;
    let own = std::env::current_exe().map_err(|error| error.to_string())?;
    let configuration = configuration.to_string();
    let program = move |guest: &Guest| {
        let folder = settings(guest);
        prepare(&folder);
        let mut window = Command::new(&own);
        window.args(["--window", &configuration]).env("REGISTR_SETTINGS", folder).env("REGISTR_FRAME", "system");
        // an address may hold a password; whoever comes enters under his own name
        if !guest.is_near { window.env(crate::login::FAR, "1"); }
        window.env(crate::app::BASE, &base).env_remove("REGISTR_USER").env_remove("REGISTR_PASSWORD");
        window
    };
    registr::host::listen();
    let address = address.unwrap_or_else(|| ADDRESS.into());
    let relay = Relay::start(Rules { address, seal, leaves: LEAVES, program: Box::new(program), patience: PATIENCE, windows: WINDOWS })?;
    println!("{}", relay.origin());
    if !relay.address().ip().is_loopback() && !relay.origin().starts_with("https") { eprintln!("{}", t!("Внимание: сервер виден другим компьютерам, а шифрования нет. Укажите сертификат в REGISTR_HTTP_CERT и REGISTR_HTTP_KEY или поставьте перед сервером обратный прокси с HTTPS")) }
    while registr::host::rest(TICK) {}
    Ok(())
}
