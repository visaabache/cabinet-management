//! Tauri command layer. All data handling lives in `cabinet-core`; this file only maps
//! UI calls to it and keeps the unlocked session in memory.

use cabinet_core::{DataDir, Error, KdfParams, Session, VaultStatus};
use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{Manager, State};

/// Failed unlock attempts allowed before a cool-down.
const MAX_FAILED_ATTEMPTS: u32 = 5;
const COOL_DOWN: Duration = Duration::from_secs(60);

struct AppState {
    dir: DataDir,
    session: Mutex<Option<Session>>,
    failures: Mutex<(u32, Option<Instant>)>,
}

/// Errors sent to the UI as stable codes; the UI translates them.
#[derive(Debug, Serialize)]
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
}

#[tauri::command]
fn status(state: State<AppState>) -> StatusDto {
    let session = state.session.lock().unwrap();
    StatusDto {
        status: state.dir.status(),
        unlocked: session.is_some(),
        device_id: session.as_ref().map(|s| s.device_id.clone()),
    }
}

#[tauri::command]
async fn create_vault(state: State<'_, AppState>, password: String, device_name: String) -> Result<String, UiError> {
    let name = device_name.trim();
    let name = if name.is_empty() { "Office" } else { name };
    let (session, recovery) = cabinet_core::create(&state.dir, &password, name, KdfParams::DEFAULT)?;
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
    Ok(())
}

#[tauri::command]
async fn recover(state: State<'_, AppState>, recovery_key: String, new_password: String) -> Result<(), UiError> {
    check_cool_down(&state)?;
    let result = cabinet_core::recover(&state.dir, &recovery_key, &new_password);
    record_result(&state, !matches!(result, Err(Error::WrongRecoveryKey | Error::InvalidRecoveryKeyFormat)));
    *state.session.lock().unwrap() = Some(result?);
    Ok(())
}

#[tauri::command]
fn lock(state: State<AppState>) {
    if let Some(s) = state.session.lock().unwrap().take() {
        let _ = s.audit("local-user", "session.locked", None);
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
fn verify_audit(state: State<AppState>) -> Result<cabinet_core::audit::VerifyReport, UiError> {
    let guard = state.session.lock().unwrap();
    let session = guard.as_ref().ok_or(ui("locked"))?;
    Ok(session.verify_audit()?)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_data_dir().expect("app data directory");
            app.manage(AppState { dir: DataDir::new(dir), session: Mutex::new(None), failures: Mutex::new((0, None)) });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![status, create_vault, unlock, recover, lock, change_password, verify_audit])
        .run(tauri::generate_context!())
        .expect("error while running the application");
}
