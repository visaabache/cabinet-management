// M10: backups (Settings card, reminder banner) and restore (from the unlock and setup
// screens). Backup files stay encrypted; restoring needs that backup's password.
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { asUiError, type UiError } from "../api";
import { useI18n } from "../App";
import type { Lang } from "../i18n";
import { AuthLayout } from "./Auth";

export interface BackupSettings { dir: string | null; keep: number; auto: boolean; last_at: number | null; last_file: string | null; due: boolean }
interface BackupInfo { path: string; file_name: string; bytes: number; created_at: number }
interface Manifest { created_at: number; db_id: string; device_name: string; firm_name: string; schema_version: number; db_len: number }

const STALE_MS = 3 * 86_400_000;

const words: Record<Lang, Record<string, string>> = {
  ar: {
    title: "النسخ الاحتياطية",
    intro: "نسخة مشفرة من كل الملفات تُحفظ يومياً في المجلد الذي تختارونه. اختاروا قرصاً خارجياً (USB) أو مجلداً متزامناً (OneDrive، Google Drive) حتى لا تضيع المعطيات إن تعطل الحاسوب.",
    folder: "مجلد النسخ", choose: "اختيار المجلد", none: "لم يُختر أي مجلد بعد", keep: "عدد النسخ المحفوظة",
    auto: "نسخة تلقائية كل يوم (عند فتح البرنامج أو قفله)", save: "حفظ", now: "نسخة احتياطية الآن", working: "جارٍ الحفظ…",
    last: "آخر نسخة: {d}", never: "لم تُنجز أي نسخة بعد.", done: "تم حفظ النسخة: {f}", saved: "تم الحفظ.",
    check: "التحقق من ملف نسخة", checked: "النسخة سليمة وتفتح بشكل صحيح ({d}، الحاسوب: {c}).",
    note: "النسخة مشفرة: لا تُفتح إلا بكلمة المرور التي كانت مستعملة عند إنجازها، أو بمفتاح الاسترجاع.",
    banner_none: "لم تُفعَّل النسخ الاحتياطية بعد. إن تعطل الحاسوب ستضيع كل المعطيات.",
    banner_old: "آخر نسخة احتياطية تعود إلى {d}. تحققوا من أن القرص الخارجي موصول.",
    banner_btn: "إعداد النسخ",
    restore: "استرجاع من نسخة احتياطية", restore_intro: "اختاروا ملف النسخة (ينتهي بـ .mizanbak) وأدخلوا كلمة المرور التي كانت مستعملة عند إنجازه. تُحفظ المعطيات الموجودة حالياً جانباً ولا تُحذف.",
    file: "ملف النسخة", choose_file: "اختيار الملف", info: "{f} — الحاسوب: {c} — بتاريخ {d}", password: "كلمة مرور هذه النسخة",
    do_restore: "استرجاع", restoring: "جارٍ الاسترجاع…", back: "رجوع",
    restored: "تم الاسترجاع. افتحوا البرنامج بكلمة مرور النسخة. إن نسيتموها استعملوا مفتاح الاسترجاع.",
    aside: "المعطيات السابقة محفوظة في: {p}", open_app: "متابعة",
    e_damaged: "ملف النسخة تالف أو غير مكتمل.", e_not_backup: "هذا الملف ليس نسخة احتياطية لميزان.",
    e_other: "هذه النسخة تخص قاعدة معطيات أخرى.", e_dir: "اختاروا مجلد النسخ أولاً.", e_dir_invalid: "مسار المجلد غير صحيح.",
  },
  fr: {
    title: "Sauvegardes",
    intro: "Une copie chiffrée de tous les dossiers est enregistrée chaque jour dans le dossier choisi. Choisissez un disque externe (USB) ou un dossier synchronisé (OneDrive, Google Drive) pour ne rien perdre si l'ordinateur tombe en panne.",
    folder: "Dossier des sauvegardes", choose: "Choisir le dossier", none: "Aucun dossier choisi", keep: "Nombre de sauvegardes conservées",
    auto: "Sauvegarde automatique chaque jour (à l'ouverture ou au verrouillage)", save: "Enregistrer", now: "Sauvegarder maintenant", working: "Sauvegarde…",
    last: "Dernière sauvegarde : {d}", never: "Aucune sauvegarde pour l'instant.", done: "Sauvegarde enregistrée : {f}", saved: "Enregistré.",
    check: "Vérifier un fichier de sauvegarde", checked: "Sauvegarde intacte, elle s'ouvre correctement ({d}, ordinateur : {c}).",
    note: "La sauvegarde est chiffrée : elle ne s'ouvre qu'avec le mot de passe en vigueur lors de sa création, ou avec la clé de récupération.",
    banner_none: "Les sauvegardes ne sont pas activées. Si l'ordinateur tombe en panne, toutes les données seront perdues.",
    banner_old: "Dernière sauvegarde le {d}. Vérifiez que le disque externe est branché.",
    banner_btn: "Configurer",
    restore: "Restaurer une sauvegarde", restore_intro: "Choisissez le fichier (.mizanbak) et saisissez le mot de passe en vigueur lors de la sauvegarde. Les données actuelles sont mises de côté, jamais supprimées.",
    file: "Fichier de sauvegarde", choose_file: "Choisir le fichier", info: "{f} — ordinateur : {c} — du {d}", password: "Mot de passe de cette sauvegarde",
    do_restore: "Restaurer", restoring: "Restauration…", back: "Retour",
    restored: "Restauration terminée. Ouvrez le logiciel avec le mot de passe de la sauvegarde ; en cas d'oubli, utilisez la clé de récupération.",
    aside: "Les données précédentes sont conservées dans : {p}", open_app: "Continuer",
    e_damaged: "Le fichier de sauvegarde est endommagé ou incomplet.", e_not_backup: "Ce fichier n'est pas une sauvegarde Mizan.",
    e_other: "Cette sauvegarde appartient à une autre base de données.", e_dir: "Choisissez d'abord le dossier des sauvegardes.", e_dir_invalid: "Chemin de dossier invalide.",
  },
};

const fill = (s: string, v: Record<string, string>) => s.replace(/\{(\w+)\}/g, (_, k) => v[k] ?? "");
const when = (ms: number, lang: Lang) => new Date(ms).toLocaleString(lang === "ar" ? "ar-MA" : "fr-MA", { dateStyle: "medium", timeStyle: "short" });

function useBackupError() {
  const { lang, errorText } = useI18n();
  const w = words[lang];
  return (err: unknown) => {
    const e: UiError = asUiError(err);
    const known: Record<string, string> = {
      "backup:damaged": w.e_damaged, "backup:not_backup": w.e_not_backup, "backup:other_database": w.e_other,
      "backup_dir:required": w.e_dir, "backup_dir:invalid": w.e_dir_invalid,
    };
    return (e.detail && known[e.detail]) || errorText(e);
  };
}

export function useBackupSettings() {
  const [settings, setSettings] = useState<BackupSettings | null>(null);
  const reload = useCallback(() => { invoke<BackupSettings>("backup_settings").then(setSettings).catch(() => {}); }, []);
  useEffect(reload, [reload]);
  return [settings, reload, setSettings] as const;
}

/** Runs a due automatic backup now and then every hour while the app is open. */
export function useAutoBackup(onDone: () => void) {
  useEffect(() => {
    const run = () => invoke<BackupInfo | null>("auto_backup").then((b) => { if (b) onDone(); }).catch(() => {});
    run();
    const timer = window.setInterval(run, 3_600_000);
    return () => window.clearInterval(timer);
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
}

export function BackupBanner({ settings, onOpen }: { settings: BackupSettings | null; onOpen: () => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  if (!settings) return null;
  const stale = settings.dir && settings.auto && (settings.last_at === null || Date.now() - settings.last_at > STALE_MS);
  if (settings.dir && !stale) return null;
  const text = !settings.dir ? w.banner_none : settings.last_at ? fill(w.banner_old, { d: when(settings.last_at, lang) }) : w.banner_none;
  return (
    <div role="status" className="notice border-oxblood/20 bg-oxblood-soft text-oxblood">
      <svg viewBox="0 0 24 24" className="h-[18px] w-[18px] flex-none" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"><path d="M12 3l9 16H3z" /><path d="M12 10v4M12 17v.5" /></svg>
      <span className="flex-1">{text}</span>
      <button type="button" className="btn-outline h-8 text-sm" onClick={onOpen}>{w.banner_btn}</button>
    </div>
  );
}

export function BackupCard({ onChange }: { onChange: () => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  const errorOf = useBackupError();
  const [settings, reload] = useBackupSettings();
  const [dir, setDir] = useState("");
  const [keep, setKeep] = useState(14);
  const [auto, setAuto] = useState(true);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  useEffect(() => { if (settings) { setDir(settings.dir ?? ""); setKeep(settings.keep); setAuto(settings.auto); } }, [settings]);

  const after = () => { reload(); onChange(); };
  async function chooseDir() {
    const picked = await open({ directory: true, multiple: false });
    if (typeof picked === "string") setDir(picked);
  }
  async function save(e: FormEvent) {
    e.preventDefault();
    setMsg(null);
    try { await invoke("set_backup_settings", { dir: dir || null, keep, auto }); setMsg({ ok: true, text: w.saved }); after(); }
    catch (err) { setMsg({ ok: false, text: errorOf(err) }); }
  }
  async function backupNow() {
    setBusy(true); setMsg(null);
    try {
      if (settings?.dir !== (dir || null)) await invoke("set_backup_settings", { dir: dir || null, keep, auto });
      const b = await invoke<BackupInfo>("backup_now", { dest: null });
      setMsg({ ok: true, text: fill(w.done, { f: b.file_name }) }); after();
    } catch (err) { setMsg({ ok: false, text: errorOf(err) }); }
    setBusy(false);
  }
  async function check() {
    const picked = await open({ multiple: false, directory: false, filters: [{ name: "Mizan", extensions: ["mizanbak"] }] });
    if (typeof picked !== "string") return;
    setBusy(true); setMsg(null);
    try {
      const m = await invoke<Manifest>("verify_backup", { path: picked });
      setMsg({ ok: true, text: fill(w.checked, { d: when(m.created_at, lang), c: m.device_name }) });
    } catch (err) { setMsg({ ok: false, text: errorOf(err) }); }
    setBusy(false);
  }

  return (
    <section className="card lg:col-span-2" id="backup-card">
      <h2 className="sheet-title mb-1">{w.title}</h2>
      <p className="mb-5 text-sm text-muted">{w.intro}</p>
      <form onSubmit={save}>
        <span className="label">{w.folder}</span>
        <div className="mb-4 flex gap-2">
          <div className="field flex-1 truncate leading-[40px] text-ink-soft" dir="ltr" title={dir}>{dir || <span className="text-[#a49d8f]">{w.none}</span>}</div>
          <button type="button" className="btn-outline" onClick={chooseDir}>{w.choose}</button>
        </div>
        <div className="mb-4 grid gap-4 sm:grid-cols-[180px_1fr] sm:items-end">
          <div>
            <label className="label" htmlFor="bk-keep">{w.keep}</label>
            <input id="bk-keep" type="number" min={1} max={365} className="field" value={keep} onChange={(e) => setKeep(Number(e.target.value))} />
          </div>
          <label className="flex h-[42px] items-center gap-2">
            <input type="checkbox" className="h-4 w-4 accent-brass" checked={auto} onChange={(e) => setAuto(e.target.checked)} />{w.auto}
          </label>
        </div>
        <p className="mb-4 text-sm text-ink-soft">{settings?.last_at ? fill(w.last, { d: when(settings.last_at, lang) }) : w.never}</p>
        {msg && <p className={`mb-4 rounded-md px-3 py-2 text-sm break-all ${msg.ok ? "bg-olive-soft text-olive" : "error"}`} role="status">{msg.text}</p>}
        <div className="flex flex-wrap gap-2">
          <button className="btn-outline">{w.save}</button>
          <button type="button" className="btn-dark" onClick={backupNow} disabled={busy || !dir}>{busy ? w.working : w.now}</button>
          <button type="button" className="btn-ghost" onClick={check} disabled={busy}>{w.check}</button>
        </div>
        <p className="hint mt-4">{w.note}</p>
      </form>
    </section>
  );
}

export function Restore({ onDone, onBack }: { onDone: () => void; onBack: () => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  const errorOf = useBackupError();
  const [path, setPath] = useState("");
  const [info, setInfo] = useState<Manifest | null>(null);
  const [pw, setPw] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [result, setResult] = useState<{ aside: string | null } | null>(null);

  async function chooseFile() {
    const picked = await open({ multiple: false, directory: false, filters: [{ name: "Mizan", extensions: ["mizanbak"] }] });
    if (typeof picked !== "string") return;
    setPath(picked); setInfo(null); setError("");
    try { setInfo(await invoke<Manifest>("inspect_backup", { path: picked })); }
    catch (err) { setError(errorOf(err)); }
  }
  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true); setError("");
    try { setResult({ aside: await invoke<string | null>("restore_backup", { path, password: pw }) }); }
    catch (err) { setError(errorOf(err)); setPw(""); }
    setBusy(false);
  }

  if (result) {
    return (
      <AuthLayout title={w.restore} intro={w.restored}>
        {result.aside && <p className="mb-4 rounded-md bg-paper px-3 py-2 text-sm break-all" dir="auto">{fill(w.aside, { p: result.aside })}</p>}
        <button type="button" className="btn-dark w-full" onClick={onDone}>{w.open_app}</button>
      </AuthLayout>
    );
  }
  return (
    <AuthLayout title={w.restore} intro={w.restore_intro}>
      <form onSubmit={submit}>
        <span className="label">{w.file}</span>
        <div className="mb-2 flex gap-2">
          <div className="field flex-1 truncate leading-[40px]" dir="ltr" title={path}>{path.split(/[\\/]/).pop() || "—"}</div>
          <button type="button" className="btn-outline" onClick={chooseFile}>{w.choose_file}</button>
        </div>
        {info && <p className="mb-4 rounded-md bg-olive-soft px-3 py-2 text-sm text-olive">{fill(w.info, { f: info.firm_name || "—", c: info.device_name, d: when(info.created_at, lang) })}</p>}
        <label className="label mt-2" htmlFor="rs-pw">{w.password}</label>
        <input id="rs-pw" type="password" className="field mb-4" value={pw} onChange={(e) => setPw(e.target.value)} autoComplete="off" />
        {error && <p className="error mb-4" role="alert">{error}</p>}
        <button className="btn-dark w-full" disabled={busy || !info || !pw}>{busy ? w.restoring : w.do_restore}</button>
        <button type="button" className="btn-ghost mt-2 w-full text-sm text-ink-soft" onClick={onBack}>{w.back}</button>
      </form>
    </AuthLayout>
  );
}

export const restoreLabel = (lang: Lang) => words[lang].restore;
