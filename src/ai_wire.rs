//! Servers of language models as the helper speaks to them: the Messages API of Anthropic and `/v1/chat/completions`. One question, one whole answer, no streaming.
//! Ollama is spoken to in its own words: only so does it take the size of the context and leave out thinking aloud.
//! `http` goes only to this computer. A key goes only to the server it was given for, and is in no error.
use crate::ai::{cut, Place, Setup, Shared};
use crate::http_client::{address, fetch_within};
use crate::mcp::{obj, J};
use std::cell::Cell;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::Ordering::SeqCst;
use std::sync::mpsc::{sync_channel, RecvTimeoutError};
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;
const CLAUDE: &str = "https://api.anthropic.com";
const HERE: &str = "http://localhost:11434/v1";
const MODEL: &str = "claude-opus-5-6";
const VERSION: &str = "2026-10-21";
/// A request that safety rules decline is given to another model by the server itself.
const FALLBACK: &str = "server-side-fallback-2026-07-01";
/// Tokens of an answer, and bytes of it.
const LONG: usize = 16_000;
const BYTES: u64 = 4 << 20;
/// Tokens of an answer of a model on this computer, and the least context: what Ollama takes by itself is short and cuts questions without a word.
const SHORT: usize = 4_000;
const ROOM: usize = 8_192;
/// A model on this computer answers at once, unless `REGISTR_AI_THINK=1`: without a video card thinking aloud lasts for minutes.
fn thinks() -> bool { std::env::var("REGISTR_AI_THINK").is_ok_and(|v| v.trim() == "1") }
/// The context for so many characters: two of them for a token is more than enough for every language here. In steps, as another size loads the model anew.
fn room(chars: usize) -> usize { (chars / 2 + SHORT).next_power_of_two().clamp(ROOM, ROOM << 4) }
/// How long an answer is waited for, `REGISTR_AI_TIME` in seconds: a model on this computer may think for minutes.
fn time() -> Duration { Duration::from_secs(std::env::var("REGISTR_AI_TIME").ok().and_then(|v| v.trim().parse().ok()).filter(|n| (1..=3600).contains(n)).unwrap_or(300)) }

/// The address without its last part, as people write it in several ways.
fn base(s: &Setup) -> R<String> {
    let u = s.url.trim().trim_end_matches('/');
    if u.contains(['?', '#']) { return Err(t!("Адрес сервера модели: без «?» и «#»").into()) }
    Ok(match s.place {
        Place::Claude => { let u = if u.is_empty() { CLAUDE } else { u }; let u = u.strip_suffix("/messages").unwrap_or(u); u.strip_suffix("/v1").unwrap_or(u).to_string() }
        p => {
            if u.is_empty() && p == Place::Other { return Err(t!("Укажите адрес сервера модели").into()) }
            let u = if u.is_empty() { HERE } else { u };
            let u = u.strip_suffix("/chat/completions").unwrap_or(u);
            if address(u)?.3 == "/" { format!("{u}/v1") } else { u.to_string() }
        }
    })
}
/// Where a key may go: the place, the protocol, the server.
type At = (Place, bool, String, u16);
fn at(s: &Setup) -> R<At> {
    let (secure, host, port, _) = address(&base(s)?)?;
    if s.place == Place::Here && !local(&host) { return Err(t!("Модель на этом компьютере: адрес должен быть localhost").into()) }
    Ok((s.place, secure, host, port))
}
fn local(host: &str) -> bool { let h = host.trim_matches(['[', ']']); h == "localhost" || h.parse::<std::net::IpAddr>().is_ok_and(|a| a.is_loopback()) }
/// `REGISTR_AI_KEY` wins over the key of the settings. One who may change the settings of a base must not lead it to a server of his own:
/// it is for Anthropic, for this computer, or for the server named by `REGISTR_AI_URL`.
pub(crate) fn outer_key(s: &Setup) -> Option<String> {
    let k = std::env::var("REGISTR_AI_KEY").ok().map(|k| k.trim().to_string()).filter(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_graphic()))?;
    let to = at(s).ok()?;
    let named = std::env::var("REGISTR_AI_URL").ok().and_then(|u| address(u.trim()).ok()).is_some_and(|u| (u.0, &u.1, u.2) == (to.1, &to.2, to.3));
    (named || local(&to.2) || s.place == Place::Claude && base(s).is_ok_and(|b| b == CLAUDE)).then_some(k)
}

/// A server ready to be asked. `plain`: it did not understand the shape of an answer, so it is not sent again.
pub(crate) struct Server { pub here: bool, claude: bool, url: String, host: String, port: u16, model: String, key: String, plain: Cell<bool>, /** It could not make an answer of our shape: the shape is not asked for any more, what comes is checked here all the same. */ loose: Cell<bool>, /** It is Ollama; not known until it is asked. */ ollama: Cell<Option<bool>> }
impl Server {
    pub fn at(s: &Setup) -> R<At> { at(s) }
    pub fn of(s: &Setup) -> R<Server> {
        let to = at(s)?;
        let claude = s.place == Place::Claude;
        let key = outer_key(s).unwrap_or_else(|| s.key.trim().into());
        if !key.bytes().all(|b| b.is_ascii_graphic()) { return Err(t!("В ключе есть недопустимые знаки").into()) }
        // a window sees whether there is a key; it is asked for where it is needed
        let model = if s.model.trim().is_empty() { if claude { MODEL.to_string() } else { return Err(t!("Укажите имя модели").into()) } } else { s.model.trim().to_string() };
        // such models of Ollama work at its makers, not here
        if s.place == Place::Here && (model.ends_with("-cloud") || model.ends_with(":cloud")) { return Err(t!("Модель «{model}» работает не на этом компьютере, а в облаке", model).into()) }
        Ok(Server { here: s.place == Place::Here, claude, url: format!("{}{}", base(s)?, if claude { "/v1/messages" } else { "/chat/completions" }), host: to.2, port: to.3, model, key, plain: Cell::new(false), loose: Cell::new(false), ollama: Cell::new(None) })
    }
    /// Where Ollama takes questions in its own words, when it is Ollama.
    fn own(&self) -> Option<String> {
        let root = self.url.strip_suffix("/v1/chat/completions").filter(|_| self.here)?;
        let is = self.ollama.get().unwrap_or_else(|| {
            let r = fetch_within("GET", &format!("{root}/api/version"), vec![], vec![], Duration::from_secs(3), 4 << 10);
            let is = r.is_ok_and(|(code, b)| code == 200 && J::read(&String::from_utf8_lossy(&b)).is_ok_and(|j| j.text_of("version").is_some()));
            self.ollama.set(Some(is));
            is
        });
        is.then(|| format!("{root}/api/chat"))
    }
    fn body(&self, system: &str, said: &[(bool, String)], shape: Option<&str>) -> String {
        let one = |who: &str, t: &str| obj([("role", who.into()), ("content", t.into())]);
        let talk = said.iter().map(|(mine, t)| one(if *mine { "user" } else { "assistant" }, t));
        let shape = shape.filter(|_| !self.plain.get() && !self.loose.get()).and_then(|s| J::read(s).ok());
        let J::Obj(mut b) = obj([("model", self.model.as_str().into())]) else { return String::new() };
        let mut put = |k: &str, v: J| b.push((k.into(), v));
        if self.claude {
            put("max_tokens", LONG.into());
            put("system", system.into());
            put("messages", J::Arr(talk.collect()));
            if !self.plain.get() {
                let mut c = vec![("effort".to_string(), J::from("medium"))];
                if let Some(s) = shape { c.push(("format".into(), obj([("type", "json_schema".into()), ("schema", s)]))) }
                put("output_config", J::Obj(c));
                put("fallbacks", "default".into());
            }
        } else {
            let chars = system.chars().count() + said.iter().map(|t| t.1.chars().count()).sum::<usize>();
            put("messages", J::Arr(std::iter::once(one("system", system)).chain(talk).collect()));
            put("stream", false.into());
            if self.ollama.get() == Some(true) {
                if !thinks() { put("think", false.into()) }
                put("truncate", false.into());
                put("options", obj([("num_ctx", room(chars).into()), ("num_predict", if thinks() { -1i64 } else { SHORT as i64 }.into())]));
                if let Some(s) = shape { put("format", s) }
                return J::Obj(b).write();
            }
            // servers of llama.cpp and vLLM
            if self.here && !thinks() && !self.plain.get() { put("chat_template_kwargs", obj([("enable_thinking", false.into())])) }
            if let Some(s) = shape { put("response_format", obj([("type", "json_schema".into()), ("json_schema", obj([("name", "answer".into()), ("strict", true.into()), ("schema", s)]))])) }
        }
        J::Obj(b).write()
    }
    fn fields(&self) -> Vec<(String, String)> {
        let mut f = vec![("Content-Type".to_string(), "application/json".to_string())];
        if self.claude {
            f.push(("anthropic-version".into(), VERSION.into()));
            if !self.plain.get() { f.push(("anthropic-beta".into(), FALLBACK.into())) }
            if !self.key.is_empty() { f.push(("x-api-key".into(), self.key.clone())) }
        } else if !self.key.is_empty() { f.push(("Authorization".into(), format!("Bearer {}", self.key))) }
        f
    }
    /// One request. It has a thread of its own: who stops does not wait for the server.
    fn send(&self, body: String, own: &Shared) -> R<(u16, Vec<u8>)> {
        let (most, begun, (tell, hear)) = (time(), Instant::now(), sync_channel(1));
        let mut slow = false;
        let (url, fields) = (self.own().unwrap_or_else(|| self.url.clone()), self.fields());
        std::thread::Builder::new().name("helper-net".into()).stack_size(8 << 20).spawn(move || { let _ = tell.send(fetch_within("POST", &url, fields, body.into_bytes(), most, BYTES)); }).map_err(|x| x.to_string())?;
        loop {
            if own.stop.load(SeqCst) { return Err(t!("Остановлено").into()) }
            // the first question makes a server on this computer load its model, a minute or more
            if self.here && !slow && begun.elapsed() >= most / 15 { slow = true; own.busy(t!("Модель загружается или долго думает"))? }
            match hear.recv_timeout(Duration::from_millis(50)) {
                Ok(r) if r.is_err() && begun.elapsed() >= most => break,
                Ok(r) => return r.map_err(|x| if self.here && !self.runs() { t!("Модель на этом компьютере не запущена: по адресу {host}:{port} никто не отвечает. Запустите её сервер и спросите ещё раз", host = self.host, port = self.port) } else { self.clean(&x) }),
                Err(RecvTimeoutError::Timeout) => if begun.elapsed() >= most { break },
                Err(_) => return Err(t!("Сервер модели не ответил").into()),
            }
        }
        Err(t!("Модель не ответила за {n} с", n = most.as_secs()))
    }
    /// Somebody listens at the address.
    fn runs(&self) -> bool { (self.host.trim_matches(['[', ']']), self.port).to_socket_addrs().is_ok_and(|mut a| a.any(|a| TcpStream::connect_timeout(&a, Duration::from_secs(1)).is_ok())) }
    /// A moment before the next try.
    fn rest(own: &Shared) -> R<()> { let t = Instant::now(); while t.elapsed() < Duration::from_secs(2) { if own.stop.load(SeqCst) { return Err(t!("Остановлено").into()) } std::thread::sleep(Duration::from_millis(50)) } Ok(()) }
    /// What a server says may repeat the key.
    fn clean(&self, t: &str) -> String { let t = if self.key.is_empty() { t.to_string() } else { t.replace(&self.key, "***") }; cut(&t.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>(), 300) }
    /// The answer of the model. `said`: messages by turns, `true` for those of the person; `shape`: a schema of JSON.
    pub fn ask(&self, system: &str, said: &[(bool, String)], shape: Option<&str>, own: &Shared) -> R<String> {
        if self.claude && self.key.is_empty() { return Err(t!("Нужен ключ: его задают в настройках помощника").into()) }
        let (mut again, mut bent, begun) = (true, false, Instant::now());
        self.own();
        loop {
            let (code, b) = self.send(self.body(system, said, shape), own)?;
            let j = J::read(&String::from_utf8_lossy(&b));
            if code == 200 { return self.heard(&j.map_err(|_| t!("Ответ сервера модели не понят"))?) }
            let why = j.ok().and_then(|j| match j.get("error") { Some(J::Str(t)) => Some(t.clone()), Some(e) => e.text_of("message").map(Into::into), None => None }).unwrap_or_default();
            match code {
                401 | 403 => return Err(t!("Сервер модели {host} не принял ключ", host = self.host)),
                // older models and servers do not know the schema
                400 | 422 if !self.plain.get() => { self.plain.set(true); continue }
                // a server that looks at the shape only when the answer is ready (PolyStrata): once more, then without the shape
                500..=599 if shape.is_some() && !self.loose.get() && String::from_utf8_lossy(&b).contains("structured_output_failed") => { if bent { self.loose.set(true) } bent = true }
                // the server is there already, its model is not yet
                503 if self.here && begun.elapsed() < time() => { own.busy(t!("Модель загружается или долго думает"))?; Self::rest(own)? }
                429 | 500..=599 if again => { again = false; Self::rest(own)? }
                404 => return Err(t!("Сервер {host} не знает адреса или модели «{model}»", host = self.host, model = self.model)),
                _ => return Err(t!("Сервер модели {host} ответил ошибкой {code}. {why}", host = self.host, code, why = self.clean(&why)).trim_end().into()),
            }
        }
    }
    fn heard(&self, j: &J) -> R<String> {
        let refused = || Err(t!("Модель отказалась отвечать на этот вопрос").to_string());
        let (text, end) = if self.claude {
            let Some(J::Arr(c)) = j.get("content") else { return Err(t!("Ответ сервера модели не понят").into()) };
            // what stands before a fallback was said by the model that has refused
            let from = c.iter().rposition(|x| x.text_of("type") == Some("fallback")).map_or(0, |k| k + 1);
            (c[from..].iter().filter(|x| x.text_of("type") == Some("text")).filter_map(|x| x.text_of("text")).collect::<String>(), j.text_of("stop_reason").unwrap_or(""))
        } else if let (Some(true), Some(m)) = (self.ollama.get(), j.get("message")) {
            let (t, end) = (m.text_of("content").unwrap_or(""), j.text_of("done_reason").unwrap_or(""));
            // some models think whatever they are told
            if t.trim().is_empty() && m.text_of("thinking").is_some_and(|t| !t.is_empty()) { return Err(t!("Модель «{model}» долго рассуждает и не доходит до ответа. Выберите модель без рассуждений (instruct)", model = self.model).into()) }
            (t.to_string(), end)
        } else {
            let Some(J::Arr(c)) = j.get("choices") else { return Err(t!("Ответ сервера модели не понят").into()) };
            let m = c.first().and_then(|c| c.get("message")).ok_or(t!("Ответ сервера модели не понят"))?;
            if m.text_of("refusal").is_some_and(|t| !t.is_empty()) { return refused() }
            (m.text_of("content").unwrap_or("").to_string(), c[0].text_of("finish_reason").unwrap_or(""))
        };
        match end {
            "refusal" | "content_filter" => refused(),
            "max_tokens" | "length" => Err(t!("Ответ модели слишком длинный и оборван").into()),
            // it is not of the shape: the caller tells the model so
            "schema_enforcement_failed" => Ok("{}".into()),
            // models that think aloud
            _ => { let t = text.trim(); Ok(t.rsplit_once("</think>").map_or(t, |x| x.1).trim().to_string()) }
        }
    }
}

/// What the model has answered in our shape.
#[derive(Default, Debug)]
pub(crate) struct Reply { pub act: String, pub text: String, pub query: String, pub from: String, pub to: String, pub objects: Vec<String>, pub code: String, pub first: usize, pub last: usize }
impl Reply {
    /// `None`: there is no JSON in it. Small models put it among words.
    pub fn json(t: &str) -> Option<J> { J::read(t).ok().or_else(|| J::read(t.get(t.find('{')?..=t.rfind('}')?)?).ok()) }
    pub fn read(t: &str) -> Option<Reply> {
        let j = Self::json(t)?;
        // a change without its text would take lines away
        if j.text_of("do") == Some("change") && j.text_of("code").is_none() { return None }
        let s = |k: &str| j.text_of(k).unwrap_or("").trim().to_string();
        let n = |k: &str| match j.get(k) { Some(J::Num(n)) => usize::try_from(*n).unwrap_or(0), _ => 0 };
        let objects = if let Some(J::Arr(v)) = j.get("objects") { v.iter().filter_map(J::str).map(Into::into).collect() } else { vec![] };
        Some(Reply { act: s("do"), text: s("text"), query: s("query"), from: s("from"), to: s("to"), objects, code: j.text_of("code").unwrap_or("").to_string(), first: n("first"), last: n("last") })
    }
}
