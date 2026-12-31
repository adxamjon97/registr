//! The screen that asks who works: a name and a password. Nothing here draws; every window shows it the way it can
//! and keeps only this. A password lives in `password` until the first try, then it is gone, right or wrong.
use crate::interp::Interp;
use crate::users::{Login, Refusal};
use std::path::Path;

/// The first look at a base.
pub enum Start {
    /// A base without users, or the one that `REGISTR_USER` and `REGISTR_PASSWORD` name: nothing to ask.
    Open(Interp),
    /// A base with users: the window shows the screen and calls `enter` when the person is ready.
    Ask(Box<SignIn>),
}

/// The state of the screen. The fields are the fields of the screen; `base` is the open base, waiting for a name.
pub struct SignIn {
    base: Option<Interp>,
    /// Names to choose from: the users who may enter and are not hidden from the list. Any other name may be typed.
    pub names: Vec<String>,
    pub name: String,
    pub password: String,
    /// What was wrong with the last try, for the person; empty before the first one and after a good one.
    pub error: String,
    /// Tries that failed, one after another.
    pub failed: u32,
}
// the password is never written out, not even by accident in a log
impl std::fmt::Debug for SignIn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "SignIn({:?}, names: {}, failed: {}, error: {:?})", self.name, self.names.len(), self.failed, self.error) }
}

impl SignIn {
    /// Opens the base. With users, the environment is tried first, so that programs started by others still work.
    pub fn start(root: &Path, base: &str) -> Result<Start, String> {
        let i = Interp::prepare(root, base)?;
        match i.sign_in(Login::Env) {
            Ok(()) => Ok(Start::Open(i.speak()?)),
            Err(Refusal::Other(x)) => Err(x),
            Err(refused) => {
                let named = std::env::var("REGISTR_USER").unwrap_or_default();
                // the environment named somebody who could not enter: the person is told, and the name stays to be corrected
                let error = if named.trim().is_empty() { String::new() } else { refused.to_string() };
                let names = i.users_shown()?;
                Ok(Start::Ask(Box::new(SignIn { base: Some(i), names, name: named, password: String::new(), error, failed: 0 })))
            }
        }
    }
    /// Whether the screen has what a try needs.
    pub fn ready(&self) -> bool { !self.name.trim().is_empty() && self.base.is_some() }
    /// The names worth showing under the field: those that contain what is typed, in any case of letters; none once the
    /// typed name is one of them.
    pub fn offered(&self) -> Vec<&str> {
        let typed = self.name.trim().to_lowercase();
        if self.names.iter().any(|n| n.to_lowercase() == typed) { return vec![] }
        self.names.iter().filter(|n| n.to_lowercase().contains(&typed)).map(String::as_str).collect()
    }
    /// Tries the name and the password. The password is forgotten either way; what went wrong is in `error`.
    pub fn enter(&mut self) -> Option<Interp> {
        let password = std::mem::take(&mut self.password);
        self.by(if self.name.trim().is_empty() { None } else { Some(Login::Name { name: self.name.clone(), password }) })
    }
    /// Enters with what the provider of an organisation has proved, see `provider::Signing`.
    pub fn enter_proved(&mut self, p: crate::provider::Proof) -> Option<Interp> { self.password.clear(); self.by(Some(Login::Provider(p))) }
    fn by(&mut self, who: Option<Login>) -> Option<Interp> {
        let i = self.base.take()?;
        match who.map_or(Err(Refusal::Nameless), |w| i.sign_in(w)) {
            Ok(()) => match i.speak() { Ok(i) => { self.error.clear(); Some(i) } Err(x) => { self.error = x; None } },
            Err(x) => { self.error = x.to_string(); self.failed += 1; self.base = Some(i); None }
        }
    }
}
