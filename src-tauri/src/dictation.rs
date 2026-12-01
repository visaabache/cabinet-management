//! Dictation: speech to text on the computer itself (whisper.cpp), in Arabic or French.
//!
//! The model is downloaded once from Mizan's public releases, checked against its
//! SHA-256, and kept in the app's data folder. After that dictation works without
//! Internet; the audio never leaves the computer and is never written to disk.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::{ui, UiError};

/// The two models offered: precise (default) and fast, for slower computers.
pub struct ModelInfo {
    pub id: &'static str,
    file: &'static str,
    sha256: &'static str,
    size_mb: u32,
}

pub const MODELS: &[ModelInfo] = &[
    ModelInfo { id: "precise", file: "ggml-large-v3-turbo-q5_0.bin", sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2", size_mb: 547 },
    ModelInfo { id: "fast", file: "ggml-small-q5_1.bin", sha256: "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb", size_mb: 181 },
];
const RELEASE: &str = "https://github.com/visaabache/mizan-releases/releases/download/models-1/";

fn model(id: &str) -> Result<&'static ModelInfo, UiError> {
    MODELS.iter().find(|m| m.id == id).ok_or(ui("internal"))
}

#[derive(Default)]
pub struct Dictation {
    live: Mutex<Live>,
    /// The loaded model and its id.
    model: Mutex<Option<(&'static str, Arc<WhisperContext>)>>,
    downloading: Mutex<Option<&'static str>>,
    cancel: AtomicBool,
    done: AtomicU64,
    total: AtomicU64,
}

#[derive(Serialize)]
pub struct ModelState {
    id: &'static str,
    present: bool,
    size_mb: u32,
}

#[derive(Serialize)]
pub struct DictationStatus {
    /// "missing" (no model yet), "downloading" or "ready".
    state: &'static str,
    /// False when the processor lacks AVX2 (dictation would crash there).
    supported: bool,
    /// The model dictation uses (when present).
    selected: &'static str,
    downloading: Option<&'static str>,
    models: Vec<ModelState>,
    /// Processor threads: with four or fewer the fast model is recommended.
    threads: usize,
    done: u64,
    total: u64,
}

fn models_dir(app: &AppHandle) -> Result<PathBuf, UiError> {
    app.path().app_data_dir().map(|d| d.join("models")).map_err(|_| ui("internal"))
}

fn cpu_supported() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma") && std::arch::is_x86_feature_detected!("f16c")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        true
    }
}

/// The chosen model: the one named in `selected.txt` if present, otherwise the
/// precise one if present, otherwise the fast one.
fn selected(dir: &Path) -> &'static ModelInfo {
    let present = |m: &ModelInfo| dir.join(m.file).is_file();
    let chosen = std::fs::read_to_string(dir.join("selected.txt")).unwrap_or_default();
    MODELS.iter().find(|m| m.id == chosen.trim() && present(m))
        .or_else(|| MODELS.iter().find(|m| present(m)))
        .unwrap_or(&MODELS[0])
}

#[tauri::command]
pub fn dictation_status(app: AppHandle, state: State<Dictation>) -> Result<DictationStatus, UiError> {
    let dir = models_dir(&app)?;
    let downloading = *state.downloading.lock().map_err(|_| ui("internal"))?;
    let models: Vec<ModelState> = MODELS.iter().map(|m| ModelState { id: m.id, present: dir.join(m.file).is_file(), size_mb: m.size_mb }).collect();
    let any = models.iter().any(|m| m.present);
    Ok(DictationStatus {
        state: if downloading.is_some() { "downloading" } else if any { "ready" } else { "missing" },
        supported: cpu_supported(),
        selected: selected(&dir).id,
        downloading,
        models,
        threads: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4),
        done: state.done.load(Ordering::SeqCst),
        total: state.total.load(Ordering::SeqCst),
    })
}

/// Makes `id` the model dictation uses (it must be downloaded).
#[tauri::command]
pub fn dictation_select(app: AppHandle, state: State<Dictation>, id: String) -> Result<(), UiError> {
    let m = model(&id)?;
    let dir = models_dir(&app)?;
    if !dir.join(m.file).is_file() {
        return Err(ui("model_missing"));
    }
    std::fs::write(dir.join("selected.txt"), m.id).map_err(|_| ui("internal"))?;
    *state.model.lock().map_err(|_| ui("internal"))? = None;
    Ok(())
}

/// Downloads a model, reporting progress as `dictation-progress` events, and selects
/// it. The file only takes its final name once its SHA-256 matches.
#[tauri::command]
pub async fn dictation_download(app: AppHandle, id: Option<String>) -> Result<(), UiError> {
    let m = model(id.as_deref().unwrap_or("precise"))?;
    let state = app.state::<Dictation>();
    {
        let mut busy = state.downloading.lock().map_err(|_| ui("internal"))?;
        if busy.is_some() {
            return Ok(());
        }
        *busy = Some(m.id);
    }
    state.cancel.store(false, Ordering::SeqCst);
    state.done.store(0, Ordering::SeqCst);
    let dir = models_dir(&app)?;
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || download(&handle, &dir, m))
        .await
        .map_err(|_| ui("model_download_failed"))
        .and_then(|r| r);
    *state.downloading.lock().map_err(|_| ui("internal"))? = None;
    result?;
    dictation_select(app.clone(), app.state::<Dictation>(), m.id.to_string())
}

#[tauri::command]
pub fn dictation_cancel(state: State<Dictation>) {
    state.cancel.store(true, Ordering::SeqCst);
}

fn download(app: &AppHandle, dir: &Path, m: &ModelInfo) -> Result<(), UiError> {
    let state = app.state::<Dictation>();
    std::fs::create_dir_all(dir).map_err(|_| ui("model_download_failed"))?;
    let part = dir.join(format!("{}.part", m.file));
    let response = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(20))
        .timeout_read(std::time::Duration::from_secs(60))
        .build()
        .get(&format!("{RELEASE}{}", m.file))
        .call()
        .map_err(|_| ui("model_download_failed"))?;
    let total: u64 = response.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    state.total.store(total, Ordering::SeqCst);
    let mut reader = response.into_reader();
    let mut file = std::fs::File::create(&part).map_err(|_| ui("model_download_failed"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let (mut done, mut last_event) = (0u64, 0u64);
    loop {
        if state.cancel.load(Ordering::SeqCst) {
            drop(file);
            let _ = std::fs::remove_file(&part);
            return Err(ui("model_download_cancelled"));
        }
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => {
                drop(file);
                let _ = std::fs::remove_file(&part);
                return Err(ui("model_download_failed"));
            }
        };
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|_| ui("model_download_failed"))?;
        done += n as u64;
        state.done.store(done, Ordering::SeqCst);
        if done - last_event >= 2 << 20 {
            last_event = done;
            let _ = app.emit("dictation-progress", (done, total));
        }
    }
    file.sync_all().map_err(|_| ui("model_download_failed"))?;
    drop(file);
    if hex(&hasher.finalize()) != m.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(ui("model_damaged"));
    }
    std::fs::rename(&part, dir.join(m.file)).map_err(|_| ui("model_download_failed"))?;
    let _ = app.emit("dictation-progress", (total, total));
    Ok(())
}

/// Appends one line to `models/dictation.log` (timings and errors only, never audio or
/// text), so a problem on a lawyer's computer can be diagnosed from a screenshot.
fn trace(app: &AppHandle, msg: &str) {
    let Ok(dir) = models_dir(app) else { return };
    let path = dir.join("dictation.log");
    if std::fs::metadata(&path).map(|m| m.len() > 200_000).unwrap_or(false) {
        let _ = std::fs::remove_file(&path);
    }
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{secs} {msg}");
    }
}

/// The end of the diagnostic log, shown on request.
#[tauri::command]
pub fn dictation_log(app: AppHandle) -> String {
    let text = models_dir(&app).ok().and_then(|d| std::fs::read_to_string(d.join("dictation.log")).ok()).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0);
    format!("threads={threads} avx2={}\n{}", cpu_supported(), lines[lines.len().saturating_sub(40)..].join("\n"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn load(app: &AppHandle, state: &Dictation) -> Result<Arc<WhisperContext>, UiError> {
    if !cpu_supported() {
        return Err(ui("dictation_cpu"));
    }
    let dir = models_dir(app)?;
    let m = selected(&dir);
    let mut slot = state.model.lock().map_err(|_| ui("internal"))?;
    if let Some((id, ctx)) = slot.as_ref() {
        if *id == m.id {
            return Ok(ctx.clone());
        }
    }
    let path = dir.join(m.file);
    if !path.is_file() {
        return Err(ui("model_missing"));
    }
    *slot = None;
    whisper_rs::install_logging_hooks();
    trace(app, &format!("load {} start", m.id));
    let started = std::time::Instant::now();
    let mut ctx_params = WhisperContextParameters::default();
    ctx_params.flash_attn(true);
    let ctx = WhisperContext::new_with_params(&path, ctx_params).map_err(|e| {
        trace(app, &format!("load {} failed: {e}", m.id));
        ui("model_damaged")
    })?;
    trace(app, &format!("load {} done in {} ms", m.id, started.elapsed().as_millis()));
    let ctx = Arc::new(ctx);
    *slot = Some((m.id, ctx.clone()));
    Ok(ctx)
}

/// Loads the model ahead of the first sentence (it takes a few seconds).
#[tauri::command]
pub async fn dictation_prepare(app: AppHandle) -> Result<(), UiError> {
    tauri::async_runtime::spawn_blocking(move || load(&app, &app.state::<Dictation>()).map(|_| ()))
        .await
        .map_err(|_| ui("internal"))?
}

/// A short prompt in the right register, so the model writes formal Arabic (or French)
/// with punctuation, as in a pleading.
fn prompt(lang: &str) -> &'static str {
    if lang == "fr" {
        "Monsieur le Président, le requérant a l'honneur de vous exposer ce qui suit : en fait, en droit, par ces motifs."
    } else {
        "السيد الرئيس المحترم، يتشرف العارض بأن يعرض على سيادتكم ما يلي: في الوقائع، في القانون، لهذه الأسباب."
    }
}

/// The text of one sentence, with how long it was and how long it took (shown to the
/// user, so a slow computer is visible rather than looking stuck).
#[derive(Clone, Serialize)]
pub struct Transcript {
    text: String,
    audio_ms: u64,
    took_ms: u64,
}

// ------------------------------------------------------------- live dictation
//
// The microphone is read by Mizan itself (WASAPI on Windows, through cpal), not by the
// web page: the page only receives events with the finished text. One audio thread
// turns the device's sound into 16 kHz mono, finds sentences at pauses and queues
// them; one long-lived worker thread transcribes them in order.

const FRAME: usize = 1024; // 64 ms at 16 kHz
const PRE_ROLL: usize = 5;
const END_SILENCE: usize = 12; // ~770 ms
const MIN_SPEECH: usize = 6;
const MAX_FRAMES: usize = 14 * 16_000 / FRAME;

struct Job {
    samples: Vec<f32>,
    lang: String,
}

#[derive(Default)]
pub struct Live {
    stop: Option<Arc<AtomicBool>>,
    jobs: Option<std::sync::mpsc::Sender<Job>>,
    pending: Arc<std::sync::atomic::AtomicUsize>,
}

#[derive(Clone, Serialize)]
struct Work {
    pending: usize,
    working: bool,
}

/// Starts the worker thread once; it keeps the model and transcribes queued sentences.
fn worker(app: &AppHandle, live: &mut Live) -> std::sync::mpsc::Sender<Job> {
    if let Some(tx) = &live.jobs {
        return tx.clone();
    }
    let (tx, rx) = std::sync::mpsc::channel::<Job>();
    let pending = live.pending.clone();
    let app = app.clone();
    std::thread::Builder::new().name("mizan-dictation".into()).stack_size(8 << 20).spawn(move || {
        for job in rx {
            let left = pending.load(Ordering::SeqCst);
            let _ = app.emit("dictation-work", Work { pending: left, working: true });
            let audio_ms = (job.samples.len() / 16) as u64;
            trace(&app, &format!("sentence: {audio_ms} ms of audio, {left} queued"));
            let result = load(&app, &app.state::<Dictation>()).and_then(|ctx| {
                let started = std::time::Instant::now();
                let text = transcribe(&ctx, &job.samples, &job.lang)?;
                Ok(Transcript { text, audio_ms, took_ms: started.elapsed().as_millis() as u64 })
            });
            let left = pending.fetch_sub(1, Ordering::SeqCst).saturating_sub(1);
            match result {
                Ok(t) => {
                    trace(&app, &format!("done in {} ms, {} chars", t.took_ms, t.text.chars().count()));
                    let _ = app.emit("dictation-text", t);
                }
                Err(e) => {
                    trace(&app, &format!("failed: {}", e.code));
                    let _ = app.emit("dictation-error", e);
                }
            }
            let _ = app.emit("dictation-work", Work { pending: left, working: false });
        }
    }).expect("dictation worker thread");
    live.jobs = Some(tx.clone());
    tx
}

/// Turns any sample rate into 16 kHz by averaging (enough for speech).
struct Downsample {
    step: f64,
    pos: f64,
    acc: f32,
    n: u32,
}

impl Downsample {
    fn new(rate: u32) -> Self {
        Downsample { step: rate as f64 / 16_000.0, pos: 0.0, acc: 0.0, n: 0 }
    }
    fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        for &x in input {
            self.acc += x;
            self.n += 1;
            self.pos += 1.0;
            if self.pos >= self.step {
                out.push(self.acc / self.n as f32);
                self.acc = 0.0;
                self.n = 0;
                self.pos -= self.step;
            }
        }
    }
}

/// Sentence detection: the noise floor follows the quietest frames (falls at once,
/// rises slowly); speech starts well above it and ends when the level falls back.
struct Vad {
    floor: f32,
    before: std::collections::VecDeque<Vec<f32>>,
    speech: Option<Vec<Vec<f32>>>,
    voiced: usize,
    quiet: usize,
}

impl Vad {
    fn new() -> Self {
        Vad { floor: 0.01, before: Default::default(), speech: None, voiced: 0, quiet: 0 }
    }
    /// Takes one frame; returns a finished sentence, if any, and the frame's level.
    fn push(&mut self, frame: Vec<f32>) -> (Option<Vec<f32>>, f32) {
        let rms = (frame.iter().map(|x| x * x).sum::<f32>() / frame.len() as f32).sqrt();
        self.floor = if rms < self.floor { rms } else { self.floor * 1.004 }.max(0.0008);
        let starts = rms > (self.floor * 3.2).max(0.01);
        let keeps = rms > (self.floor * 2.0).max(0.006);
        match &mut self.speech {
            None => {
                self.before.push_back(frame);
                if self.before.len() > PRE_ROLL {
                    self.before.pop_front();
                }
                if starts {
                    self.speech = Some(self.before.drain(..).collect());
                    self.voiced = 1;
                    self.quiet = 0;
                }
                (None, rms)
            }
            Some(frames) => {
                frames.push(frame);
                if keeps { self.voiced += 1; self.quiet = 0; } else { self.quiet += 1; }
                if self.quiet >= END_SILENCE || frames.len() >= MAX_FRAMES {
                    (self.finish(), rms)
                } else {
                    (None, rms)
                }
            }
        }
    }
    fn finish(&mut self) -> Option<Vec<f32>> {
        let frames = self.speech.take()?;
        let voiced = std::mem::take(&mut self.voiced);
        self.quiet = 0;
        (voiced >= MIN_SPEECH).then(|| frames.concat())
    }
}

/// Starts listening to the default microphone; sentences are written as
/// `dictation-text` events, the level as `dictation-level`, problems as `dictation-error`.
#[tauri::command]
pub fn dictation_start(app: AppHandle, state: State<Dictation>, lang: String) -> Result<(), UiError> {
    if !cpu_supported() {
        return Err(ui("dictation_cpu"));
    }
    let dir = models_dir(&app)?;
    if !dir.join(selected(&dir).file).is_file() {
        return Err(ui("model_missing"));
    }
    let mut live = state.live.lock().map_err(|_| ui("internal"))?;
    if live.stop.is_some() {
        return Ok(());
    }
    let jobs = worker(&app, &mut live);
    let pending = live.pending.clone();
    let stop = Arc::new(AtomicBool::new(false));
    live.stop = Some(stop.clone());
    drop(live);
    // Load the model now, while the lawyer starts speaking.
    let warm = app.clone();
    std::thread::spawn(move || { let _ = load(&warm, &warm.state::<Dictation>()); });
    let app2 = app.clone();
    std::thread::Builder::new().name("mizan-microphone".into()).spawn(move || {
        if let Err(e) = listen(&app2, &stop, &jobs, &pending, &lang) {
            trace(&app2, &format!("microphone: {}", e.detail.as_deref().unwrap_or(e.code)));
            let _ = app2.emit("dictation-error", e);
        }
        if let Ok(mut live) = app2.state::<Dictation>().live.lock() {
            live.stop = None;
        }
        let _ = app2.emit("dictation-stopped", ());
    }).map_err(|_| ui("internal"))?;
    Ok(())
}

#[tauri::command]
pub fn dictation_stop(state: State<Dictation>) -> Result<(), UiError> {
    if let Some(stop) = state.live.lock().map_err(|_| ui("internal"))?.stop.as_ref() {
        stop.store(true, Ordering::SeqCst);
    }
    Ok(())
}

fn mic_error(detail: impl std::fmt::Display) -> UiError {
    UiError { code: "microphone", detail: Some(detail.to_string()) }
}

fn listen(app: &AppHandle, stop: &AtomicBool, jobs: &std::sync::mpsc::Sender<Job>, pending: &std::sync::atomic::AtomicUsize, lang: &str) -> Result<(), UiError> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let device = cpal::default_host().default_input_device().ok_or_else(|| mic_error("no input device"))?;
    let config = device.default_input_config().map_err(mic_error)?;
    let channels = config.channels().max(1) as usize;
    let rate = config.sample_rate();
    trace(app, &format!("microphone {:?}: {rate} Hz, {channels} ch, {:?}", device.description().map(|d| d.to_string()).unwrap_or_default(), config.sample_format()));
    let (tx, rx) = std::sync::mpsc::channel::<Vec<f32>>();
    fn mono<T: Copy>(data: &[T], channels: usize, f: impl Fn(T) -> f32) -> Vec<f32> {
        data.chunks(channels).map(|c| c.iter().map(|&x| f(x)).sum::<f32>() / c.len() as f32).collect()
    }
    let err_app = app.clone();
    let on_err = move |e: cpal::Error| trace(&err_app, &format!("stream error: {e}"));
    let stream_config: cpal::StreamConfig = config.clone().into();
    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => { let tx = tx.clone(); device.build_input_stream(stream_config, move |d: &[f32], _: &_| { let _ = tx.send(mono(d, channels, |x| x)); }, on_err, None) }
        cpal::SampleFormat::I16 => { let tx = tx.clone(); device.build_input_stream(stream_config, move |d: &[i16], _: &_| { let _ = tx.send(mono(d, channels, |x| x as f32 / 32768.0)); }, on_err, None) }
        cpal::SampleFormat::I32 => { let tx = tx.clone(); device.build_input_stream(stream_config, move |d: &[i32], _: &_| { let _ = tx.send(mono(d, channels, |x| x as f32 / 2_147_483_648.0)); }, on_err, None) }
        cpal::SampleFormat::U16 => { let tx = tx.clone(); device.build_input_stream(stream_config, move |d: &[u16], _: &_| { let _ = tx.send(mono(d, channels, |x| (x as f32 - 32768.0) / 32768.0)); }, on_err, None) }
        other => return Err(mic_error(format!("sample format {other:?}"))),
    }
    .map_err(mic_error)?;
    stream.play().map_err(mic_error)?;
    let _ = app.emit("dictation-listening", ());
    let mut down = Downsample::new(rate);
    let mut vad = Vad::new();
    let mut buf: Vec<f32> = Vec::new();
    let mut frames = 0usize;
    let send = |samples: Vec<f32>| {
        pending.fetch_add(1, Ordering::SeqCst);
        let _ = jobs.send(Job { samples, lang: lang.to_string() });
    };
    while !stop.load(Ordering::SeqCst) {
        let Ok(chunk) = rx.recv_timeout(std::time::Duration::from_millis(200)) else { continue };
        down.push(&chunk, &mut buf);
        while buf.len() >= FRAME {
            let frame: Vec<f32> = buf.drain(..FRAME).collect();
            let (sentence, level) = vad.push(frame);
            frames += 1;
            if frames % 3 == 0 {
                let _ = app.emit("dictation-level", (level * 12.0).min(1.0));
            }
            if let Some(samples) = sentence {
                send(samples);
            }
        }
    }
    drop(stream);
    if let Some(samples) = vad.finish() {
        send(samples);
    }
    Ok(())
}

fn transcribe(ctx: &WhisperContext, samples: &[f32], lang: &str) -> Result<String, UiError> {
    let mut st = ctx.create_state().map_err(|_| ui("internal"))?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    let lang = if lang == "fr" { "fr" } else { "ar" };
    params.set_language(Some(lang));
    params.set_initial_prompt(prompt(lang));
    params.set_n_threads(std::thread::available_parallelism().map(|n| n.get().clamp(1, 8) as i32).unwrap_or(4));
    params.set_no_context(true);
    // The encoder normally reads a full 30 s window; a short sentence only needs its own
    // length (50 frames per second, plus a margin), which makes dictation several times faster.
    let seconds = samples.len() as f32 / 16_000.0;
    params.set_audio_ctx(((seconds * 50.0) as i32 + 64).clamp(256, 1500));
    // One pass only: no retries at higher temperatures (they can multiply the time by
    // six on a noisy sentence), no timestamps, and a cap on the words a sentence may
    // produce so a misheard noise cannot loop.
    params.set_temperature(0.0);
    params.set_temperature_inc(0.0);
    params.set_no_timestamps(true);
    params.set_single_segment(true);
    params.set_max_tokens(((seconds * 9.0) as i32 + 24).min(220));
    params.set_suppress_blank(true);
    params.set_suppress_nst(true);
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    st.full(params, samples).map_err(|_| ui("internal"))?;
    let text: Vec<String> = st.as_iter().filter_map(|s| s.to_str_lossy().ok().map(|t| t.trim().to_string())).filter(|t| !t.is_empty()).collect();
    Ok(without_prompt(&clean(&text.join(" ")), prompt(lang)))
}

/// When the speech is unclear, the model may repeat the style prompt instead; those
/// clauses are removed when two or more of them come back word for word.
fn without_prompt(text: &str, prompt: &str) -> String {
    let clauses: Vec<&str> = prompt.split(['،', ',', ':', '.']).map(str::trim).filter(|c| c.chars().count() > 4).collect();
    if clauses.iter().filter(|c| text.contains(*c)).count() < 2 {
        return text.to_string();
    }
    let mut out = text.to_string();
    for c in &clauses {
        out = out.replace(c, "");
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    out.trim_matches(|c: char| c == '،' || c == ',' || c == ':' || c == '.' || c.is_whitespace()).to_string()
}

/// Drops what the model writes for silence or noise (e.g. "[موسيقى]", "(rires)").
fn clean(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    let junk = ["شكرا للمشاهدة", "اشتركوا في القناة", "Sous-titrage", "Merci d'avoir regardé"];
    if junk.iter().any(|j| out.contains(j)) && out.chars().count() < 40 {
        return String::new();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::clean;

    /// MIZAN_MODEL=model.bin MIZAN_WAV=speech.wav (16 kHz mono s16) MIZAN_LANG=ar
    /// cargo test -p cabinet-app --release -- --ignored transcribes_a_file --nocapture
    #[test]
    #[ignore]
    fn transcribes_a_file() {
        let (Ok(model), Ok(wav)) = (std::env::var("MIZAN_MODEL"), std::env::var("MIZAN_WAV")) else { return };
        let bytes = std::fs::read(wav).unwrap();
        let samples: Vec<f32> = bytes[44..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
        let mut p = whisper_rs::WhisperContextParameters::default();
        p.flash_attn(std::env::var("MIZAN_FLASH").map(|v| v != "0").unwrap_or(true));
        let t = std::time::Instant::now();
        let ctx = whisper_rs::WhisperContext::new_with_params(&model, p).unwrap();
        println!("model loaded in {:.1}s", t.elapsed().as_secs_f32());
        let lang = std::env::var("MIZAN_LANG").unwrap_or_default();
        // As in the app: on another thread than the one that loaded the model.
        let t = std::time::Instant::now();
        let text = std::thread::spawn(move || super::transcribe(&ctx, &samples, &lang).map(|t| (t, samples.len()))).join().unwrap().unwrap();
        println!("{:.1}s audio in {:.1}s: {}", text.1 as f32 / 16000.0, t.elapsed().as_secs_f32(), text.0);
    }

    /// 48 kHz audio in, sentences out: the same path as the microphone, minus the device.
    fn sentences(samples_48k: &[f32]) -> Vec<Vec<f32>> {
        let mut down = super::Downsample::new(48_000);
        let mut vad = super::Vad::new();
        let mut buf = Vec::new();
        let mut out = Vec::new();
        for chunk in samples_48k.chunks(480) {
            down.push(chunk, &mut buf);
            while buf.len() >= super::FRAME {
                let frame: Vec<f32> = buf.drain(..super::FRAME).collect();
                if let (Some(s), _) = vad.push(frame) { out.push(s); }
            }
        }
        out.extend(vad.finish());
        out
    }

    #[test]
    fn speech_is_cut_into_sentences_at_pauses() {
        // Two bursts of "speech" (a tone with noise) separated by silence, over room noise.
        let mut x: Vec<f32> = Vec::new();
        let noise = |i: usize| ((i * 7919 % 1000) as f32 / 1000.0 - 0.5) * 0.004;
        let tone = |i: usize| (i as f32 * 0.05).sin() * 0.2;
        for i in 0..48_000 { x.push(noise(i)); }                 // 1 s quiet
        for i in 0..96_000 { x.push(tone(i) + noise(i)); }       // 2 s speech
        for i in 0..72_000 { x.push(noise(i)); }                 // 1.5 s pause
        for i in 0..48_000 { x.push(tone(i) + noise(i)); }       // 1 s speech
        for i in 0..48_000 { x.push(noise(i)); }                 // 1 s quiet
        let s = sentences(&x);
        assert_eq!(s.len(), 2, "two sentences");
        let secs: Vec<f32> = s.iter().map(|v| v.len() as f32 / 16_000.0).collect();
        assert!(secs[0] > 2.0 && secs[0] < 3.5 && secs[1] > 1.0 && secs[1] < 2.5, "{secs:?}");
        // Long speech without a pause is cut at the limit instead of growing forever.
        let long: Vec<f32> = (0..48_000 * 40).map(|i| tone(i) + noise(i)).collect();
        assert!(sentences(&long).iter().all(|v| v.len() <= super::MAX_FRAMES * super::FRAME));
    }

    /// MIZAN_WAV48=speech-48k.wav [MIZAN_MODEL=model.bin] cargo test -p cabinet-app --lib -- --ignored --nocapture
    #[test]
    #[ignore]
    fn a_recording_goes_through_the_live_path() {
        let Ok(wav) = std::env::var("MIZAN_WAV48") else { return };
        let bytes = std::fs::read(wav).unwrap();
        let x: Vec<f32> = bytes[44..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
        let s = sentences(&x);
        println!("{} sentences: {:?} s", s.len(), s.iter().map(|v| v.len() as f32 / 16_000.0).collect::<Vec<_>>());
        if let Ok(model) = std::env::var("MIZAN_MODEL") {
            let ctx = whisper_rs::WhisperContext::new_with_params(&model, Default::default()).unwrap();
            for (i, v) in s.iter().enumerate() {
                let lang = if i == 0 { "ar" } else { "fr" };
                println!("{i}: {}", super::transcribe(&ctx, v, lang).unwrap());
            }
        }
    }

    #[test]
    fn a_repeated_prompt_is_removed() {
        let p = super::prompt("ar");
        assert_eq!(super::without_prompt("السياد الرئيس المحترم، يتشرف العارض بأن يعرض على سيادتكم ما يلي، في الوقائع، في القانون، لهذه الأسباب.", p), "السياد الرئيس المحترم");
        assert_eq!(super::without_prompt("في الوقائع أبرم الطرفان عقداً", p), "في الوقائع أبرم الطرفان عقداً");
    }

    #[test]
    fn noise_markers_are_dropped() {
        assert_eq!(clean("[موسيقى] السيد الرئيس  المحترم"), "السيد الرئيس المحترم");
        assert_eq!(clean("(rires) Bonjour"), "Bonjour");
        assert_eq!(clean("شكرا للمشاهدة"), "");
    }
}
