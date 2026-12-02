//! Tauri command layer. All data handling lives in `cabinet-core`; this file only maps
//! UI calls to it and keeps the unlocked session in memory.

use cabinet_core::entities::{ListQuery, ENTITIES};
use cabinet_core::{DataDir, Error, KdfParams, Session, VaultStatus};
use serde_json::{Map, Value};
use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{Manager, State};

mod dictation;
mod ocr;

/// Failed unlock attempts allowed before a cool-down.
const MAX_FAILED_ATTEMPTS: u32 = 5;
const COOL_DOWN: Duration = Duration::from_secs(60);

struct AppState {
    dir: DataDir,
    session: Mutex<Option<Session>>,
    failures: Mutex<(u32, Option<Instant>)>,
    /// The office server, when this computer hosts it. Keeps running while the app is
    /// locked, so the other computers can still sync.
    office: Mutex<Option<OfficeServer>>,
}

struct OfficeServer {
    server: std::sync::Arc<Mutex<cabinet_core::server::Server>>,
    _net: cabinet_core::net::NetServer,
}

/// Errors sent to the UI as stable codes; the UI translates them.
#[derive(Clone, Debug, Serialize)]
struct UiError {
    code: &'static str,
    detail: Option<String>,
}

impl From<Error> for UiError {
    fn from(e: Error) -> Self {
        let code = match &e {
            Error::VaultMissing => "vault_missing",
            Error::VaultExists => "vault_exists",
            Error::WrongPassword => "wrong_password",
            Error::WrongRecoveryKey => "wrong_recovery_key",
            Error::InvalidRecoveryKeyFormat => "invalid_recovery_key",
            Error::WeakPassword { .. } => "weak_password",
            Error::CorruptVault(_) | Error::DatabaseKeyMismatch => "vault_damaged",
            Error::Validation { field, code } => {
                return UiError { code: "validation", detail: Some(format!("{field}:{code}")) }
            }
            Error::NotFound => "not_found",
            Error::ReadOnly => "read_only",
            Error::InUse { by } => return UiError { code: "in_use", detail: Some(by.to_string()) },
            Error::Db(_) | Error::Io(_) | Error::Json(_) => "internal",
        };
        // Technical detail only for unexpected errors; never for wrong credentials.
        let detail = matches!(code, "internal" | "vault_damaged").then(|| e.to_string());
        UiError { code, detail }
    }
}

fn ui(code: &'static str) -> UiError {
    UiError { code, detail: None }
}

#[derive(Serialize)]
struct StatusDto {
    status: VaultStatus,
    unlocked: bool,
    device_id: Option<String>,
    user_name: Option<String>,
}

#[tauri::command]
fn status(state: State<AppState>) -> StatusDto {
    let session = state.session.lock().unwrap();
    StatusDto {
        status: state.dir.status(),
        unlocked: session.is_some(),
        device_id: session.as_ref().map(|s| s.device_id.clone()),
        user_name: session.as_ref().map(|s| s.user_name.clone()),
    }
}

#[tauri::command]
async fn create_vault(state: State<'_, AppState>, password: String, device_name: String, owner_name: String) -> Result<String, UiError> {
    let name = device_name.trim();
    let name = if name.is_empty() { "Office" } else { name };
    let (session, recovery) = cabinet_core::create(&state.dir, &password, name, &owner_name, KdfParams::DEFAULT)?;
    *state.session.lock().unwrap() = Some(session);
    Ok(recovery.as_str().to_string())
}

/// Refuses attempts during a cool-down after repeated failures. Argon2 already makes
/// each guess slow; this stops someone at the keyboard from trying a long list.
fn check_cool_down(state: &AppState) -> Result<(), UiError> {
    let mut f = state.failures.lock().unwrap();
    if let Some(until) = f.1 {
        if Instant::now() < until {
            return Err(UiError { code: "too_many_attempts", detail: Some((until - Instant::now()).as_secs().to_string()) });
        }
        *f = (0, None);
    }
    Ok(())
}

fn record_result(state: &AppState, ok: bool) {
    let mut f = state.failures.lock().unwrap();
    if ok {
        *f = (0, None);
    } else {
        f.0 += 1;
        if f.0 >= MAX_FAILED_ATTEMPTS {
            f.1 = Some(Instant::now() + COOL_DOWN);
        }
    }
}

#[tauri::command]
async fn unlock(state: State<'_, AppState>, password: String) -> Result<(), UiError> {
    check_cool_down(&state)?;
    let result = cabinet_core::unlock(&state.dir, &password);
    record_result(&state, !matches!(result, Err(Error::WrongPassword)));
    *state.session.lock().unwrap() = Some(result?);
    start_office_if_needed(&state);
    Ok(())
}

#[tauri::command]
async fn recover(state: State<'_, AppState>, recovery_key: String, new_password: String) -> Result<(), UiError> {
    check_cool_down(&state)?;
    let result = cabinet_core::recover(&state.dir, &recovery_key, &new_password);
    record_result(&state, !matches!(result, Err(Error::WrongRecoveryKey | Error::InvalidRecoveryKeyFormat)));
    *state.session.lock().unwrap() = Some(result?);
    start_office_if_needed(&state);
    Ok(())
}

#[tauri::command]
fn lock(state: State<AppState>) {
    clear_open_copies();
    if let Some(mut s) = state.session.lock().unwrap().take() {
        // A due automatic backup runs before the database closes; failure must not
        // prevent locking.
        let _ = s.auto_backup_if_due();
        let _ = s.audit("session.locked", None);
    }
}

#[tauri::command]
async fn change_password(state: State<'_, AppState>, current: String, new_password: String) -> Result<(), UiError> {
    let mut guard = state.session.lock().unwrap();
    let session = guard.as_mut().ok_or(ui("locked"))?;
    session.change_password(&current, &new_password)?;
    Ok(())
}

#[tauri::command]
fn license_status(state: State<AppState>) -> Result<cabinet_core::license::Status, UiError> {
    with_session(&state, |s| s.license_status())
}

#[tauri::command]
fn activate_license(state: State<AppState>, text: String) -> Result<cabinet_core::license::Status, UiError> {
    with_session(&state, |s| s.activate_license(&text))
}

#[tauri::command]
fn firm_profile(state: State<AppState>) -> Result<cabinet_core::FirmProfile, UiError> {
    with_session(&state, |s| s.firm_profile())
}

#[tauri::command]
fn set_firm_profile(state: State<AppState>, name: String, logo: Option<String>) -> Result<cabinet_core::FirmProfile, UiError> {
    with_session(&state, |s| s.set_firm_profile(&name, logo.as_deref()))
}

/// The product was first released as "Cabinet Abache et Sadik" with another app
/// identifier, so its data lives in another folder. Move it once to the new folder.
fn move_data_from_old_identifier(new_dir: &std::path::Path) {
    const OLD_IDENTIFIER: &str = "ma.cabinetabache-sadik.management";
    let Some(parent) = new_dir.parent() else { return };
    let old_dir = parent.join(OLD_IDENTIFIER);
    if old_dir.join("vault.json").exists() && !new_dir.join("vault.json").exists() {
        if new_dir.exists() {
            // Only an empty folder (e.g. web view cache) can be replaced.
            if std::fs::read_dir(new_dir).map(|mut d| d.next().is_some()).unwrap_or(true) {
                let _ = std::fs::rename(new_dir, parent.join(format!("{}.before-move", new_dir.file_name().unwrap_or_default().to_string_lossy())));
            } else {
                let _ = std::fs::remove_dir(new_dir);
            }
        }
        if let Err(e) = std::fs::rename(&old_dir, new_dir) {
            eprintln!("could not move data from {}: {e}", old_dir.display());
        }
    }
}

#[tauri::command]
fn activity_log(state: State<AppState>, query: cabinet_core::audit::LogQuery) -> Result<Vec<cabinet_core::audit::LogEntry>, UiError> {
    with_session(&state, |s| s.activity(&query))
}

#[tauri::command]
fn verify_audit(state: State<AppState>) -> Result<cabinet_core::audit::VerifyReport, UiError> {
    let guard = state.session.lock().unwrap();
    let session = guard.as_ref().ok_or(ui("locked"))?;
    Ok(session.verify_audit()?)
}

/// Runs `f` on the unlocked session, or fails with "locked".
fn with_session<T>(state: &AppState, f: impl FnOnce(&mut Session) -> cabinet_core::Result<T>) -> Result<T, UiError> {
    let mut guard = state.session.lock().unwrap();
    let session = guard.as_mut().ok_or(ui("locked"))?;
    Ok(f(session)?)
}

/// Field definitions, so the interface builds its forms from the same rules the core enforces.
#[tauri::command]
fn schema() -> &'static [cabinet_core::entities::Entity] {
    ENTITIES
}

#[tauri::command]
fn record_list(state: State<AppState>, entity: String, query: ListQuery) -> Result<Vec<Map<String, Value>>, UiError> {
    with_session(&state, |s| s.list(&entity, &query))
}

#[tauri::command]
fn record_get(state: State<AppState>, entity: String, id: String) -> Result<Option<Map<String, Value>>, UiError> {
    with_session(&state, |s| s.get(&entity, &id))
}

#[tauri::command]
fn conflict_run(state: State<AppState>, subject: String, parties: Vec<cabinet_core::conflicts::Party>) -> Result<Map<String, Value>, UiError> {
    with_session(&state, |s| s.run_conflict_check(&subject, &parties))
}

#[tauri::command]
fn conflict_decide(state: State<AppState>, id: String, decision: String, note: String, matter_id: Option<String>) -> Result<Map<String, Value>, UiError> {
    with_session(&state, |s| s.decide_conflict_check(&id, &decision, &note, matter_id.as_deref()))
}

#[tauri::command]
fn deadline_compute(state: State<AppState>, rule_id: String, starts_on: String) -> Result<cabinet_core::calendar::Computed, UiError> {
    with_session(&state, |s| s.compute_deadline(&rule_id, &starts_on))
}

#[tauri::command]
fn agenda(state: State<AppState>, from: String, to: String, today: String) -> Result<Vec<cabinet_core::calendar::AgendaItem>, UiError> {
    with_session(&state, |s| s.agenda(&from, &to, &today))
}

#[tauri::command]
fn backup_settings(state: State<AppState>) -> Result<cabinet_core::BackupSettings, UiError> {
    with_session(&state, |s| s.backup_settings())
}

#[tauri::command]
fn set_backup_settings(state: State<AppState>, dir: Option<String>, keep: u32, auto: bool) -> Result<cabinet_core::BackupSettings, UiError> {
    with_session(&state, |s| s.set_backup_settings(dir.as_deref(), keep, auto))
}

#[tauri::command]
async fn backup_now(state: State<'_, AppState>, dest: Option<String>) -> Result<cabinet_core::backup::BackupInfo, UiError> {
    with_session(&state, |s| s.backup_now(dest.as_deref()))
}

#[tauri::command]
async fn auto_backup(state: State<'_, AppState>) -> Result<Option<cabinet_core::backup::BackupInfo>, UiError> {
    with_session(&state, |s| s.auto_backup_if_due())
}

#[tauri::command]
async fn verify_backup(state: State<'_, AppState>, path: String) -> Result<cabinet_core::backup::Manifest, UiError> {
    with_session(&state, |s| s.verify_backup(&path))
}

/// What a backup file says about itself (firm, computer, date). Works while locked.
#[tauri::command]
fn inspect_backup(path: String) -> Result<cabinet_core::backup::Manifest, UiError> {
    Ok(cabinet_core::backup::inspect(std::path::Path::new(&path))?)
}

/// Restores a backup while locked. Current data is kept aside, never deleted.
#[tauri::command]
async fn restore_backup(state: State<'_, AppState>, path: String, password: String) -> Result<Option<String>, UiError> {
    if state.session.lock().unwrap().is_some() {
        return Err(ui("unlocked"));
    }
    check_cool_down(&state)?;
    let result = cabinet_core::restore_backup(&state.dir, std::path::Path::new(&path), &password);
    record_result(&state, !matches!(result, Err(Error::WrongPassword)));
    Ok(result?.map(|p| p.to_string_lossy().to_string()))
}

// ---------------------------------------------------------------- office network (M9)

/// Computers allowed by the licence; none during the trial.
fn seat_limit(s: &Session) -> Option<u32> {
    use cabinet_core::license::Status;
    match s.license_status().ok()? {
        Status::Active { license, .. } | Status::Grace { license, .. } => Some(license.seats),
        _ => None,
    }
}

fn open_office_server(state: &AppState, s: &mut Session) -> cabinet_core::Result<()> {
    let mut office = state.office.lock().unwrap();
    if office.is_none() {
        let path = state.dir.vault_path().with_file_name("server.db");
        let server = cabinet_core::server::Server::open(&path, &s.server_db_key()?)?;
        let server = std::sync::Arc::new(Mutex::new(server));
        let net = cabinet_core::net::serve(&format!("0.0.0.0:{}", cabinet_core::net::DEFAULT_PORT), server.clone())?;
        s.link_local_server(&server.lock().unwrap(), net.port)?;
        *office = Some(OfficeServer { server, _net: net });
    }
    if let Some(o) = office.as_ref() {
        o.server.lock().unwrap().set_seat_limit(seat_limit(s))?;
    }
    Ok(())
}

/// After unlocking on the office computer, its server starts (if not already running).
fn start_office_if_needed(state: &AppState) {
    let mut guard = state.session.lock().unwrap();
    if let Some(s) = guard.as_mut() {
        if s.office_mode().ok().as_deref() == Some("server") {
            let _ = open_office_server(state, s);
        }
    }
}

#[derive(Serialize)]
struct OfficeStatusDto {
    mode: String,
    running: bool,
    port: u16,
    addresses: Vec<String>,
    link_hosts: Vec<String>,
    pending: i64,
    last_sync_at: Option<i64>,
    conflicts: Vec<cabinet_core::sync::ConflictInfo>,
    devices: Vec<cabinet_core::net::DeviceInfo>,
    /// Every computer this one knows, for naming the source of a conflict.
    known_devices: Vec<cabinet_core::sync::Person>,
    seats: Option<u32>,
}

#[tauri::command]
fn office_status(state: State<AppState>) -> Result<OfficeStatusDto, UiError> {
    let devices = match state.office.lock().unwrap().as_ref() {
        Some(o) => o.server.lock().unwrap().devices()?,
        None => Vec::new(),
    };
    let running = state.office.lock().unwrap().is_some();
    with_session(&state, |s| {
        Ok(OfficeStatusDto {
            mode: s.office_mode()?,
            running,
            port: cabinet_core::net::DEFAULT_PORT,
            addresses: cabinet_core::net::local_addresses(),
            link_hosts: s.office_link()?.map(|l| l.hosts).unwrap_or_default(),
            pending: s.pending_changes()?,
            last_sync_at: s.last_sync_at()?,
            conflicts: s.sync_conflicts()?,
            devices,
            known_devices: s.known_devices()?,
            seats: seat_limit(s),
        })
    })
}

/// Makes this computer the office server.
#[tauri::command]
async fn office_start_server(state: State<'_, AppState>) -> Result<(), UiError> {
    let mut guard = state.session.lock().unwrap();
    let s = guard.as_mut().ok_or(ui("locked"))?;
    if s.office_mode()? == "member" {
        return Err(ui("office_member"));
    }
    open_office_server(&state, s)?;
    s.set_office_mode("server")?;
    s.audit("sync.server_started", None)?;
    s.sync_with_office()?;
    Ok(())
}

#[tauri::command]
fn office_pairing_code(state: State<AppState>) -> Result<String, UiError> {
    let office = state.office.lock().unwrap();
    let o = office.as_ref().ok_or(ui("office_not_running"))?;
    let code = o.server.lock().unwrap().create_pairing(&cabinet_core::net::local_addresses(), cabinet_core::net::DEFAULT_PORT)?;
    Ok(code.encode())
}

#[tauri::command]
fn office_revoke(state: State<AppState>, device_id: String) -> Result<(), UiError> {
    let office = state.office.lock().unwrap();
    let o = office.as_ref().ok_or(ui("office_not_running"))?;
    o.server.lock().unwrap().revoke_device(&device_id)?;
    Ok(())
}

/// Joins the office server with a pairing code from the office computer.
#[tauri::command]
async fn office_join(state: State<'_, AppState>, code: String) -> Result<cabinet_core::sync::SyncReport, UiError> {
    let mut guard = state.session.lock().unwrap();
    let s = guard.as_mut().ok_or(ui("locked"))?;
    if s.office_mode()? == "server" {
        return Err(ui("office_is_server"));
    }
    let report = s.join_office(&code)?;
    s.set_office_mode("member")?;
    Ok(report)
}

/// Syncs now. Returns None when this computer works alone or the office server is not
/// reachable (checked quickly first, without holding the app busy).
#[tauri::command]
async fn office_sync(state: State<'_, AppState>) -> Result<Option<cabinet_core::sync::SyncReport>, UiError> {
    let link = {
        let guard = state.session.lock().unwrap();
        let s = guard.as_ref().ok_or(ui("locked"))?;
        if s.office_mode()? == "solo" {
            return Ok(None);
        }
        s.office_link()?
    };
    let Some(link) = link else { return Ok(None) };
    if cabinet_core::net::reachable(&link.hosts, link.port).is_none() {
        return Err(ui("office_unreachable"));
    }
    let mut guard = state.session.lock().unwrap();
    let s = guard.as_mut().ok_or(ui("locked"))?;
    Ok(Some(s.sync_with_office()?))
}

#[tauri::command]
fn office_resolve(state: State<AppState>, conflict_id: i64, keep_other: bool) -> Result<(), UiError> {
    with_session(&state, |s| s.resolve_conflict(conflict_id, keep_other))
}

// ---------------------------------------------------------------- documents (M5)

/// Decrypted copies opened in other programs live here while the app is unlocked.
fn open_copies_dir() -> std::path::PathBuf {
    std::env::temp_dir().join("mizan-open")
}

/// Removes every decrypted copy (on lock and at start).
fn clear_open_copies() {
    let _ = std::fs::remove_dir_all(open_copies_dir());
}

fn read_chosen_file(path: &str) -> Result<(String, Vec<u8>), UiError> {
    let p = std::path::Path::new(path);
    let len = std::fs::metadata(p).map_err(|_| ui("file_unreadable"))?.len();
    if len as i64 > cabinet_core::entities::MAX_FILE_BYTES {
        return Err(UiError { code: "validation", detail: Some("file:too_large".into()) });
    }
    let bytes = std::fs::read(p).map_err(|_| ui("file_unreadable"))?;
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "document".into());
    Ok((name, bytes))
}

#[tauri::command]
async fn document_add(state: State<'_, AppState>, matter_id: String, path: String, title: String, kind: String, doc_date: Option<String>) -> Result<Map<String, Value>, UiError> {
    let (name, bytes) = read_chosen_file(&path)?;
    with_session(&state, |s| s.add_document(&matter_id, &title, &kind, doc_date.as_deref().filter(|d| !d.is_empty()), &name, &bytes))
}

#[tauri::command]
async fn document_add_version(state: State<'_, AppState>, document_id: String, path: String, note: Option<String>) -> Result<Map<String, Value>, UiError> {
    let (name, bytes) = read_chosen_file(&path)?;
    with_session(&state, |s| s.add_document_version(&document_id, &name, &bytes, note.as_deref()))
}

fn content(state: &AppState, document_id: &str, version_id: Option<&str>) -> Result<(String, Vec<u8>), UiError> {
    with_session(state, |s| s.document_content(document_id, version_id))?.ok_or(ui("file_not_here_yet"))
}

/// Opens a document in the program Windows uses for its type (Word, PDF reader...).
#[tauri::command]
async fn document_open(app: tauri::AppHandle, state: State<'_, AppState>, document_id: String, version_id: Option<String>) -> Result<(), UiError> {
    use tauri_plugin_opener::OpenerExt;
    let (name, bytes) = content(&state, &document_id, version_id.as_deref())?;
    let dir = open_copies_dir().join(uuid_like());
    std::fs::create_dir_all(&dir).map_err(|e| UiError::from(Error::Io(e)))?;
    let path = dir.join(name);
    std::fs::write(&path, bytes).map_err(|e| UiError::from(Error::Io(e)))?;
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|_| ui("cannot_open"))?;
    Ok(())
}

fn uuid_like() -> String {
    format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0))
}

/// Saves a decrypted copy where the user chose (e.g. to send it by e-mail).
#[tauri::command]
async fn document_export(state: State<'_, AppState>, document_id: String, version_id: Option<String>, dest: String) -> Result<(), UiError> {
    let (_, bytes) = content(&state, &document_id, version_id.as_deref())?;
    std::fs::write(&dest, bytes).map_err(|e| UiError::from(Error::Io(e)))?;
    with_session(&state, |s| s.audit("document.exported", Some(&serde_json::json!({ "document": document_id }))).map(|_| ()))
}

// ------------------------------------------------------------------ drafts

/// Page.printToPDF options: A4 from the page's own CSS, page numbers in the footer.
#[cfg(windows)]
const PDF_PARAMS: &str = r#"{"printBackground":true,"preferCSSPageSize":true,"displayHeaderFooter":true,"headerTemplate":"<span></span>","footerTemplate":"<div style=\"width:100%;text-align:center;font-size:9pt;color:#666;font-family:serif\"><span class=\"pageNumber\"></span> / <span class=\"totalPages\"></span></div>","marginTop":0.9,"marginBottom":0.9,"marginLeft":0.9,"marginRight":0.9}"#;

/// Prints the window as print styles show it (only the draft's sheet) to PDF, through
/// WebView2's own Chromium engine, so Arabic is shaped exactly as on screen.
#[cfg(windows)]
async fn print_to_pdf(window: &tauri::WebviewWindow) -> Result<Vec<u8>, UiError> {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows_core::HSTRING;
    let (tx, rx) = std::sync::mpsc::channel::<Result<String, String>>();
    window
        .with_webview(move |wv| {
            let done = tx.clone();
            let start = move || -> windows_core::Result<()> {
                let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, json| {
                    let _ = done.send(result.map(|_| json).map_err(|e| e.message()));
                    Ok(())
                }));
                unsafe {
                    let core = wv.controller().CoreWebView2()?;
                    core.CallDevToolsProtocolMethod(&HSTRING::from("Page.printToPDF"), &HSTRING::from(PDF_PARAMS), &handler)
                }
            };
            if let Err(e) = start() {
                let _ = tx.send(Err(e.message()));
            }
        })
        .map_err(|_| ui("pdf_failed"))?;
    let reply = tauri::async_runtime::spawn_blocking(move || rx.recv_timeout(std::time::Duration::from_secs(90)))
        .await
        .map_err(|_| ui("pdf_failed"))?
        .map_err(|_| ui("pdf_failed"))?
        .map_err(|_| ui("pdf_failed"))?;
    let data = serde_json::from_str::<Value>(&reply).ok()
        .and_then(|v| v.get("data").and_then(Value::as_str).map(str::to_string))
        .ok_or(ui("pdf_failed"))?;
    data_encoding::BASE64.decode(data.as_bytes()).map_err(|_| ui("pdf_failed"))
}

#[cfg(not(windows))]
async fn print_to_pdf(_window: &tauri::WebviewWindow) -> Result<Vec<u8>, UiError> {
    Err(ui("pdf_unsupported"))
}

/// Exports a draft as Word or PDF: saved where the user chose (`dest`) and/or filed in
/// the matter's documents (`file`). Returns the filed document, if any.
#[tauri::command]
async fn draft_export(window: tauri::WebviewWindow, state: State<'_, AppState>, id: String, format: String, dest: Option<String>, file: bool) -> Result<Option<Map<String, Value>>, UiError> {
    let (name, bytes) = match format.as_str() {
        "docx" => with_session(&state, |s| s.draft_docx(&id))?,
        "pdf" => {
            let title = with_session(&state, |s| s.get("draft", &id))?.and_then(|d| d.get("title").and_then(Value::as_str).map(str::to_string)).ok_or(ui("not_found"))?;
            (cabinet_core::drafts::export_name(&title, "pdf"), print_to_pdf(&window).await?)
        }
        _ => return Err(ui("internal")),
    };
    if let Some(dest) = dest.filter(|d| !d.is_empty()) {
        std::fs::write(&dest, &bytes).map_err(|e| UiError::from(Error::Io(e)))?;
        with_session(&state, |s| s.audit("draft.exported", Some(&serde_json::json!({ "draft": id, "format": format }))).map(|_| ()))?;
    }
    if file {
        return with_session(&state, |s| s.file_draft(&id, &name, &bytes)).map(Some);
    }
    Ok(None)
}

#[tauri::command]
fn matter_account(state: State<AppState>, matter_id: String) -> Result<cabinet_core::money::Account, UiError> {
    with_session(&state, |s| s.matter_account(&matter_id))
}

#[tauri::command]
fn finance_overview(state: State<AppState>, from: String, to: String) -> Result<cabinet_core::money::Overview, UiError> {
    with_session(&state, |s| s.finance_overview(&from, &to))
}

#[tauri::command]
fn record_create(state: State<AppState>, entity: String, values: Map<String, Value>) -> Result<Map<String, Value>, UiError> {
    with_session(&state, |s| s.create(&entity, &values))
}

#[tauri::command]
fn record_update(state: State<AppState>, entity: String, id: String, changes: Map<String, Value>) -> Result<Map<String, Value>, UiError> {
    with_session(&state, |s| s.update(&entity, &id, &changes))
}

#[tauri::command]
fn record_delete(state: State<AppState>, entity: String, id: String) -> Result<(), UiError> {
    with_session(&state, |s| s.delete(&entity, &id))
}

/// Lets Mizan's own page use the microphone for dictation without WebView2's prompt
/// (other permissions keep their default behaviour).
#[cfg(windows)]
fn allow_microphone(window: &tauri::WebviewWindow) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_PERMISSION_KIND, COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, COREWEBVIEW2_PERMISSION_STATE_ALLOW};
    use webview2_com::PermissionRequestedEventHandler;
    let _ = window.with_webview(|wv| unsafe {
        let Ok(core) = wv.controller().CoreWebView2() else { return };
        let handler = PermissionRequestedEventHandler::create(Box::new(|_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
            args.PermissionKind(&mut kind)?;
            if kind == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE {
                args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
            }
            Ok(())
        }));
        let mut token = 0i64;
        let _ = core.add_PermissionRequested(&handler, &mut token);
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir().expect("app data directory");
            move_data_from_old_identifier(&dir);
            clear_open_copies();
            app.manage(AppState { dir: DataDir::new(dir), session: Mutex::new(None), failures: Mutex::new((0, None)), office: Mutex::new(None) });
            app.manage(dictation::Dictation::default());
            #[cfg(windows)]
            if let Some(window) = app.get_webview_window("main") {
                allow_microphone(&window);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            status, create_vault, unlock, recover, lock, change_password, verify_audit, activity_log, firm_profile, set_firm_profile, license_status, activate_license, conflict_run, conflict_decide, deadline_compute, agenda, backup_settings, set_backup_settings, backup_now, auto_backup, verify_backup, inspect_backup, restore_backup, office_status, office_start_server, office_pairing_code, office_revoke, office_join, office_sync, office_resolve, document_add, document_add_version, document_open, document_export, draft_export,
            dictation::dictation_status, dictation::dictation_download, dictation::dictation_cancel, dictation::dictation_select, dictation::dictation_log, ocr::ocr_read, ocr::ocr_scan, matter_account, finance_overview, dictation::dictation_prepare, dictation::dictation_start, dictation::dictation_stop,
            schema, record_list, record_get, record_create, record_update, record_delete
        ])
        .run(tauri::generate_context!())
        .expect("error while running the application");
}

#[cfg(test)]
mod tests {
    use super::move_data_from_old_identifier;

    #[test]
    fn data_moves_from_the_old_folder_once() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("ma.cabinetabache-sadik.management");
        let new = root.path().join("ma.mizan.app");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("vault.json"), "{}").unwrap();
        std::fs::write(old.join("cabinet.db"), "data").unwrap();

        move_data_from_old_identifier(&new);
        assert_eq!(std::fs::read_to_string(new.join("cabinet.db")).unwrap(), "data");
        assert!(!old.exists());

        // A second start changes nothing.
        move_data_from_old_identifier(&new);
        assert!(new.join("vault.json").exists());
    }

    #[test]
    fn existing_new_data_is_never_overwritten() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("ma.cabinetabache-sadik.management");
        let new = root.path().join("ma.mizan.app");
        for d in [&old, &new] {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("vault.json"), d.file_name().unwrap().to_string_lossy().as_bytes()).unwrap();
        }
        move_data_from_old_identifier(&new);
        assert_eq!(std::fs::read_to_string(new.join("vault.json")).unwrap(), "ma.mizan.app");
        assert!(old.join("vault.json").exists(), "old data left in place");
    }

    #[test]
    fn a_folder_with_only_cache_is_set_aside() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("ma.cabinetabache-sadik.management");
        let new = root.path().join("ma.mizan.app");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("vault.json"), "{}").unwrap();
        std::fs::create_dir_all(new.join("WebKitCache")).unwrap();
        move_data_from_old_identifier(&new);
        assert!(new.join("vault.json").exists());
        assert!(root.path().join("ma.mizan.app.before-move").join("WebKitCache").exists());
    }
}
