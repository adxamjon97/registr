//! Quiet updates: a new version is taken while the old one works, and gives its place back when it shows no window.
//! The programs here are scripts that behave as a good or a bad version.
#![cfg(unix)]
use registr::release::{self, Order};
use registr::upgrade::{self, Choice, Presence, Settings, Switch};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// A folder of its own with a source of releases, an installed program and a place for versions.
struct Stand { root: PathBuf, key: String }

impl Drop for Stand { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.root); } }

fn script(path: &Path, text: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{text}\n")).unwrap();
    std::fs::set_permissions(path, PermissionsExt::from_mode(0o755)).unwrap();
}

impl Stand {
    fn new(name: &str) -> Stand {
        let root = std::env::temp_dir().join(format!("registr-upgrade-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("installed")).unwrap();
        let key = release::new_key(&root.join("key")).unwrap();
        let stand = Stand { root, key };
        stand.program(&stand.installed(), "0.3.1", "exit 0");
        stand
    }

    fn installed(&self) -> PathBuf { self.root.join("installed") }

    fn all(&self) -> PathBuf { self.root.join("versions") }

    fn program(&self, folder: &Path, version: &str, window: &str) {
        std::fs::create_dir_all(folder).unwrap();
        script(&folder.join("registr"), &format!("echo {version}"));
        script(&folder.join("registr-studio"), window);
    }

    /// Signs a version and puts it where releases are taken from.
    fn release(&self, version: &str, window: &str) {
        let folder = self.root.join(format!("build-{version}"));
        self.program(&folder, version, window);
        let signed = self.root.join("signed");
        let order = Order { platform: true, name: "registr".into(), version: version.into(), ..Order::default() };
        release::sign(&self.root.join("key"), &order, &folder, &signed).unwrap();
        let (signed, site) = (signed.to_string_lossy().into_owned(), self.root.join("site").to_string_lossy().into_owned());
        release::sign_command(&["--site", &signed, &site]).unwrap();
    }

    fn settings(&self) -> Settings {
        let mut settings = Settings::read(&self.root.join("update.txt"));
        (settings.address, settings.key) = (self.root.join("site").to_string_lossy().into_owned(), self.key.clone());
        settings
    }

    fn take(&self) -> Result<(), String> {
        let settings = self.settings();
        let manifest = upgrade::find(&settings, "0.3.1")?.ok_or("nothing new")?;
        upgrade::prepare(&settings, &manifest, &self.installed(), &self.all())
    }

    fn switch(&self) -> Switch { upgrade::switch(&self.all(), "0.3.1", &self.installed(), Presence::enter(&self.all())) }

    fn current(&self) -> Option<PathBuf> { release::pointed(&upgrade::place(&self.all())) }
}

#[test]
fn a_new_version_waits_and_takes_over_when_the_last_window_is_closed() {
    let stand = Stand::new("good");
    assert!(upgrade::find(&stand.settings(), "0.3.1").is_err(), "a folder that is not there is told about");
    stand.release("0.3.2", "exit 0");
    stand.take().unwrap();
    assert_eq!(upgrade::prepared(&stand.all(), "0.3.1").as_deref(), Some("0.3.2"), "the version waits");
    assert_eq!(stand.current(), None, "nothing is switched while a person works");
    let other = Presence::enter(&stand.all());
    assert_eq!(stand.switch(), Switch::Busy, "another window is open");
    assert!(!Presence::enter(&stand.all()).is_alone(), "two windows");
    drop(other);
    assert!(Presence::enter(&stand.all()).is_alone(), "one window");
    assert_eq!(stand.switch(), Switch::Done, "the last window is closed");
    assert_eq!(stand.current(), Some(stand.all().join("registr/0.3.2")), "the new version works");
    assert_eq!(stand.switch(), Switch::Nothing, "nothing waits any more");
    upgrade::confirm(&stand.all());
    assert_eq!(upgrade::previous(&stand.all()).map(|old| old.0).as_deref(), Some("0.3.1"), "there is a way back");
    upgrade::go_back(&stand.all()).unwrap();
    assert_eq!(stand.current(), Some(stand.installed()), "the person has gone back");
}

#[test]
fn a_version_that_shows_no_window_is_not_switched_to() {
    let stand = Stand::new("bad");
    stand.release("0.3.2", "exit 3");
    assert!(stand.take().is_err(), "its health is bad");
    assert_eq!(stand.switch(), Switch::Nothing, "nothing waits");
    assert!(!stand.all().join("registr/0.3.2").exists(), "its files are gone");
    assert_eq!(stand.current(), None, "the old one works");
    assert_eq!(upgrade::fault(&stand.all()).map(|fault| fault.0).as_deref(), Some("0.3.2"), "the reason is kept");
    assert_eq!(upgrade::prepared(&stand.all(), "0.3.1"), None, "it does not wait again");
}

#[test]
fn a_version_that_falls_at_its_first_start_gives_its_place_back() {
    let stand = Stand::new("falls");
    // the check goes well, the real start does not
    stand.release("0.3.2", "[ \"$1\" = --health ]");
    stand.take().unwrap();
    assert_eq!(stand.switch(), Switch::Done, "the check is good");
    let own = upgrade::window_program(&stand.installed());
    assert_eq!(upgrade::choose(&stand.all(), &own, "0.3.1", &[]), Choice::Own, "the old one works on");
    assert_eq!(stand.current(), Some(stand.installed()), "the pointer is back");
    let (version, why) = upgrade::fault(&stand.all()).unwrap();
    assert_eq!(version, "0.3.2", "{why}");
    assert!(!stand.all().join("registr/0.3.2").exists(), "its files are gone");
}

#[test]
fn a_version_that_shows_its_window_stays() {
    let stand = Stand::new("stays");
    // a window is shown: the program says so and works on
    stand.release("0.3.2", &format!("rm -f '{}'", stand.all().join("registr/fresh").display()));
    stand.take().unwrap();
    assert_eq!(stand.switch(), Switch::Done, "the check is good");
    let own = upgrade::window_program(&stand.installed());
    assert_eq!(upgrade::choose(&stand.all(), &own, "0.3.1", &[]), Choice::Shown, "the first start is watched");
    let new = upgrade::window_program(&stand.all().join("registr/0.3.2"));
    assert_eq!(upgrade::choose(&stand.all(), &own, "0.3.1", &[]), Choice::Other(new.clone()), "later it is only started");
    assert_eq!(upgrade::choose(&stand.all(), &new, "0.3.2", &[]), Choice::Own, "the new one knows itself");
    assert_eq!(upgrade::choose(&stand.all(), &own, "0.4.0", &[]), Choice::Own, "a newer package was installed by hand");
    assert_eq!(stand.current(), Some(stand.installed()), "it is the one that works now");
}

#[test]
fn a_foreign_or_spoiled_package_is_refused() {
    let stand = Stand::new("foreign");
    stand.release("0.3.2", "exit 0");
    let mut settings = stand.settings();
    settings.key = release::new_key(&stand.root.join("other")).unwrap();
    assert!(upgrade::find(&settings, "0.3.1").is_err(), "signed by another");
    let package = stand.root.join(format!("site/registr-0.3.2-{}.zip", release::build()));
    let mut bytes = std::fs::read(&package).unwrap();
    bytes[40] ^= 1;
    std::fs::write(&package, bytes).unwrap();
    assert!(stand.take().unwrap_err().contains("SHA-256"), "one byte is changed");
    assert_eq!(upgrade::prepared(&stand.all(), "0.3.1"), None, "nothing waits");
    assert_eq!(upgrade::find(&stand.settings(), "0.3.2"), Ok(None), "the same version is not new");
}

#[test]
fn addresses_that_can_be_listened_to_are_refused() {
    let stand = Stand::new("address");
    let mut settings = stand.settings();
    for address in ["http://example.ru/registr", "http://localhost.example.ru", "ftp://example.ru"] {
        settings.address = address.into();
        assert!(upgrade::find(&settings, "0.3.1").unwrap_err().contains("https://"), "{address}");
    }
}

#[test]
fn what_a_person_has_chosen_is_kept() {
    let stand = Stand::new("settings");
    let mut settings = stand.settings();
    assert!(settings.is_automatic && settings.is_due(1_000_000), "it was never asked");
    (settings.is_automatic, settings.moment, settings.checked, settings.skipped) = (false, upgrade::Moment::Night, 1_000_000, "0.3.2".into());
    settings.save().unwrap();
    assert_eq!(Settings::read(&stand.root.join("update.txt")), settings, "read again");
    settings.is_automatic = true;
    assert!(!settings.is_due(1_000_100) && settings.is_due(1_000_000 + 21 * 3600), "once a day");
}
