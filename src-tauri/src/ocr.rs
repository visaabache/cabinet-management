//! Text from a photo or a PDF (OCR), handwriting included, through the vendor's
//! server and Google (Gemini or Cloud Vision). This is the one feature that sends content out of
//! the computer, so the app asks for consent before each file and records the
//! sending in the activity log (file name and pages, never the content).

use serde::Serialize;
use serde_json::Value;
use tauri::State;

use crate::{ui, with_session, AppState, UiError};

/// The vendor's server: the Mizan website's worker (site/worker.js).
const OCR_URL: &str = match option_env!("MIZAN_OCR_URL") {
    Some(url) => url,
    None => "https://mizan-site.visaabache.workers.dev/api/ocr",
};
const MAX_FILE: u64 = 10 * 1024 * 1024;

#[derive(Serialize)]
pub struct ChosenFile {
    name: String,
    mime: &'static str,
    size: u64,
    data: String,
}

fn mime_of(name: &str) -> Option<&'static str> {
    let ext = name.rsplit('.').next()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "gif" => "image/gif",
        "tif" | "tiff" => "image/tiff",
        "pdf" => "application/pdf",
        _ => return None,
    })
}

/// Reads the chosen photo or PDF for the page (which shrinks large photos first).
#[tauri::command]
pub async fn ocr_read(path: String) -> Result<ChosenFile, UiError> {
    let p = std::path::Path::new(&path);
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mime = mime_of(&name).ok_or(ui("ocr_type"))?;
    let size = std::fs::metadata(p).map_err(|_| ui("file_unreadable"))?.len();
    if mime == "application/pdf" && size > MAX_FILE || size > 4 * MAX_FILE {
        return Err(ui("ocr_too_large"));
    }
    let bytes = std::fs::read(p).map_err(|_| ui("file_unreadable"))?;
    Ok(ChosenFile { name, mime, size, data: data_encoding::BASE64.encode(&bytes) })
}

/// Sends the file (after the user's consent) and returns its text, page by page,
/// paragraph by paragraph.
#[tauri::command]
pub async fn ocr_scan(state: State<'_, AppState>, name: String, mime: String, data: String) -> Result<Vec<Vec<String>>, UiError> {
    let license = with_session(&state, |s| s.license_text())?.ok_or(ui("ocr_license"))?;
    if data.len() as u64 > MAX_FILE * 4 / 3 + 16 {
        return Err(ui("ocr_too_large"));
    }
    let body = serde_json::json!({ "mime": mime, "data": data });
    let result = tauri::async_runtime::spawn_blocking(move || {
        ureq::AgentBuilder::new()
            .timeout_connect(std::time::Duration::from_secs(15))
            .timeout(std::time::Duration::from_secs(180))
            .build()
            .post(OCR_URL)
            .set("x-mizan-license", &license)
            .set("content-type", "application/json")
            .send_string(&body.to_string())
    })
    .await
    .map_err(|_| ui("internal"))?;
    let response = match result {
        Ok(r) => r,
        Err(ureq::Error::Status(403, _)) => return Err(ui("ocr_license")),
        Err(ureq::Error::Status(413, _)) => return Err(ui("ocr_too_large")),
        Err(ureq::Error::Status(415, _)) => return Err(ui("ocr_type")),
        Err(ureq::Error::Status(503, _)) => return Err(ui("ocr_not_configured")),
        Err(ureq::Error::Status(code, r)) => {
            // Show the server's reason (Google's message, or that the page is not the service).
            let body = r.into_string().unwrap_or_default();
            let reason = serde_json::from_str::<Value>(&body).ok()
                .map(|v| format!("{} {}", v.get("error").and_then(Value::as_str).unwrap_or(""), v.get("message").and_then(Value::as_str).unwrap_or("")))
                .unwrap_or_else(|| format!("HTTP {code} (not the OCR service)"));
            return Err(UiError { code: "ocr_failed", detail: Some(format!("{code}: {}", reason.trim())) });
        }
        Err(ureq::Error::Transport(_)) => return Err(ui("ocr_offline")),
    };
    let text = response.into_string().map_err(|_| ui("ocr_failed"))?;
    let value: Value = serde_json::from_str(&text)
        .map_err(|_| UiError { code: "ocr_failed", detail: Some("200: the address answered with a web page, not the OCR service".into()) })?;
    let pages: Vec<Vec<String>> = value.get("pages").and_then(Value::as_array).ok_or(ui("ocr_failed"))?
        .iter()
        .map(|p| p.as_array().map(|ps| ps.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default())
        .collect();
    let service = value.get("provider").and_then(Value::as_str).unwrap_or("google-vision").to_string();
    let detail = serde_json::json!({ "file": name, "pages": pages.len(), "service": service });
    with_session(&state, |s| s.audit("ocr.sent", Some(&detail)).map(|_| ()))?;
    Ok(pages)
}
