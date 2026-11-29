//! M9 stage 2: the sync protocol over the office network (ADR-0008).
//!
//! Plain HTTP carries sealed messages: every request and answer is encrypted and
//! authenticated with AES-256-GCM under the computer's own key, which it received
//! once, inside the pairing code. The additional data binds each message to its
//! purpose, computer and request, so a message cannot be replayed, redirected or
//! answered with another answer; requests older than five minutes, or seen before,
//! are refused.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use data_encoding::{BASE64URL_NOPAD, BASE64};
use rand::RngCore;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::{Error, Result};
use crate::server::Server;
use crate::sync::{PullRequest, PullResponse, PushRequest, PushResponse, Transport};
use crate::{now_ms, Session};

pub const DEFAULT_PORT: u16 = 47820;
const VERSION: &str = "mizan-sync-v1";
const MAX_SKEW_MS: i64 = 5 * 60_000;
const PAIRING_VALID_MS: i64 = 24 * 3_600_000;
const MAX_BODY: usize = 90 * 1024 * 1024;
const CODE_PREFIX: &str = "MZP1.";

fn refused(code: &'static str) -> Error {
    Error::Validation { field: "sync".into(), code }
}

// ---------------------------------------------------------------- sealing

#[derive(Serialize, Deserialize)]
struct Sealed {
    /// Device id (push, pull) or pairing token (pair).
    id: String,
    n: String,
    c: String,
}

#[derive(Serialize, Deserialize)]
struct Envelope {
    ts: i64,
    rid: String,
    body: Value,
}

fn cipher(key: &[u8; 32]) -> Aes256Gcm {
    Aes256Gcm::new_from_slice(key).expect("32-byte key")
}

fn seal(key: &[u8; 32], aad: &str, plain: &[u8]) -> (String, String) {
    let mut nonce = [0u8; 12];
    rand::rngs::OsRng.fill_bytes(&mut nonce);
    let ct = cipher(key).encrypt(Nonce::from_slice(&nonce), Payload { msg: plain, aad: aad.as_bytes() }).expect("encryption");
    (BASE64.encode(&nonce), BASE64.encode(&ct))
}

fn open_sealed(key: &[u8; 32], aad: &str, n: &str, c: &str) -> Result<Vec<u8>> {
    let nonce = BASE64.decode(n.as_bytes()).map_err(|_| refused("bad_message"))?;
    let ct = BASE64.decode(c.as_bytes()).map_err(|_| refused("bad_message"))?;
    if nonce.len() != 12 {
        return Err(refused("bad_message"));
    }
    cipher(key).decrypt(Nonce::from_slice(&nonce), Payload { msg: &ct, aad: aad.as_bytes() }).map_err(|_| refused("bad_key"))
}

fn key_from_hex(h: &str) -> Result<[u8; 32]> {
    hex::decode(h).ok().and_then(|b| b.try_into().ok()).ok_or(refused("bad_key"))
}

fn new_key() -> [u8; 32] {
    let mut k = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut k);
    k
}

fn request_aad(kind: &str, id: &str) -> String {
    format!("{VERSION}|{kind}|{id}")
}

fn answer_aad(kind: &str, rid: &str) -> String {
    format!("{VERSION}|answer|{kind}|{rid}")
}

// ---------------------------------------------------------------- pairing codes

/// What a computer needs to join the office: where the server is and its key.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PairingCode {
    /// Server id, so a computer is never moved to another firm's server by mistake.
    pub s: String,
    /// Addresses to try (IP addresses, computer name).
    pub h: Vec<String>,
    pub p: u16,
    pub t: String,
    pub k: String,
}

impl PairingCode {
    pub fn encode(&self) -> String {
        format!("{CODE_PREFIX}{}", BASE64URL_NOPAD.encode(&serde_json::to_vec(self).expect("serialises")))
    }

    pub fn parse(text: &str) -> Result<PairingCode> {
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let body = compact.strip_prefix(CODE_PREFIX).ok_or(refused("bad_pairing_code"))?;
        let bytes = BASE64URL_NOPAD.decode(body.as_bytes()).map_err(|_| refused("bad_pairing_code"))?;
        let code: PairingCode = serde_json::from_slice(&bytes).map_err(|_| refused("bad_pairing_code"))?;
        key_from_hex(&code.k).map_err(|_| refused("bad_pairing_code"))?;
        if code.h.is_empty() || code.t.is_empty() {
            return Err(refused("bad_pairing_code"));
        }
        Ok(code)
    }
}

impl Server {
    pub fn server_id(&self) -> Result<String> {
        if let Some(id) = self.conn.query_row("SELECT value FROM srv_meta WHERE key = 'server_id'", [], |r| r.get(0)).optional()? {
            return Ok(id);
        }
        let id = uuid::Uuid::now_v7().to_string();
        self.conn.execute("INSERT INTO srv_meta (key, value) VALUES ('server_id', ?1)", [&id])?;
        Ok(id)
    }

    /// Most computers allowed at once (the licence's seats); None for no limit.
    pub fn set_seat_limit(&self, seats: Option<u32>) -> Result<()> {
        match seats {
            Some(n) => self.conn.execute(
                "INSERT INTO srv_meta (key, value) VALUES ('seats', ?1) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                [n.to_string()],
            )?,
            None => self.conn.execute("DELETE FROM srv_meta WHERE key = 'seats'", [])?,
        };
        Ok(())
    }

    fn seats_left(&self) -> Result<Option<i64>> {
        let seats: Option<String> = self.conn.query_row("SELECT value FROM srv_meta WHERE key = 'seats'", [], |r| r.get(0)).optional()?;
        let Some(seats) = seats.and_then(|s| s.parse::<i64>().ok()) else { return Ok(None) };
        let used: i64 = self.conn.query_row("SELECT count(*) FROM srv_device WHERE status = 'active'", [], |r| r.get(0))?;
        Ok(Some(seats - used))
    }

    /// Issues a one-time pairing code, valid for a day.
    pub fn create_pairing(&self, hosts: &[String], port: u16) -> Result<PairingCode> {
        if self.seats_left()?.is_some_and(|n| n <= 0) {
            return Err(refused("seats_full"));
        }
        let token = BASE64URL_NOPAD.encode(&new_key()[..12]);
        let key = hex::encode(new_key());
        let now = now_ms();
        self.conn.execute(
            "INSERT INTO srv_pairing (token, key, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
            params![token, key, now, now + PAIRING_VALID_MS],
        )?;
        Ok(PairingCode { s: self.server_id()?, h: hosts.to_vec(), p: port, t: token, k: key })
    }

    /// Registers the office computer itself, which syncs with its own server.
    pub fn add_local_device(&self, id: &str, name: &str) -> Result<String> {
        if let Some(k) = self.device_key(id)? {
            return Ok(k);
        }
        let key = hex::encode(new_key());
        self.conn.execute(
            "INSERT INTO srv_device (id, name, created_at, key) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (id) DO UPDATE SET key = excluded.key, status = 'active'",
            params![id, name, now_ms(), key],
        )?;
        Ok(key)
    }

    fn device_key(&self, id: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT key FROM srv_device WHERE id = ?1 AND key IS NOT NULL", [id], |r| r.get(0)).optional()?)
    }

    fn redeem(&self, token: &str, device_id: &str, device_name: &str) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        let row: Option<(String, i64, Option<String>)> = tx
            .query_row("SELECT key, expires_at, used_by FROM srv_pairing WHERE token = ?1", [token], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()?;
        let Some((key, expires, used_by)) = row else { return Err(refused("bad_pairing_code")) };
        match used_by {
            Some(d) if d == device_id => return Ok(()), // the same computer retrying
            Some(_) => return Err(refused("pairing_used")),
            None if expires < now_ms() => return Err(refused("pairing_expired")),
            None => {}
        }
        if self.seats_left()?.is_some_and(|n| n <= 0) {
            return Err(refused("seats_full"));
        }
        tx.execute(
            "INSERT INTO srv_device (id, name, created_at, key) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (id) DO UPDATE SET key = excluded.key, name = excluded.name, status = 'active'",
            params![device_id, device_name, now_ms(), key],
        )?;
        tx.execute("UPDATE srv_pairing SET used_by = ?1 WHERE token = ?2", params![device_id, token])?;
        tx.commit()?;
        Ok(())
    }
}

// ---------------------------------------------------------------- server

/// Recently seen request ids, so a captured request cannot be played again.
#[derive(Default)]
struct Replay(HashMap<String, i64>);

impl Replay {
    fn check(&mut self, rid: &str, ts: i64) -> Result<()> {
        let now = now_ms();
        if (now - ts).abs() > MAX_SKEW_MS {
            return Err(refused("clock_skew"));
        }
        self.0.retain(|_, t| now - *t <= 2 * MAX_SKEW_MS);
        if self.0.insert(rid.to_string(), ts).is_some() {
            return Err(refused("replayed"));
        }
        Ok(())
    }
}

/// The office server listening on the network. Dropping it stops the server.
pub struct NetServer {
    http: Arc<tiny_http::Server>,
    thread: Option<std::thread::JoinHandle<()>>,
    pub port: u16,
}

impl Drop for NetServer {
    fn drop(&mut self) {
        self.http.unblock();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Starts listening on `addr` (e.g. "0.0.0.0:47820"; port 0 picks a free one).
pub fn serve(addr: &str, server: Arc<Mutex<Server>>) -> Result<NetServer> {
    let http = Arc::new(tiny_http::Server::http(addr).map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?);
    let port = http.server_addr().to_ip().map(|a| a.port()).unwrap_or(0);
    let h = http.clone();
    let thread = std::thread::spawn(move || {
        let mut replay = Replay::default();
        for mut req in h.incoming_requests() {
            let (status, body) = handle(&mut req, &server, &mut replay);
            let resp = tiny_http::Response::from_string(body)
                .with_status_code(status)
                .with_header(tiny_http::Header::from_bytes("Content-Type", "application/json").expect("header"));
            let _ = req.respond(resp);
        }
    });
    Ok(NetServer { http, thread: Some(thread), port })
}

fn plain_error(status: u16, code: &str) -> (u16, String) {
    (status, json!({ "error": code }).to_string())
}

fn handle(req: &mut tiny_http::Request, server: &Arc<Mutex<Server>>, replay: &mut Replay) -> (u16, String) {
    let kind = match (req.method(), req.url()) {
        (tiny_http::Method::Post, "/v1/pair") => "pair",
        (tiny_http::Method::Post, "/v1/push") => "push",
        (tiny_http::Method::Post, "/v1/pull") => "pull",
        (tiny_http::Method::Post, "/v1/blob_missing") => "blob_missing",
        (tiny_http::Method::Post, "/v1/blob_put") => "blob_put",
        (tiny_http::Method::Post, "/v1/blob_get") => "blob_get",
        (tiny_http::Method::Get, "/v1/ping") => return (200, json!({ "mizan": VERSION }).to_string()),
        _ => return plain_error(404, "not_found"),
    };
    let mut raw = Vec::new();
    use std::io::Read;
    if req.as_reader().take(MAX_BODY as u64 + 1).read_to_end(&mut raw).is_err() || raw.len() > MAX_BODY {
        return plain_error(413, "too_large");
    }
    let Ok(sealed) = serde_json::from_slice::<Sealed>(&raw) else { return plain_error(400, "bad_message") };
    let mut srv = server.lock().unwrap_or_else(|e| e.into_inner());

    // Find the key: the pairing token's for "pair", the computer's otherwise.
    let key_hex = if kind == "pair" {
        srv.conn.query_row("SELECT key FROM srv_pairing WHERE token = ?1", [&sealed.id], |r| r.get::<_, String>(0)).optional().ok().flatten()
    } else {
        srv.conn.query_row("SELECT key FROM srv_device WHERE id = ?1 AND key IS NOT NULL", [&sealed.id], |r| r.get::<_, String>(0)).optional().ok().flatten()
    };
    let Some(key) = key_hex.and_then(|k| key_from_hex(&k).ok()) else {
        return plain_error(401, if kind == "pair" { "bad_pairing_code" } else { "not_paired" });
    };
    let Ok(plain) = open_sealed(&key, &request_aad(kind, &sealed.id), &sealed.n, &sealed.c) else { return plain_error(401, "bad_key") };
    let Ok(env) = serde_json::from_slice::<Envelope>(&plain) else { return plain_error(400, "bad_message") };
    if let Err(Error::Validation { code, .. }) = replay.check(&env.rid, env.ts) {
        return plain_error(401, code);
    }

    let result: Result<Value> = (|| match kind {
        "pair" => {
            let device_id = env.body["device_id"].as_str().ok_or(refused("bad_message"))?;
            let name = env.body["device_name"].as_str().unwrap_or("?");
            srv.redeem(&sealed.id, device_id, name)?;
            Ok(json!({ "server_id": srv.server_id()? }))
        }
        "push" => {
            let r: PushRequest = serde_json::from_value(env.body.clone())?;
            if r.device.id != sealed.id {
                return Err(refused("device_mismatch"));
            }
            Ok(serde_json::to_value(srv.push(&r)?)?)
        }
        "blob_missing" => {
            let shas: Vec<String> = serde_json::from_value(env.body["shas"].clone())?;
            Ok(json!({ "missing": srv.blobs_missing(&sealed.id, &shas)? }))
        }
        "blob_put" => {
            let sha = env.body["sha"].as_str().ok_or(refused("bad_message"))?;
            let content = BASE64.decode(env.body["content"].as_str().unwrap_or("").as_bytes()).map_err(|_| refused("bad_message"))?;
            srv.put_blob(&sealed.id, sha, &content)?;
            Ok(json!({}))
        }
        "blob_get" => {
            let sha = env.body["sha"].as_str().ok_or(refused("bad_message"))?;
            Ok(json!({ "content": srv.get_blob(&sealed.id, sha)?.map(|c| BASE64.encode(&c)) }))
        }
        _ => {
            let r: PullRequest = serde_json::from_value(env.body.clone())?;
            if r.device_id != sealed.id {
                return Err(refused("device_mismatch"));
            }
            Ok(serde_json::to_value(srv.pull(&r)?)?)
        }
    })();
    let answer = match result {
        Ok(v) => json!({ "ok": v }),
        Err(Error::Validation { field, code }) => json!({ "err": code, "field": field }),
        Err(e) => json!({ "err": "server_error", "detail": e.to_string() }),
    };
    let (n, c) = seal(&key, &answer_aad(kind, &env.rid), answer.to_string().as_bytes());
    (200, json!({ "id": sealed.id, "n": n, "c": c }).to_string())
}

// ---------------------------------------------------------------- client

/// Talks to the office server, trying each known address in turn.
pub struct HttpTransport {
    pub hosts: Vec<String>,
    pub port: u16,
    id: String,
    key: [u8; 32],
    agent: ureq::Agent,
    /// The address that answered last, tried first next time.
    pub working_host: Option<String>,
}

impl HttpTransport {
    pub fn new(hosts: Vec<String>, port: u16, id: &str, key_hex: &str) -> Result<HttpTransport> {
        Ok(HttpTransport {
            hosts, port, id: id.to_string(), key: key_from_hex(key_hex)?, working_host: None,
            agent: ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(4)).timeout(Duration::from_secs(120)).build(),
        })
    }

    fn call(&mut self, kind: &str, body: Value) -> Result<Value> {
        let rid = uuid::Uuid::now_v7().to_string();
        let env = Envelope { ts: now_ms(), rid: rid.clone(), body };
        let (n, c) = seal(&self.key, &request_aad(kind, &self.id), &serde_json::to_vec(&env)?);
        let payload = json!({ "id": self.id, "n": n, "c": c }).to_string();
        let mut order: Vec<String> = self.working_host.iter().cloned().collect();
        order.extend(self.hosts.iter().filter(|h| Some(*h) != self.working_host.as_ref()).cloned());
        let mut last_err = refused("unreachable");
        for host in order {
            let url = format!("http://{}:{}/v1/{kind}", host, self.port);
            match self.agent.post(&url).set("Content-Type", "application/json").send_string(&payload) {
                Ok(resp) => {
                    self.working_host = Some(host);
                    let text = resp.into_string().map_err(Error::Io)?;
                    let sealed: Sealed = serde_json::from_str(&text).map_err(|_| refused("bad_message"))?;
                    let plain = open_sealed(&self.key, &answer_aad(kind, &rid), &sealed.n, &sealed.c)?;
                    let answer: Value = serde_json::from_slice(&plain)?;
                    if let Some(code) = answer.get("err").and_then(Value::as_str) {
                        return Err(Error::Validation { field: "sync".into(), code: static_code(code) });
                    }
                    return Ok(answer["ok"].clone());
                }
                Err(ureq::Error::Status(_, resp)) => {
                    // An answer from a Mizan server that refused us: no point trying others.
                    let text = resp.into_string().unwrap_or_default();
                    let code = serde_json::from_str::<Value>(&text).ok().and_then(|v| v["error"].as_str().map(static_code)).unwrap_or("refused");
                    return Err(Error::Validation { field: "sync".into(), code });
                }
                Err(_) => last_err = refused("unreachable"),
            }
        }
        Err(last_err)
    }
}

/// Error codes received over the network, mapped onto the known set.
fn static_code(code: &str) -> &'static str {
    const KNOWN: &[&str] = &[
        "not_paired", "device_revoked", "bad_key", "bad_message", "replayed", "clock_skew", "bad_pairing_code",
        "pairing_used", "pairing_expired", "seats_full", "audit_chain", "audit_mismatch", "audit_device",
        "device_mismatch", "unknown_field", "unknown_entity", "server_error", "too_large", "not_found", "blob_mismatch",
    ];
    KNOWN.iter().copied().find(|k| *k == code).unwrap_or("refused")
}

impl Transport for HttpTransport {
    fn push(&mut self, req: &PushRequest) -> Result<PushResponse> {
        Ok(serde_json::from_value(self.call("push", serde_json::to_value(req)?)?)?)
    }
    fn pull(&mut self, req: &PullRequest) -> Result<PullResponse> {
        Ok(serde_json::from_value(self.call("pull", serde_json::to_value(req)?)?)?)
    }
    fn blobs_missing(&mut self, _device_id: &str, shas: &[String]) -> Result<Vec<String>> {
        Ok(serde_json::from_value(self.call("blob_missing", json!({ "shas": shas }))?["missing"].clone())?)
    }
    fn put_blob(&mut self, _device_id: &str, sha: &str, content: &[u8]) -> Result<()> {
        self.call("blob_put", json!({ "sha": sha, "content": BASE64.encode(content) })).map(|_| ())
    }
    fn get_blob(&mut self, _device_id: &str, sha: &str) -> Result<Option<Vec<u8>>> {
        let v = self.call("blob_get", json!({ "sha": sha }))?;
        match v["content"].as_str() {
            Some(c) => Ok(Some(BASE64.decode(c.as_bytes()).map_err(|_| refused("bad_message"))?)),
            None => Ok(None),
        }
    }
}

// ---------------------------------------------------------------- this computer's link

/// How this computer reaches its office server.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OfficeLink {
    pub server_id: String,
    pub hosts: Vec<String>,
    pub port: u16,
    #[serde(skip_serializing)]
    pub key: String,
}

impl Session {
    pub fn office_link(&self) -> Result<Option<OfficeLink>> {
        let raw: Option<String> = self.conn.query_row("SELECT value FROM app_meta WHERE key = 'office_link'", [], |r| r.get(0)).optional()?;
        Ok(match raw {
            Some(r) => {
                let v: Value = serde_json::from_str(&r)?;
                Some(OfficeLink {
                    server_id: v["server_id"].as_str().unwrap_or_default().into(),
                    hosts: serde_json::from_value(v["hosts"].clone()).unwrap_or_default(),
                    port: v["port"].as_u64().unwrap_or(DEFAULT_PORT as u64) as u16,
                    key: v["key"].as_str().unwrap_or_default().into(),
                })
            }
            None => None,
        })
    }

    fn save_link(&self, link: &OfficeLink) -> Result<()> {
        let v = json!({ "server_id": link.server_id, "hosts": link.hosts, "port": link.port, "key": link.key });
        self.conn.execute(
            "INSERT INTO app_meta (key, value) VALUES ('office_link', ?1) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [v.to_string()],
        )?;
        Ok(())
    }

    /// Joins an office server with a pairing code, then makes the first sync.
    pub fn join_office(&mut self, code_text: &str) -> Result<crate::sync::SyncReport> {
        let code = PairingCode::parse(code_text)?;
        if let Some(existing) = self.office_link()? {
            if existing.server_id != code.s {
                return Err(refused("other_office"));
            }
        }
        let device_name: String = self.conn.query_row("SELECT name FROM device WHERE id = ?1", [&self.device_id], |r| r.get(0))?;
        // Pairing is sealed with the code's key and addressed by its token.
        let mut t = HttpTransport::new(code.h.clone(), code.p, &code.t, &code.k)?;
        let answer = t.call("pair", json!({ "device_id": self.device_id, "device_name": device_name }))?;
        if answer["server_id"].as_str() != Some(code.s.as_str()) {
            return Err(refused("other_office"));
        }
        let mut hosts = code.h.clone();
        if let Some(w) = t.working_host.clone() {
            hosts.retain(|h| *h != w);
            hosts.insert(0, w);
        }
        self.save_link(&OfficeLink { server_id: code.s, hosts, port: code.p, key: code.k })?;
        self.audit("sync.joined_office", Some(&json!({ "device": device_name })))?;
        self.sync_with_office()
    }

    /// Links the office computer to its own server (same key mechanism, localhost).
    pub fn link_local_server(&mut self, server: &Server, port: u16) -> Result<()> {
        let name: String = self.conn.query_row("SELECT name FROM device WHERE id = ?1", [&self.device_id], |r| r.get(0))?;
        let key = server.add_local_device(&self.device_id, &name)?;
        self.save_link(&OfficeLink { server_id: server.server_id()?, hosts: vec!["127.0.0.1".into()], port, key })
    }

    pub fn sync_with_office(&mut self) -> Result<crate::sync::SyncReport> {
        let link = self.office_link()?.ok_or(refused("no_office"))?;
        let mut t = HttpTransport::new(link.hosts.clone(), link.port, &self.device_id, &link.key)?;
        let report = self.sync(&mut t)?;
        // Remember which address worked.
        if let Some(w) = t.working_host {
            if link.hosts.first() != Some(&w) {
                let mut hosts = link.hosts.clone();
                hosts.retain(|h| *h != w);
                hosts.insert(0, w);
                self.save_link(&OfficeLink { hosts, ..link })?;
            }
        }
        Ok(report)
    }

    /// Key for the office server's own database, kept inside this computer's
    /// encrypted database.
    pub fn server_db_key(&self) -> Result<crate::vault::Dek> {
        let existing: Option<String> = self.conn.query_row("SELECT value FROM app_meta WHERE key = 'server_db_key'", [], |r| r.get(0)).optional()?;
        let hex_key = match existing {
            Some(k) => k,
            None => {
                let k = hex::encode(new_key());
                self.conn.execute("INSERT INTO app_meta (key, value) VALUES ('server_db_key', ?1)", [&k])?;
                k
            }
        };
        Ok(zeroize::Zeroizing::new(key_from_hex(&hex_key)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_messages_need_the_right_key_and_purpose() {
        let k = new_key();
        let (n, c) = seal(&k, "a", b"hello");
        assert_eq!(open_sealed(&k, "a", &n, &c).unwrap(), b"hello");
        assert!(open_sealed(&k, "b", &n, &c).is_err()); // replayed elsewhere
        assert!(open_sealed(&new_key(), "a", &n, &c).is_err());
    }

    #[test]
    fn pairing_codes_round_trip_and_bad_ones_are_refused() {
        let code = PairingCode { s: "srv".into(), h: vec!["192.168.1.10".into(), "BUREAU-PC".into()], p: 47820, t: "tok".into(), k: hex::encode([1u8; 32]) };
        let text = code.encode();
        // Pasted with line breaks and spaces, it still works.
        let messy = format!(" {}\n{} ", &text[..20], &text[20..]);
        assert_eq!(PairingCode::parse(&messy).unwrap(), code);
        assert!(PairingCode::parse("MZP1.garbage").is_err());
        assert!(PairingCode::parse("hello").is_err());
    }

    #[test]
    fn replays_and_old_requests_are_refused() {
        let mut r = Replay::default();
        r.check("a", now_ms()).unwrap();
        assert!(r.check("a", now_ms()).is_err());
        assert!(r.check("b", now_ms() - 10 * 60_000).is_err());
    }
}

/// A computer paired with the office server, as shown in its settings.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub status: String,
    pub created_at: i64,
    pub last_seen: Option<i64>,
}

impl Server {
    pub fn devices(&self) -> Result<Vec<DeviceInfo>> {
        let mut stmt = self.conn.prepare("SELECT id, name, status, created_at, last_seen FROM srv_device ORDER BY created_at")?;
        let rows = stmt.query_map([], |r| Ok(DeviceInfo { id: r.get(0)?, name: r.get(1)?, status: r.get(2)?, created_at: r.get(3)?, last_seen: r.get(4)? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

/// The first address that answers as a Mizan server within a short time, so a sync
/// never blocks the app for long when the office computer is off.
pub fn reachable(hosts: &[String], port: u16) -> Option<String> {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_millis(1500)).build();
    hosts.iter().find(|h| {
        agent.get(&format!("http://{h}:{port}/v1/ping")).call().ok()
            .and_then(|r| r.into_string().ok())
            .is_some_and(|t| t.contains(VERSION))
    }).cloned()
}

/// Addresses other computers can use to reach this one: its main network address and
/// its computer name.
pub fn local_addresses() -> Vec<String> {
    let mut out = Vec::new();
    // Connecting a UDP socket sends nothing; it only picks the outgoing interface.
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("192.168.1.1:9").is_ok() || sock.connect("10.0.0.1:9").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                if !addr.ip().is_loopback() && !addr.ip().is_unspecified() {
                    out.push(addr.ip().to_string());
                }
            }
        }
    }
    for var in ["COMPUTERNAME", "HOSTNAME"] {
        if let Ok(name) = std::env::var(var) {
            if !name.is_empty() && !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}
