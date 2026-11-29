// M2: conflict-of-interest check. Run before opening a matter: every party is compared
// with the firm's contacts (Arabic and Latin spellings, identity numbers), clashes of
// roles are flagged, and the lawyer's decision is kept with the results.
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { asUiError } from "../api";
import { useI18n } from "../App";
import { records, type Rec } from "../data";
import type { Lang } from "../i18n";
import { choiceLabel, fieldLabel, validationText } from "../labels";
import { PageHeader } from "./Records";

type Role = "client" | "adverse" | "other";
interface Party { name: string; id_number: string; role: Role }
interface MatterLink { matter_id: string; title: string; reference: string | null; status: string; role: string }
interface Hit {
  contact_id: string; name_ar: string | null; name_latin: string | null; id_number: string | null;
  is_client: boolean; score: number; reason: "id" | "name_exact" | "name_similar"; matters: MatterLink[]; conflict: boolean;
}
interface PartyResult { party: { name: string; id_number: string | null; role: Role }; hits: Hit[] }
type Decision = "pending" | "clear" | "proceed" | "declined";

const STRONG = 0.9;

const words: Record<Lang, Record<string, string>> = {
  ar: {
    title: "تعارض المصالح",
    sub: "قبل قبول أي ملف: يقارن البرنامج كل طرف بجميع الأشخاص المسجلين، بالعربية والحروف اللاتينية ورقم الوثيقة.",
    new_check: "فحص جديد", subject_ph: "مثال: دعوى طلاق — السيدة ف. بناني", party_name: "الاسم (بالعربية أو اللاتينية)",
    id_ph: "رقم الوثيقة (اختياري)", role_client: "الموكل المحتمل", role_adverse: "الخصم", role_other: "طرف آخر",
    add_party: "+ إضافة طرف", remove: "حذف", run: "إجراء الفحص", running: "جارٍ الفحص…",
    none: "لا توجد أي نتيجة: لم يُعثر على أي طرف ضمن ملفات المكتب.",
    found: "{n} نتيجة للمراجعة، بدون تعارض ظاهر.", conflicts: "تنبيه: {n} حالة تعارض محتملة. راجعوها قبل قبول الملف.",
    conflict: "تعارض", strong: "تطابق قوي", possible: "تشابه محتمل", by_id: "نفس رقم الوثيقة", exact: "نفس الاسم",
    is_client: "موكل لدى المكتب", no_matters: "غير مرتبط بأي ملف.", in_matter: "في الملف",
    no_hits_party: "لا نتيجة لهذا الطرف.",
    decision_title: "قرار المحامي", d_clear: "لا يوجد تعارض", d_proceed: "قبول الملف رغم التعارض (بموافقة كتابية)",
    d_declined: "رفض الملف", d_pending: "في انتظار القرار",
    note_ph: "التعليل: لماذا لا يوجد تعارض، أو مرجع الموافقة الكتابية…", link_matter: "ربط بملف (اختياري)",
    save: "حفظ القرار", saved: "تم حفظ القرار.", history: "الفحوصات السابقة", no_history: "لم يُجرَ أي فحص بعد.",
    back: "→ رجوع", date: "التاريخ", hits: "النتائج", pct: "{p}٪",
    kept: "يُحفظ هذا الفحص ونتائجه كما هي، ولا يمكن تعديله أو حذفه. القرار وكل تغيير فيه مسجلان في سجل العمليات.",
  },
  fr: {
    title: "Conflits d'intérêts",
    sub: "Avant d'accepter un dossier : chaque partie est comparée à toutes les personnes enregistrées, en arabe, en lettres latines et par n° de pièce.",
    new_check: "Nouvelle vérification", subject_ph: "Ex. : divorce — Mme F. Bennani", party_name: "Nom (arabe ou latin)",
    id_ph: "N° de pièce (facultatif)", role_client: "Client potentiel", role_adverse: "Partie adverse", role_other: "Autre partie",
    add_party: "+ Ajouter une partie", remove: "Retirer", run: "Lancer la vérification", running: "Vérification…",
    none: "Aucun résultat : aucune partie ne figure dans les dossiers du cabinet.",
    found: "{n} résultat(s) à examiner, sans conflit apparent.", conflicts: "Attention : {n} conflit(s) possible(s). À examiner avant d'accepter le dossier.",
    conflict: "Conflit", strong: "Correspondance forte", possible: "Ressemblance possible", by_id: "Même n° de pièce", exact: "Même nom",
    is_client: "Client du cabinet", no_matters: "Lié à aucun dossier.", in_matter: "Dossier",
    no_hits_party: "Aucun résultat pour cette partie.",
    decision_title: "Décision de l'avocat", d_clear: "Pas de conflit", d_proceed: "Accepter malgré le conflit (consentement écrit)",
    d_declined: "Refuser le dossier", d_pending: "En attente de décision",
    note_ph: "Motif : pourquoi il n'y a pas de conflit, ou référence du consentement écrit…", link_matter: "Lier à un dossier (facultatif)",
    save: "Enregistrer la décision", saved: "Décision enregistrée.", history: "Vérifications précédentes", no_history: "Aucune vérification pour l'instant.",
    back: "← Retour", date: "Date", hits: "Résultats", pct: "{p} %",
    kept: "Cette vérification et ses résultats sont conservés tels quels et ne peuvent être ni modifiés ni supprimés. La décision et ses changements figurent au journal d'activité.",
  },
};

const fill = (s: string, vars: Record<string, string | number>) => s.replace(/\{(\w+)\}/g, (_, k) => String(vars[k] ?? ""));
const emptyParty = (role: Role): Party => ({ name: "", id_number: "", role });
const decisionTone: Record<Decision, string> = {
  pending: "bg-slate-100 text-slate-700", clear: "bg-green-50 text-green-800", proceed: "bg-brass-soft text-[#7a5a2a]", declined: "bg-red-50 text-red-800",
};

function useErrorText() {
  const { lang, errorText } = useI18n();
  return (err: unknown) => {
    const ui = asUiError(err);
    if (ui.code === "validation" && ui.detail) {
      const [field, code] = ui.detail.split(":");
      return `${fieldLabel(lang, field)}: ${validationText(lang, code)}`;
    }
    return errorText(ui);
  };
}

export function Conflicts() {
  const { lang } = useI18n();
  const w = words[lang];
  const [openId, setOpenId] = useState<string | null>(null);
  const [history, setHistory] = useState<Rec[]>([]);
  const reload = useCallback(() => { records.list("conflict_check", { limit: 200 }).then(setHistory).catch(() => {}); }, []);
  useEffect(reload, [reload]);

  if (openId) return <CheckView id={openId} onBack={() => { setOpenId(null); reload(); }} />;
  return (
    <>
      <PageHeader title={w.title} sub={w.sub} />
      <div className="grid max-w-5xl gap-6 p-8">
        <NewCheck onDone={(id) => { reload(); setOpenId(id); }} />
        <section className="card p-0">
          <h2 className="px-6 pt-5 pb-3 text-lg font-bold">{w.history}</h2>
          {history.length === 0 ? <p className="px-6 pb-6 text-slate-500">{w.no_history}</p> : (
            <table className="w-full text-sm">
              <thead className="border-y border-line bg-paper text-start text-slate-500">
                <tr>
                  <th className="px-6 py-2 text-start font-medium">{w.date}</th>
                  <th className="px-4 py-2 text-start font-medium">{fieldLabel(lang, "subject")}</th>
                  <th className="px-4 py-2 text-start font-medium">{w.hits}</th>
                  <th className="px-4 py-2 text-start font-medium">{fieldLabel(lang, "decision")}</th>
                </tr>
              </thead>
              <tbody>
                {history.map((c) => (
                  <tr key={c.id} className="cursor-pointer border-b border-line last:border-0 hover:bg-paper" onClick={() => setOpenId(c.id)}>
                    <td className="px-6 py-2.5 whitespace-nowrap text-slate-600">{new Date(c.created_at as number).toLocaleDateString(lang === "ar" ? "ar-MA" : "fr-MA")}</td>
                    <td className="px-4 py-2.5 font-medium">{c.subject as string}</td>
                    <td className="px-4 py-2.5">
                      {(c.conflict_count as number) > 0
                        ? <span className="rounded-md bg-red-50 px-2 py-0.5 font-semibold text-red-800">{c.conflict_count as number} {w.conflict}</span>
                        : <span className="text-slate-600">{c.hit_count as number}</span>}
                    </td>
                    <td className="px-4 py-2.5"><DecisionBadge d={c.decision as Decision} /></td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </section>
      </div>
    </>
  );
}

function DecisionBadge({ d }: { d: Decision }) {
  const { lang } = useI18n();
  return <span className={`rounded-md px-2 py-0.5 text-xs font-semibold ${decisionTone[d]}`}>{words[lang][`d_${d}`]}</span>;
}

function NewCheck({ onDone }: { onDone: (id: string) => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  const errorOf = useErrorText();
  const [subject, setSubject] = useState("");
  const [parties, setParties] = useState<Party[]>([emptyParty("client"), emptyParty("adverse")]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const set = (i: number, p: Partial<Party>) => setParties(parties.map((x, j) => (j === i ? { ...x, ...p } : x)));

  async function run(e: FormEvent) {
    e.preventDefault();
    setBusy(true); setError("");
    try {
      const payload = parties.map((p) => ({ name: p.name, id_number: p.id_number || null, role: p.role }));
      const check = await invoke<Rec>("conflict_run", { subject, parties: payload });
      onDone(check.id);
    } catch (err) { setError(errorOf(err)); }
    setBusy(false);
  }

  return (
    <section className="card">
      <h2 className="mb-4 text-lg font-bold">{w.new_check}</h2>
      <form onSubmit={run}>
        <label className="label" htmlFor="cc-subject">{fieldLabel(lang, "subject")}</label>
        <input id="cc-subject" className="field mb-5" value={subject} onChange={(e) => setSubject(e.target.value)} placeholder={w.subject_ph} maxLength={200} />
        <span className="label">{fieldLabel(lang, "parties")}</span>
        <div className="mb-3 flex flex-col gap-2">
          {parties.map((p, i) => (
            <div key={i} className="grid gap-2 sm:grid-cols-[1fr_200px_190px_auto]">
              <input className="field" aria-label={w.party_name} placeholder={w.party_name} value={p.name} onChange={(e) => set(i, { name: e.target.value })} maxLength={200} />
              <input className="field" dir="ltr" aria-label={w.id_ph} placeholder={w.id_ph} value={p.id_number} onChange={(e) => set(i, { id_number: e.target.value })} maxLength={60} />
              <select className="field" aria-label={fieldLabel(lang, "role")} value={p.role} onChange={(e) => set(i, { role: e.target.value as Role })}>
                <option value="client">{w.role_client}</option>
                <option value="adverse">{w.role_adverse}</option>
                <option value="other">{w.role_other}</option>
              </select>
              <button type="button" className="btn-ghost h-[42px] text-sm text-slate-600" disabled={parties.length === 1}
                onClick={() => setParties(parties.filter((_, j) => j !== i))}>{w.remove}</button>
            </div>
          ))}
        </div>
        <button type="button" className="btn-ghost mb-5 text-sm" onClick={() => setParties([...parties, emptyParty("adverse")])} disabled={parties.length >= 20}>{w.add_party}</button>
        {error && <p className="error mb-4 rounded-[10px] px-3 py-2 text-sm" role="alert">{error}</p>}
        <div><button className="btn-dark" disabled={busy}>{busy ? w.running : w.run}</button></div>
      </form>
    </section>
  );
}

function CheckView({ id, onBack }: { id: string; onBack: () => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  const [check, setCheck] = useState<Rec | null>(null);
  useEffect(() => { records.get("conflict_check", id).then(setCheck); }, [id]);
  if (!check) return <div className="p-8 text-slate-500">…</div>;
  const results: PartyResult[] = JSON.parse(check.results as string);
  const hits = check.hit_count as number;
  const conflicts = check.conflict_count as number;

  return (
    <>
      <PageHeader title={check.subject as string} sub={new Date(check.created_at as number).toLocaleString(lang === "ar" ? "ar-MA" : "fr-MA")}
        action={<button type="button" className="btn-outline h-9" onClick={onBack}>{w.back}</button>} />
      <div className="grid max-w-5xl gap-6 p-8">
        <p role="status" className={`rounded-xl px-4 py-3 font-semibold ${conflicts > 0 ? "bg-red-50 text-red-800" : hits > 0 ? "bg-brass-soft text-[#7a5a2a]" : "bg-green-50 text-green-800"}`}>
          {conflicts > 0 ? fill(w.conflicts, { n: conflicts }) : hits > 0 ? fill(w.found, { n: hits }) : w.none}
        </p>
        {results.map((r, i) => <PartyHits key={i} result={r} />)}
        <DecisionForm check={check} onSaved={setCheck} />
        <p className="text-sm text-slate-500">{w.kept}</p>
      </div>
    </>
  );
}

function PartyHits({ result }: { result: PartyResult }) {
  const { lang } = useI18n();
  const w = words[lang];
  const roleText = { client: w.role_client, adverse: w.role_adverse, other: w.role_other }[result.party.role];
  return (
    <section className="card">
      <h2 className="mb-3 flex flex-wrap items-baseline gap-x-3 text-lg font-bold">
        {result.party.name || result.party.id_number}
        <small className="font-medium text-slate-500">{roleText}{result.party.id_number && result.party.name ? ` · ${result.party.id_number}` : ""}</small>
      </h2>
      {result.hits.length === 0 ? <p className="text-slate-500">{w.no_hits_party}</p> : (
        <ul className="flex flex-col gap-3">
          {result.hits.map((h) => (
            <li key={h.contact_id} className={`rounded-xl border p-4 ${h.conflict ? "border-red-200 bg-red-50/50" : "border-line"}`}>
              <div className="mb-2 flex flex-wrap items-center gap-2">
                <b>{h.name_ar || h.name_latin}</b>
                {h.name_ar && h.name_latin && <span className="text-slate-600" dir="ltr">{h.name_latin}</span>}
                {h.conflict && <span className="rounded-md bg-red-600 px-2 py-0.5 text-xs font-bold text-white">{w.conflict}</span>}
                <span className="rounded-md bg-slate-100 px-2 py-0.5 text-xs font-semibold text-slate-700">
                  {h.reason === "id" ? w.by_id : h.reason === "name_exact" ? w.exact : `${h.score >= STRONG ? w.strong : w.possible} · ${fill(w.pct, { p: Math.round(h.score * 100) })}`}
                </span>
                {h.is_client && <span className="rounded-md bg-brass-soft px-2 py-0.5 text-xs font-semibold text-[#7a5a2a]">{w.is_client}</span>}
              </div>
              {h.matters.length === 0 ? <p className="text-sm text-slate-500">{w.no_matters}</p> : (
                <ul className="text-sm">
                  {h.matters.map((m) => (
                    <li key={m.matter_id + m.role} className="flex flex-wrap gap-x-2">
                      <span className="text-slate-500">{w.in_matter}:</span>
                      <span className="font-medium">{m.title}</span>
                      {m.reference && <span className="text-slate-500">({m.reference})</span>}
                      <span>— {choiceLabel(lang, m.role)}</span>
                      <span className="text-slate-500">· {choiceLabel(lang, m.status)}</span>
                    </li>
                  ))}
                </ul>
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function DecisionForm({ check, onSaved }: { check: Rec; onSaved: (c: Rec) => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  const errorOf = useErrorText();
  const [decision, setDecision] = useState<Decision>(check.decision as Decision);
  const [note, setNote] = useState((check.decision_note as string) ?? "");
  const [matterId, setMatterId] = useState((check.matter_id as string) ?? "");
  const [matters, setMatters] = useState<Rec[]>([]);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  useEffect(() => { records.list("matter", { limit: 500 }).then(setMatters).catch(() => {}); }, []);

  async function save(e: FormEvent) {
    e.preventDefault();
    setMsg(null);
    try {
      const saved = await invoke<Rec>("conflict_decide", { id: check.id, decision, note, matterId: matterId || null });
      onSaved(saved);
      setMsg({ ok: true, text: w.saved });
    } catch (err) { setMsg({ ok: false, text: errorOf(err) }); }
  }

  return (
    <section className="card">
      <h2 className="mb-4 flex items-center gap-3 text-lg font-bold">{w.decision_title} <DecisionBadge d={check.decision as Decision} /></h2>
      <form onSubmit={save}>
        <div className="mb-4 flex flex-col gap-2">
          {(["clear", "proceed", "declined"] as const).map((d) => (
            <label key={d} className="flex items-center gap-2">
              <input type="radio" name="decision" className="accent-brass" checked={decision === d} onChange={() => setDecision(d)} />
              {w[`d_${d}`]}
            </label>
          ))}
        </div>
        <label className="label" htmlFor="cc-note">{fieldLabel(lang, "decision_note")}</label>
        <textarea id="cc-note" rows={3} className="field mb-4 h-auto py-2" value={note} onChange={(e) => setNote(e.target.value)} placeholder={w.note_ph} />
        <label className="label" htmlFor="cc-matter">{w.link_matter}</label>
        <select id="cc-matter" className="field mb-4" value={matterId} onChange={(e) => setMatterId(e.target.value)}>
          <option value="">—</option>
          {matters.map((m) => <option key={m.id} value={m.id}>{m.title as string}{m.reference ? ` (${m.reference as string})` : ""}</option>)}
        </select>
        {msg && <p className={`mb-4 rounded-[10px] px-3 py-2 text-sm ${msg.ok ? "bg-green-50 text-green-800" : "error"}`} role="status">{msg.text}</p>}
        <button className="btn-dark" disabled={decision === "pending"}>{w.save}</button>
      </form>
    </section>
  );
}
