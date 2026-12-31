//! Where a method works: at the client or at the server. The program is one here, but a client of 1С has no objects of its own: what a form holds is `ДанныеФормыСтруктура` there.
use crate::interp::Interp;
use crate::meta::Kind;
use crate::objects::Obj;
use crate::parser::{Method, Module};

/// What the words before a method say.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Side {
    /// Nothing: as its module.
    #[default]
    Module,
    Client,
    Server,
    /// `&НаКлиентеНаСервере`, a common module of both: where the one that calls it works.
    Caller,
}
impl Side {
    /// `&НаКлиенте`, a word in lower case without the sign.
    pub fn of_word(low: &str) -> Option<Self> {
        Some(match low {
            "наклиенте" | "atclient" => Self::Client,
            "насервере" | "насерверебезконтекста" | "atserver" | "atservernocontext" => Self::Server,
            "наклиентенасервере" | "наклиентенасерверебезконтекста" | "atclientatserver" | "atclientatservernocontext" => Self::Caller,
            _ => return None,
        })
    }
}
impl Interp {
    /// Where a method works that the one that works now calls: `true` is the client.
    pub(crate) fn side_of(&self, m: &Module, f: &Method) -> bool {
        let side = if f.side != Side::Module { f.side } else { *m.side.get_or_init(|| self.module_side(m)) };
        match side {
            Side::Client => true,
            Side::Caller => self.modes.client.get(),
            _ => false,
        }
    }
    fn module_side(&self, m: &Module) -> Side {
        let Some(name) = m.name.strip_prefix("ОбщийМодуль.") else {
            let file = m.file.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
            return if matches!(&*file, "ManagedApplicationModule.bsl" | "CommandModule.bsl") { Side::Client } else { Side::Server };
        };
        let is = |flag: &str| self.flag("CommonModules", name, flag);
        match (is("ClientManagedApplication"), is("Server")) {
            (true, false) => Side::Client,
            (true, true) => Side::Caller,
            _ => Side::Server,
        }
    }
    /// What `ТипЗнч` calls an object of a form at the client; `None`: the same as at the server.
    pub(crate) fn type_at_client(&self, o: &Obj) -> Option<&'static str> {
        if !self.modes.client.get() { return None }
        match o {
            Obj::Data(d) if self.meta(d.meta).kind != Kind::Constant => Some("данныеформыструктура"),
            Obj::RecordManager(_) => Some("данныеформыструктура"),
            Obj::RecordSet(s) if s.tab.is_none() => Some("данныеформыструктурасколлекцией"),
            _ => None,
        }
    }
}
