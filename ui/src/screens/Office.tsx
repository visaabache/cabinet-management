// M9: the office network. One computer is the office server; the others join it with
// a pairing code. Sync runs every minute; conflicts wait here for a person.
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { asUiError, type UiError } from "../api";
import { useI18n } from "../App";
import { records, type Rec } from "../data";
import type { Lang } from "../i18n";
import { choiceLabel, fieldLabel } from "../labels";

interface Conflict { id: number; entity: string; entity_id: string; field: string; server_value: unknown; client_value: unknown; device_id: string; created_at: number }
interface Device { id: string; name: string; status: string; created_at: number; last_seen: number | null }
export interface OfficeStatus {
  mode: "solo" | "server" | "member"; running: boolean; port: number; addresses: string[]; link_hosts: string[];
  pending: number; last_sync_at: number | null; conflicts: Conflict[]; devices: Device[]; known_devices: { id: string; name: string }[]; seats: number | null;
}

const SYNC_EVERY_MS = 60_000;

const words: Record<Lang, Record<string, string>> = {
  ar: {
    title: "شبكة المكتب", intro: "اربطوا حواسيب المكتب ببعضها: يعمل كل محامٍ على حاسوبه، حتى بدون اتصال، وتتم مزامنة التعديلات تلقائياً كل دقيقة عبر حاسوب المكتب الرئيسي.",
    solo: "هذا الحاسوب يعمل وحده حالياً.", be_server: "جعل هذا الحاسوب خادم المكتب", be_server_hint: "اختاروا الحاسوب الذي يبقى مشغلاً أغلب اليوم. سيطلب Windows السماح للبرنامج بالشبكة: اختاروا «السماح» للشبكات الخاصة.",
    join: "الانضمام إلى خادم المكتب", join_hint: "الصقوا رمز الربط الذي ظهر في حاسوب المكتب (يبدأ بـ MZP1).", join_btn: "انضمام", joining: "جارٍ الربط…",
    server_on: "هذا الحاسوب هو خادم المكتب.", address: "العنوان", add_pc: "إضافة حاسوب", code_title: "رمز ربط حاسوب جديد",
    code_hint: "انسخوا هذا الرمز وأدخلوه في الحاسوب الجديد (الإعدادات > شبكة المكتب > الانضمام). صالح لحاسوب واحد ولمدة 24 ساعة.", copy: "نسخ", copied: "تم النسخ",
    pcs: "الحواسيب المرتبطة", seats: "{n} من {m} حاسوب حسب الاشتراك", last_seen: "آخر مزامنة: {d}", never: "لم يتزامن بعد", revoke: "إيقاف", revoked: "موقوف",
    revoke_confirm: "إيقاف هذا الحاسوب؟ لن يتمكن من المزامنة بعد الآن (مثلاً عند ضياعه أو سرقته).",
    member_on: "هذا الحاسوب مرتبط بخادم المكتب.", sync_now: "مزامنة الآن", syncing: "جارٍ المزامنة…",
    last_sync: "آخر مزامنة: {d}", pending: "{n} تعديل في انتظار الإرسال", synced: "تمت المزامنة.",
    conflicts: "تعارضات تحتاج قراراً", conflicts_intro: "عدّل حاسوبان نفس المعلومة بقيمتين مختلفتين. القيمة الحالية معروضة في كل الحواسيب؛ اختاروا القيمة الصحيحة.",
    current: "القيمة الحالية", other: "القيمة الأخرى (من {pc})", keep_current: "إبقاء الحالية", use_other: "اعتماد الأخرى", empty: "فارغ",
    st_ok: "متزامن", st_wait: "في انتظار المزامنة", st_off: "خادم المكتب غير متاح", st_conf: "{n} تعارض",
    e_unreachable: "لا يمكن الوصول إلى خادم المكتب. تأكدوا أن حاسوب المكتب مشغل وأن البرنامج مفتوح فيه، وأنكم على نفس الشبكة.",
    e_code: "رمز الربط غير صحيح.", e_used: "هذا الرمز استُعمل من حاسوب آخر. أنشئوا رمزاً جديداً.", e_expired: "انتهت صلاحية الرمز. أنشئوا رمزاً جديداً.",
    e_seats: "بلغتم عدد الحواسيب المسموح به في الاشتراك.", e_other: "هذا الحاسوب مرتبط بمكتب آخر.", e_revoked: "تم إيقاف هذا الحاسوب من طرف خادم المكتب.",
  },
  fr: {
    title: "Réseau du cabinet", intro: "Reliez les ordinateurs du cabinet : chaque avocat travaille sur son poste, même hors ligne, et les modifications se synchronisent toutes les minutes via l'ordinateur principal.",
    solo: "Cet ordinateur fonctionne seul pour l'instant.", be_server: "Faire de cet ordinateur le serveur du cabinet", be_server_hint: "Choisissez l'ordinateur allumé la plus grande partie de la journée. Windows demandera d'autoriser le logiciel sur le réseau : choisissez « Autoriser » pour les réseaux privés.",
    join: "Rejoindre le serveur du cabinet", join_hint: "Collez le code de jumelage affiché sur l'ordinateur du cabinet (il commence par MZP1).", join_btn: "Rejoindre", joining: "Connexion…",
    server_on: "Cet ordinateur est le serveur du cabinet.", address: "Adresse", add_pc: "Ajouter un ordinateur", code_title: "Code de jumelage d'un nouvel ordinateur",
    code_hint: "Copiez ce code et saisissez-le sur le nouvel ordinateur (Paramètres > Réseau du cabinet > Rejoindre). Valable pour un seul ordinateur, pendant 24 heures.", copy: "Copier", copied: "Copié",
    pcs: "Ordinateurs reliés", seats: "{n} sur {m} ordinateurs selon l'abonnement", last_seen: "Dernière synchro : {d}", never: "Jamais synchronisé", revoke: "Bloquer", revoked: "Bloqué",
    revoke_confirm: "Bloquer cet ordinateur ? Il ne pourra plus se synchroniser (par exemple en cas de perte ou de vol).",
    member_on: "Cet ordinateur est relié au serveur du cabinet.", sync_now: "Synchroniser", syncing: "Synchronisation…",
    last_sync: "Dernière synchronisation : {d}", pending: "{n} modification(s) en attente d'envoi", synced: "Synchronisé.",
    conflicts: "Conflits à trancher", conflicts_intro: "Deux ordinateurs ont modifié la même information avec des valeurs différentes. La valeur actuelle est affichée partout ; choisissez la bonne.",
    current: "Valeur actuelle", other: "Autre valeur (de {pc})", keep_current: "Garder l'actuelle", use_other: "Prendre l'autre", empty: "vide",
    st_ok: "Synchronisé", st_wait: "En attente de synchronisation", st_off: "Serveur du cabinet injoignable", st_conf: "{n} conflit(s)",
    e_unreachable: "Le serveur du cabinet est injoignable. Vérifiez que l'ordinateur du cabinet est allumé, que le logiciel y est ouvert et que vous êtes sur le même réseau.",
    e_code: "Code de jumelage invalide.", e_used: "Ce code a déjà servi à un autre ordinateur. Créez-en un nouveau.", e_expired: "Ce code a expiré. Créez-en un nouveau.",
    e_seats: "Le nombre d'ordinateurs prévu par l'abonnement est atteint.", e_other: "Cet ordinateur est relié à un autre cabinet.", e_revoked: "Cet ordinateur a été bloqué par le serveur du cabinet.",
  },
};

const fill = (s: string, v: Record<string, string | number>) => s.replace(/\{(\w+)\}/g, (_, k) => String(v[k] ?? ""));
const when = (ms: number, lang: Lang) => new Date(ms).toLocaleString(lang === "ar" ? "ar-MA" : "fr-MA", { dateStyle: "short", timeStyle: "short" });

function useOfficeError() {
  const { lang, errorText } = useI18n();
  const w = words[lang];
  return (err: unknown) => {
    const e: UiError = asUiError(err);
    if (e.code === "office_unreachable") return w.e_unreachable;
    const code = e.detail?.split(":")[1];
    const known: Record<string, string> = {
      unreachable: w.e_unreachable, bad_pairing_code: w.e_code, pairing_used: w.e_used, pairing_expired: w.e_expired,
      seats_full: w.e_seats, other_office: w.e_other, device_revoked: w.e_revoked,
    };
    return (code && known[code]) || errorText(e);
  };
}

export function useOfficeStatus() {
  const [status, setStatus] = useState<OfficeStatus | null>(null);
  const reload = useCallback(() => { invoke<OfficeStatus>("office_status").then(setStatus).catch(() => {}); }, []);
  useEffect(reload, [reload]);
  return [status, reload] as const;
}

/** Background sync every minute while the app is open; reports whether the server answered. */
export function useBackgroundSync(onDone: (ok: boolean) => void) {
  useEffect(() => {
    const run = () => invoke("office_sync").then(() => onDone(true)).catch(() => onDone(false));
    run();
    const t = window.setInterval(run, SYNC_EVERY_MS);
    return () => window.clearInterval(t);
  }, []); // eslint-disable-line react-hooks/exhaustive-deps
}

/** One line under the user's name in the sidebar. */
export function SyncIndicator({ status, reachable, onOpen }: { status: OfficeStatus | null; reachable: boolean; onOpen: () => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  if (!status || status.mode === "solo") return null;
  const [dot, text] = status.conflicts.length > 0 ? ["bg-red-500", fill(w.st_conf, { n: status.conflicts.length })]
    : !reachable ? ["bg-slate-400", w.st_off]
    : status.pending > 0 ? ["bg-brass-2", w.st_wait] : ["bg-green-500", w.st_ok];
  return (
    <button type="button" onClick={onOpen} className="flex items-center gap-2 px-3 pb-2 text-start text-xs text-[#c9d2de] hover:text-white">
      <span className={`h-2 w-2 flex-none rounded-full ${dot}`} />{text}
    </button>
  );
}

function valueText(v: unknown, lang: Lang, emptyText: string) {
  if (v === null || v === undefined || v === "") return emptyText;
  if (typeof v === "boolean") return v ? "✓" : "✗";
  return choiceLabel(lang, String(v));
}

function ConflictRow({ c, devices, onDone }: { c: Conflict; devices: { id: string; name: string }[]; onDone: () => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  const errorOf = useOfficeError();
  const [record, setRecord] = useState<Rec | null>(null);
  const [error, setError] = useState("");
  useEffect(() => { records.get(c.entity, c.entity_id).then(setRecord).catch(() => {}); }, [c.entity, c.entity_id]);
  const label = record ? String(record.title ?? record.name_ar ?? record.name_latin ?? record.name ?? record.subject ?? "") : "…";
  const pc = devices.find((d) => d.id === c.device_id)?.name ?? c.device_id.slice(0, 8);
  const decide = (keepOther: boolean) => invoke("office_resolve", { conflictId: c.id, keepOther }).then(onDone).catch((e) => setError(errorOf(e)));
  return (
    <li className="rounded-xl border border-red-200 bg-red-50/40 p-4">
      <p className="mb-2 font-semibold">{label} <small className="font-normal text-slate-500">· {fieldLabel(lang, c.field)}</small></p>
      <div className="mb-3 grid gap-2 text-sm sm:grid-cols-2">
        <div className="rounded-lg bg-white px-3 py-2"><small className="block text-slate-500">{w.current}</small><b>{valueText(c.server_value, lang, w.empty)}</b></div>
        <div className="rounded-lg bg-white px-3 py-2"><small className="block text-slate-500">{fill(w.other, { pc })}</small><b>{valueText(c.client_value, lang, w.empty)}</b></div>
      </div>
      {error && <p className="error mb-2 text-sm">{error}</p>}
      <div className="flex gap-2">
        <button type="button" className="btn-outline h-9 text-sm" onClick={() => decide(false)}>{w.keep_current}</button>
        <button type="button" className="btn-dark h-9 text-sm" onClick={() => decide(true)}>{w.use_other}</button>
      </div>
    </li>
  );
}

export function OfficeCard({ status, reload }: { status: OfficeStatus | null; reload: () => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  const errorOf = useOfficeError();
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [code, setCode] = useState("");
  const [paste, setPaste] = useState("");
  const [copied, setCopied] = useState(false);
  if (!status) return null;

  const run = async (f: () => Promise<unknown>, ok?: string) => {
    setBusy(true); setMsg(null);
    try { await f(); if (ok) setMsg({ ok: true, text: ok }); } catch (e) { setMsg({ ok: false, text: errorOf(e) }); }
    setBusy(false); reload();
  };
  const active = status.devices.filter((d) => d.status === "active").length;

  return (
    <section className="card lg:col-span-2" id="office-card">
      <h2 className="mb-1 text-lg font-bold">{w.title}</h2>
      <p className="mb-5 text-sm text-slate-500">{w.intro}</p>

      {status.mode === "solo" && (
        <div className="grid gap-5 md:grid-cols-2">
          <div className="rounded-xl border border-line p-4">
            <p className="mb-3 text-sm text-slate-600">{w.solo}</p>
            <button type="button" className="btn-dark" disabled={busy} onClick={() => run(() => invoke("office_start_server"))}>{w.be_server}</button>
            <p className="hint mt-3">{w.be_server_hint}</p>
          </div>
          <div className="rounded-xl border border-line p-4">
            <label className="label" htmlFor="pair-code">{w.join}</label>
            <textarea id="pair-code" dir="ltr" rows={3} className="field mb-2 h-auto py-2 font-mono text-xs" value={paste} onChange={(e) => setPaste(e.target.value)} spellCheck={false} />
            <p className="hint mb-3">{w.join_hint}</p>
            <button type="button" className="btn-outline" disabled={busy || !paste.trim()} onClick={() => run(() => invoke("office_join", { code: paste }), w.synced)}>{busy ? w.joining : w.join_btn}</button>
          </div>
        </div>
      )}

      {status.mode === "server" && (
        <>
          <p className="mb-3 font-semibold text-green-800">{w.server_on} <small className="font-normal text-slate-600" dir="ltr">{w.address}: {status.addresses.join(" / ")} : {status.port}</small></p>
          <button type="button" className="btn-dark mb-4" disabled={busy || !status.running}
            onClick={() => run(async () => { setCode(await invoke<string>("office_pairing_code")); setCopied(false); })}>+ {w.add_pc}</button>
          {code && (
            <div className="mb-5 rounded-xl border-2 border-dashed border-brass bg-brass-soft p-4">
              <b className="mb-1 block">{w.code_title}</b>
              <p className="mb-2 font-mono text-xs break-all" dir="ltr" data-testid="pairing-code">{code}</p>
              <button type="button" className="btn-outline h-8 text-sm" onClick={() => navigator.clipboard?.writeText(code).then(() => setCopied(true))}>{copied ? w.copied : w.copy}</button>
              <p className="hint mt-2">{w.code_hint}</p>
            </div>
          )}
          <h3 className="mb-2 font-bold">{w.pcs} {status.seats ? <small className="font-normal text-slate-500">— {fill(w.seats, { n: active, m: status.seats })}</small> : null}</h3>
          <ul className="mb-4 divide-y divide-line">
            {status.devices.map((d) => (
              <li key={d.id} className="flex items-center gap-3 py-2 text-sm">
                <span className="flex-1 font-medium">{d.name}</span>
                <span className="text-slate-500">{d.last_seen ? fill(w.last_seen, { d: when(d.last_seen, lang) }) : w.never}</span>
                {d.status === "revoked" ? <span className="text-red-700">{w.revoked}</span>
                  : <button type="button" className="text-slate-500 hover:text-red-700" onClick={() => window.confirm(w.revoke_confirm) && run(() => invoke("office_revoke", { deviceId: d.id }))}>{w.revoke}</button>}
              </li>
            ))}
          </ul>
        </>
      )}

      {status.mode === "member" && (
        <p className="mb-3 font-semibold text-green-800">{w.member_on} <small className="font-normal text-slate-600" dir="ltr">{status.link_hosts[0]}</small></p>
      )}

      {status.mode !== "solo" && (
        <div className="mb-2 flex flex-wrap items-center gap-3 text-sm">
          <button type="button" className="btn-outline h-9" disabled={busy} onClick={() => run(() => invoke("office_sync"), w.synced)}>{busy ? w.syncing : w.sync_now}</button>
          <span className="text-slate-600">{status.last_sync_at ? fill(w.last_sync, { d: when(status.last_sync_at, lang) }) : w.never}</span>
          {status.pending > 0 && <span className="text-[#7a5a2a]">{fill(w.pending, { n: status.pending })}</span>}
        </div>
      )}
      {msg && <p className={`mt-3 rounded-[10px] px-3 py-2 text-sm ${msg.ok ? "bg-green-50 text-green-800" : "error"}`} role="status">{msg.text}</p>}

      {status.conflicts.length > 0 && (
        <div className="mt-6">
          <h3 className="mb-1 font-bold text-red-800">{w.conflicts} ({status.conflicts.length})</h3>
          <p className="mb-3 text-sm text-slate-600">{w.conflicts_intro}</p>
          <ul className="flex flex-col gap-3">
            {status.conflicts.map((c) => <ConflictRow key={c.id} c={c} devices={status.known_devices} onDone={reload} />)}
          </ul>
        </div>
      )}
    </section>
  );
}
