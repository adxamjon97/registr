//! How a base is shown to others: through nginx, Apache, Caddy or IIS, by Registr itself, in a container. The texts are the files of `deploy/`, with the name and the port put in,
//! so that what the window «Публикация» gives is what stands in the documentation and was tried.
use crate::meta::Config;
use crate::openapi::{self, Asker, Brings};

const NGINX: &str = include_str!("../deploy/nginx/registr.conf");
const APACHE: &str = include_str!("../deploy/apache/registr.conf");
const CADDY: &str = include_str!("../deploy/Caddyfile");
const IIS: &str = include_str!("../deploy/iis/web.config");

/// Who stands before the base.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Through { #[default] Own, Caddy, Nginx, Apache, Iis, Container }
impl Through {
    pub const ALL: [Through; 6] = [Through::Own, Through::Caddy, Through::Nginx, Through::Apache, Through::Iis, Through::Container];

    /// The word for a command.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Through::Own => "own", Through::Caddy => "caddy", Through::Nginx => "nginx", Through::Apache => "apache", Through::Iis => "iis", Through::Container => "container",
        }
    }
    #[must_use]
    pub fn read(word: &str) -> Option<Through> { Self::ALL.into_iter().find(|through| through.word() == word) }

    /// Where the text belongs on a computer with this server; empty for a command.
    #[must_use]
    pub fn place(self) -> &'static str {
        match self {
            Through::Caddy => "/etc/caddy/Caddyfile", Through::Nginx => "/etc/nginx/conf.d/registr.conf", Through::Apache => "/etc/apache2/sites-available/registr.conf", Through::Iis => "web.config",
            Through::Own | Through::Container => "",
        }
    }
    /// Another web server stands on the same computer.
    #[must_use]
    pub fn is_proxy(self) -> bool { !self.place().is_empty() }
}

/// An HTTP service that may be opened to others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service { pub name: String, pub root: String, /** It answers calls of gRPC and Connect. */ pub has_calls: bool }
/// Services of a configuration in the order of their names.
pub fn services(cfg: &Config) -> Result<Vec<Service>, String> {
    let mut all: Vec<Service> = vec![];
    for row in openapi::rows(cfg)? {
        let root = row.path.strip_prefix("/hs/").and_then(|path| path.split('/').next()).unwrap_or_default().to_string();
        let has_calls = row.body == Some(Brings::Call);
        match all.iter_mut().find(|service| service.name == row.service) {
            Some(service) => service.has_calls |= has_calls,
            None => all.push(Service { name: row.service, root, has_calls }),
        }
    }
    Ok(all)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Publication {
    pub through: Through,
    /// The name by which people and programs come.
    pub address: String,
    pub port: u16,
    pub configuration: String,
    pub base: String,
    /// Root URLs of the services to open; empty: all.
    pub only: Vec<String>,
    /// Files in PEM for HTTPS of our own.
    pub certificate: String,
    pub key: String,
}

/// A word for a shell of Linux and of Windows: in quotes when it needs them.
fn quoted(word: &str) -> String { if word.chars().all(|sign| sign.is_alphanumeric() || "-_./:=,\\@".contains(sign)) && !word.is_empty() { word.into() } else { format!("\"{word}\"") } }

impl Publication {
    /// What is wrong with the name or the port. The name goes into files of other programs: nothing but a name may stand there.
    pub fn check(&self) -> Result<(), String> {
        let is_label = |label: &str| !label.is_empty() && label.len() <= 63 && !label.starts_with('-') && !label.ends_with('-') && label.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        if self.address.is_empty() || self.address.len() > 253 || !self.address.split('.').all(is_label) { return Err(t!("Адрес: только имя, латинскими буквами, например lavka.example.ru").into()) }
        if self.port == 0 { return Err(t!("Порт: число от 1 до 65535").into()) }
        Ok(())
    }

    /// Settings of `registr http` as names and values.
    #[must_use]
    pub fn settings(&self) -> Vec<(&'static str, String)> {
        let mut all = vec![];
        if !self.only.is_empty() { all.push(("REGISTR_HTTP_ONLY", self.only.join(","))) }
        match self.through {
            Through::Own if !self.certificate.is_empty() => {
                all.push(("REGISTR_HTTP_CERT", self.certificate.clone()));
                if !self.key.is_empty() { all.push(("REGISTR_HTTP_KEY", self.key.clone())) }
            }
            Through::Container => all.push(("REGISTR_HTTP_PROXY", "172.17.0.1".into())),
            through if through.is_proxy() => all.push(("REGISTR_HTTP_PROXY", "127.0.0.1,::1".into())),
            _ => {}
        }
        all
    }

    /// Where Registr listens. Behind another server, or under a name of this computer itself, nobody else needs to reach it.
    #[must_use]
    pub fn listens(&self) -> String {
        let is_near = self.through != Through::Own || matches!(&*self.address, "localhost" | "127.0.0.1");
        format!("{}:{}", if is_near { "127.0.0.1" } else { "0.0.0.0" }, self.port)
    }

    /// The command that starts Registr itself.
    #[must_use]
    pub fn command(&self) -> String {
        if self.through == Through::Container {
            let settings: String = self.settings().iter().map(|(name, value)| format!(" -e {name}={}", quoted(value))).collect();
            return format!("docker run -d --name registr --read-only --tmpfs /tmp --cap-drop ALL \\\n  -p 127.0.0.1:{}:8080{settings} \\\n  -v {}:/conf:ro -v registr:/data registr:small", self.port, quoted(&self.configuration))
        }
        let settings: String = self.settings().iter().map(|(name, value)| if cfg!(windows) { format!("set {name}={value}\n") } else { format!("{name}={} ", quoted(value)) }).collect();
        format!("{settings}registr http {} {} {}", quoted(&self.configuration), quoted(&self.base), self.listens())
    }

    /// The file for the web server; for those without one, the command.
    #[must_use]
    pub fn text(&self) -> String {
        let file = match self.through {
            Through::Nginx => NGINX, Through::Apache => APACHE, Through::Caddy => CADDY, Through::Iis => IIS,
            Through::Own | Through::Container => return self.command(),
        };
        // the file has the name already: it is only put into its place
        file.replace("sed 's/example\\.ru/<your name>/g' registr.conf >", "cp registr.conf").replace("example.ru", &self.address).replace("example\\.ru", &self.address.replace('.', "\\.")).replace("<your name>", &self.address).replace("127.0.0.1:8080", &format!("127.0.0.1:{}", self.port))
    }

    /// The address to ask whether all of it works.
    #[must_use]
    pub fn outside(&self) -> String {
        match self.through {
            Through::Own if self.certificate.is_empty() => format!("http://{}:{}", self.address, self.port),
            Through::Own => format!("https://{}:{}", self.address, self.port),
            _ => format!("https://{}", self.address),
        }
    }
}

/// Asks from outside whether Registr answers there. It asks without a password, so no module starts.
pub fn probe(at: &str, root: &str) -> Result<(), String> {
    let (head, code, body) = Asker::new(at, "", "", vec![])?.ask("GET", &format!("/hs/{}/", crate::http::percent(root, "-_.~")))?;
    let is_ours = head.get("WWW-Authenticate").is_some_and(|value| value.contains("Registr"));
    match code {
        401 if is_ours => Ok(()),
        // a base without users lets programs of this computer in, and the service has nothing at its root
        404 if body == b"Not found" => Ok(()),
        403 if body.starts_with(b"This base has no users") => Err(format!("{at}: Registr отвечает, но в базе нет пользователей, поэтому другим компьютерам она закрыта")),
        502..=504 => Err(format!("{at}: веб-сервер работает, а Registr за ним не отвечает (код {code})")),
        _ => Err(format!("{at}: отвечает не Registr, код {code}. Веб-сервер не передаёт ему адреса /hs/")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn publication(through: Through) -> Publication {
        Publication { through, address: "shop.example.com".into(), port: 9090, configuration: "/srv/Моя лавка".into(), base: "registr.db".into(), only: vec!["stock".into()], ..Publication::default() }
    }

    #[test]
    fn files_take_the_name_and_the_port() {
        for through in Through::ALL.into_iter().filter(|through| through.is_proxy()) {
            let text = publication(through).text();
            assert!(text.contains("127.0.0.1:9090"), "{through:?}: the port");
            assert!(!text.contains("8080") && !text.contains("example.ru") && !text.contains("example\\.ru"), "{through:?}: nothing of the sample is left");
            assert!(!text.contains("<your name>") && !text.contains(" sed "), "{through:?}: nothing is left to be replaced");
            // the site of IIS has its name in the console
            assert!(through == Through::Iis || text.contains("shop.example.com"), "{through:?}: the name");
        }
    }

    #[test]
    fn command_opens_only_what_was_chosen() {
        let own = Publication { certificate: "/etc/my cert.pem".into(), ..publication(Through::Own) };
        assert_eq!(own.listens(), "0.0.0.0:9090", "without another server everybody comes here");
        assert_eq!(Publication { address: "localhost".into(), ..own.clone() }.listens(), "127.0.0.1:9090", "a trial stays on this computer");
        assert_eq!(own.outside(), "https://shop.example.com:9090", "with a certificate it is HTTPS");
        assert_eq!(own.settings(), [("REGISTR_HTTP_ONLY", "stock".to_string()), ("REGISTR_HTTP_CERT", "/etc/my cert.pem".into())], "the settings of the command");
        #[cfg(not(windows))]
        assert_eq!(own.command(), "REGISTR_HTTP_ONLY=stock REGISTR_HTTP_CERT=\"/etc/my cert.pem\" registr http \"/srv/Моя лавка\" registr.db 0.0.0.0:9090", "the command itself");
        assert_eq!(publication(Through::Nginx).listens(), "127.0.0.1:9090", "behind nginx only this computer reaches it");
        assert!(publication(Through::Container).command().contains("-p 127.0.0.1:9090:8080"), "the port of the container");
    }

    #[test]
    fn only_a_name_goes_into_files() {
        for bad in ["", "a b", "x;}", "example.ru/x", "-a.ru", "лавка.uz", "a..b"] { assert!(Publication { address: bad.into(), ..publication(Through::Nginx) }.check().is_err(), "{bad}") }
        for good in ["example.ru", "localhost", "10.0.0.5", "xn--80a.uz"] { assert_eq!(Publication { address: good.into(), ..publication(Through::Nginx) }.check(), Ok(()), "{good}") }
        assert!(Publication { port: 0, ..publication(Through::Own) }.check().is_err(), "a port must be there");
    }

    #[test]
    fn services_of_the_sample() {
        let cfg = crate::meta::load(std::path::Path::new("examples/savdo")).unwrap();
        assert_eq!(services(&cfg).unwrap(), [Service { name: "Остатки".into(), root: "stock".into(), has_calls: false }], "one service");
    }
}
