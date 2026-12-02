// M6: hearings, deadlines computed from the firm's approved rules, holidays, agenda.
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { asUiError } from "../api";
import { useI18n } from "../App";
import { RecordForm } from "../components/RecordForm";
import { records, today, type Rec } from "../data";
import type { Lang } from "../i18n";
import { choiceLabel, fieldLabel, validationText } from "../labels";
import { Badge, Empty, PageHeader, Panel, SubList, useDelete, useList } from "./Records";
import { dateText, dayText } from "../format";

interface AgendaItem {
  kind: "hearing" | "deadline"; id: string; day: string; at_time: string | null; title: string;
  matter_id: string; matter_title: string; status: string; court: string | null; assignee: string | null; overdue: boolean;
}
interface Computed { due_on: string; moved_from: string | null }

const words: Record<Lang, Record<string, string>> = {
  ar: {
    title: "الجلسات والآجال", sub: "الجلسات والآجال القانونية لكل الملفات. تُحتسب الآجال من القواعد التي صادق عليها محامو المكتب، مع تخطي أيام السبت والأحد والعطل.",
    agenda: "جدول الأعمال", rules: "قواعد الآجال", holidays: "العطل", add_hearing: "جلسة", add_deadline: "أجل",
    reply: "تذكير بالجواب عن مذكرة", reply_memo: "المذكرة التي يجب الجواب عنها", reply_memo_ph: "مثال: المذكرة الجوابية للمدعى عليها", reply_received: "تاريخ التوصل بها", reply_by: "آخر أجل للجواب", reply_who: "المحامي المكلف بالجواب", reply_prefix: "الجواب عن", reply_save: "إضافة التذكير", reply_cancel: "إلغاء", reply_hint: "يظهر التذكير في الصفحة الرئيسية وجدول الأعمال إلى أن تؤشروا عليه كمنجز.",
    next7: "7 أيام", next30: "30 يوماً", next90: "3 أشهر", overdue: "آجال فائتة", today: "اليوم", nothing: "لا شيء مبرمج في هذه الفترة.",
    deadline: "أجل", done: "منجز", edit_hearing: "تعديل الجلسة", edit_deadline: "تعديل الأجل", new_hearing: "جلسة جديدة", new_deadline: "أجل جديد",
    rules_intro: "لا يتضمن البرنامج أي أجل جاهز: يُدخل المكتب كل قاعدة مع سندها القانوني واسم المحامي الذي صادق عليها. تُحسب الأيام المتتالية، وإذا صادف آخر يوم سبتاً أو أحداً أو عطلة يُمدد إلى أول يوم عمل. يمكن أيضاً احتساب أيام العمل فقط.",
    new_rule: "قاعدة جديدة", edit_rule: "تعديل القاعدة", no_rules: "لم تُضف أي قاعدة بعد.",
    holidays_intro: "أدخلوا العطل الوطنية والدينية لكل سنة (تتغير تواريخ الأعياد الدينية حسب السنة). أيام السبت والأحد عطلة دائماً.",
    new_holiday: "عطلة جديدة", no_holidays: "لم تُضف أي عطلة بعد.",
    compute_hint: "اختاروا قاعدة وتاريخ البداية ليُحسب الأجل تلقائياً. يمكنكم تعديله.",
    moved: "صادف {d} يوم عطلة أو نهاية أسبوع، فمُدد الأجل إلى أول يوم عمل.", save: "حفظ", cancel: "إلغاء", upcoming: "الجلسات والآجال القادمة (14 يوماً)",
    hearings: "الجلسات", deadlines: "الآجال", choose_matter: "اختاروا الملف", none_rule: "بدون قاعدة (تاريخ يدوي)",
  },
  fr: {
    title: "Audiences et délais", sub: "Audiences et délais de tous les dossiers. Les délais sont calculés avec les règles approuvées par les avocats du cabinet, hors samedis, dimanches et jours fériés.",
    agenda: "Agenda", rules: "Règles de délais", holidays: "Jours fériés", add_hearing: "Audience", add_deadline: "Délai",
    reply: "Rappel : répondre à un mémoire", reply_memo: "Mémoire auquel répondre", reply_memo_ph: "ex. mémoire en réponse du défendeur", reply_received: "Reçu le", reply_by: "Répondre au plus tard le", reply_who: "Avocat chargé de la réponse", reply_prefix: "Répondre à", reply_save: "Ajouter le rappel", reply_cancel: "Annuler", reply_hint: "Le rappel apparaît sur l'accueil et dans l'agenda jusqu'à ce que vous le cochiez.",
    next7: "7 jours", next30: "30 jours", next90: "3 mois", overdue: "Délais dépassés", today: "Aujourd'hui", nothing: "Rien de prévu sur cette période.",
    deadline: "Délai", done: "Fait", edit_hearing: "Modifier l'audience", edit_deadline: "Modifier le délai", new_hearing: "Nouvelle audience", new_deadline: "Nouveau délai",
    rules_intro: "Aucun délai n'est fourni d'office : le cabinet saisit chaque règle avec son fondement juridique et l'avocat qui l'a approuvée. Les jours sont comptés de façon continue ; si le dernier jour tombe un samedi, un dimanche ou un jour férié, le délai est prorogé au premier jour ouvrable. On peut aussi ne compter que les jours ouvrables.",
    new_rule: "Nouvelle règle", edit_rule: "Modifier la règle", no_rules: "Aucune règle pour l'instant.",
    holidays_intro: "Saisissez les jours fériés nationaux et religieux de chaque année (les fêtes religieuses changent de date). Samedi et dimanche sont toujours chômés.",
    new_holiday: "Nouveau jour férié", no_holidays: "Aucun jour férié pour l'instant.",
    compute_hint: "Choisissez une règle et le point de départ : l'échéance est calculée automatiquement. Vous pouvez la modifier.",
    moved: "Le {d} est un jour non ouvrable : le délai est prorogé au premier jour ouvrable.", save: "Enregistrer", cancel: "Annuler", upcoming: "Audiences et délais à venir (14 jours)",
    hearings: "Audiences", deadlines: "Délais", choose_matter: "Choisir le dossier", none_rule: "Sans règle (date manuelle)",
  },
};

const fill = (s: string, vars: Record<string, string>) => s.replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? "");
const addDays = (date: string, n: number) => {
  const d = new Date(`${date}T12:00:00`);
  d.setDate(d.getDate() + n);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};
const longDate = (date: string, lang: Lang) =>
  new Date(`${date}T12:00:00`).toLocaleDateString(lang === "ar" ? "ar-MA" : "fr-MA", { weekday: "long", day: "numeric", month: "long", year: "numeric" });

function useAgenda(days: number) {
  const [items, setItems] = useState<AgendaItem[] | null>(null);
  const reload = useCallback(() => {
    const from = today();
    invoke<AgendaItem[]>("agenda", { from, to: addDays(from, days), today: from }).then(setItems).catch(() => setItems([]));
  }, [days]);
  useEffect(reload, [reload]);
  return [items, reload] as const;
}

// ---------------------------------------------------------------- page

export function Calendar({ openMatter }: { openMatter: (id: string) => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  const [tab, setTab] = useState<"agenda" | "rules" | "holidays">("agenda");
  const tabBtn = (k: typeof tab) => (
    <button type="button" onClick={() => setTab(k)} aria-pressed={tab === k}
      className={`rounded-md px-4 py-2 font-semibold ${tab === k ? "bg-navy text-white" : "text-ink-soft hover:bg-white"}`}>{w[k]}</button>
  );
  return (
    <>
      <PageHeader title={w.title} sub={w.sub} />
      <div className="max-w-5xl px-10 pb-12">
        <div className="mb-6 inline-flex gap-1 rounded-lg border border-line bg-paper p-1">{tabBtn("agenda")}{tabBtn("rules")}{tabBtn("holidays")}</div>
        {tab === "agenda" && <Agenda openMatter={openMatter} />}
        {tab === "rules" && <Rules />}
        {tab === "holidays" && <Holidays />}
      </div>
    </>
  );
}

function Agenda({ openMatter }: { openMatter: (id: string) => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  const [days, setDays] = useState(30);
  const [items, reload] = useAgenda(days);
  const [panel, setPanel] = useState<null | "hearing" | "deadline" | { kind: "hearing" | "deadline"; record: Rec }>(null);
  const close = () => setPanel(null);
  const saved = () => { setPanel(null); reload(); };
  const open = async (i: AgendaItem) => {
    const record = await records.get(i.kind, i.id);
    if (record) setPanel({ kind: i.kind, record });
  };

  const overdue = (items ?? []).filter((i) => i.overdue);
  const byDay = new Map<string, AgendaItem[]>();
  for (const i of (items ?? []).filter((i) => !i.overdue)) byDay.set(i.day, [...(byDay.get(i.day) ?? []), i]);

  return (
    <>
      <div className="mb-5 flex flex-wrap items-center gap-2">
        <select className="field w-auto" value={days} onChange={(e) => setDays(Number(e.target.value))} aria-label={w.agenda}>
          <option value={7}>{w.next7}</option><option value={30}>{w.next30}</option><option value={90}>{w.next90}</option>
        </select>
        <span className="flex-1" />
        <button type="button" className="btn-outline" onClick={() => setPanel("deadline")}>+ {w.add_deadline}</button>
        <button type="button" className="btn-dark" onClick={() => setPanel("hearing")}>+ {w.add_hearing}</button>
      </div>
      {overdue.length > 0 && (
        <section className="card mb-5 border-oxblood/25 bg-oxblood-soft/50">
          <h2 className="mb-2 font-bold text-oxblood">{w.overdue} ({overdue.length})</h2>
          <ul className="divide-y divide-oxblood/15">{overdue.map((i) => <AgendaRow key={i.id} item={i} onOpen={open} openMatter={openMatter} reload={reload} showDate />)}</ul>
        </section>
      )}
      {items && byDay.size === 0 && <section className="card"><Empty text={w.nothing} /></section>}
      <div className="flex flex-col gap-4">
        {[...byDay].map(([day, list]) => (
          <section key={day} className="card">
            <h2 className="mb-2 flex items-center gap-2 font-bold">{longDate(day, lang)} {day === today() && <Badge tone="brass">{w.today}</Badge>}</h2>
            <ul className="divide-y divide-line">{list.map((i) => <AgendaRow key={i.id} item={i} onOpen={open} openMatter={openMatter} reload={reload} />)}</ul>
          </section>
        ))}
      </div>
      {panel && (
        <Panel title={panel === "hearing" ? w.new_hearing : panel === "deadline" ? w.new_deadline : panel.kind === "hearing" ? w.edit_hearing : w.edit_deadline} onClose={close}>
          {panel === "hearing" && <RecordForm entity="hearing" initial={{ held_on: today() }} hide={["outcome", "status"]} onSaved={saved} onCancel={close} />}
          {panel === "deadline" && <DeadlineForm onSaved={saved} onCancel={close} />}
          {typeof panel === "object" && <EditRecord kind={panel.kind} record={panel.record} onDone={saved} onCancel={close} />}
        </Panel>
      )}
    </>
  );
}

function EditRecord({ kind, record, onDone, onCancel }: { kind: "hearing" | "deadline"; record: Rec; onDone: () => void; onCancel: () => void }) {
  const remove = useDelete(kind, onDone);
  return <RecordForm entity={kind} record={record} onSaved={onDone} onCancel={onCancel} onDelete={() => remove(record.id)} />;
}

function AgendaRow({ item, onOpen, openMatter, reload, showDate }: {
  item: AgendaItem; onOpen: (i: AgendaItem) => void; openMatter: (id: string) => void; reload: () => void; showDate?: boolean;
}) {
  const { lang } = useI18n();
  const w = words[lang];
  const isDeadline = item.kind === "deadline";
  const done = item.status === "done";
  const toggle = () => records.update("deadline", item.id, { status: done ? "open" : "done" }).then(reload);
  const muted = done || item.status === "cancelled";
  return (
    <li className="flex items-center gap-3 py-2.5">
      {isDeadline
        ? <input type="checkbox" className="h-4 w-4 accent-brass" checked={done} onChange={toggle} aria-label={`${w.done}: ${item.title}`} />
        : <span className="w-12 text-sm font-semibold tabular-nums text-ink-soft" dir="ltr">{item.at_time ?? ""}</span>}
      <button type="button" className="min-w-0 flex-1 text-start" onClick={() => onOpen(item)}>
        <span className={`font-semibold ${muted ? "text-[#a49d8f] line-through" : ""}`}>{isDeadline ? item.title : choiceLabel(lang, item.title)}</span>
        <small className="block truncate text-muted">
          {showDate && dateText(item.day, lang)}{showDate && (item.court || item.assignee) ? " · " : ""}{[item.court, item.assignee].filter(Boolean).join(" · ")}
        </small>
      </button>
      <button type="button" className="max-w-56 truncate text-sm text-ink-soft underline-offset-2 hover:underline" onClick={() => openMatter(item.matter_id)}>{item.matter_title}</button>
      {isDeadline ? <Badge tone={item.overdue ? "red" : "brass"}>{w.deadline}</Badge>
        : <Badge tone={item.status === "postponed" || item.status === "cancelled" ? "slate" : "green"}>{choiceLabel(lang, item.status)}</Badge>}
    </li>
  );
}

// ---------------------------------------------------------------- deadline form

export function DeadlineForm({ matterId, onSaved, onCancel }: { matterId?: string; onSaved: () => void; onCancel: () => void }) {
  const { lang, errorText } = useI18n();
  const w = words[lang];
  const [rules] = useList("deadline_rule", { limit: 500 });
  const [matters] = useList("matter", { filter: ["status", "open"], limit: 2000 });
  const [v, setV] = useState({ matter_id: matterId ?? "", title: "", rule_id: "", starts_on: today(), due_on: "", assignee: "" });
  const [moved, setMoved] = useState<string | null>(null);
  const [error, setError] = useState("");
  const set = (k: keyof typeof v, value: string) => setV((x) => ({ ...x, [k]: value }));

  useEffect(() => {
    if (!v.rule_id || !v.starts_on) { setMoved(null); return; }
    invoke<Computed>("deadline_compute", { ruleId: v.rule_id, startsOn: v.starts_on })
      .then((c) => { setV((x) => ({ ...x, due_on: c.due_on })); setMoved(c.moved_from); })
      .catch(() => setMoved(null));
  }, [v.rule_id, v.starts_on]);

  const chooseRule = (id: string) => {
    const r = rules?.find((x) => x.id === id);
    setV((x) => ({ ...x, rule_id: id, title: x.title || (r ? String(r.name) : "") }));
  };

  async function save(e: FormEvent) {
    e.preventDefault();
    setError("");
    try {
      await records.create("deadline", { ...v, rule_id: v.rule_id || null, starts_on: v.starts_on || null });
      onSaved();
    } catch (err) {
      const ui = asUiError(err);
      if (ui.code === "validation" && ui.detail) {
        const [field, code] = ui.detail.split(":");
        setError(`${fieldLabel(lang, field)}: ${validationText(lang, code)}`);
      } else setError(errorText(ui));
    }
  }

  return (
    <form onSubmit={save} className="flex flex-col gap-4">
      {!matterId && (
        <div>
          <label className="label" htmlFor="dl-matter">{fieldLabel(lang, "matter_id")} *</label>
          <select id="dl-matter" className="field" value={v.matter_id} onChange={(e) => set("matter_id", e.target.value)}>
            <option value="">{w.choose_matter}</option>
            {matters?.map((m) => <option key={m.id} value={m.id}>{String(m.title)}</option>)}
          </select>
        </div>
      )}
      <div>
        <label className="label" htmlFor="dl-rule">{fieldLabel(lang, "rule_id")}</label>
        <select id="dl-rule" className="field" value={v.rule_id} onChange={(e) => chooseRule(e.target.value)}>
          <option value="">{w.none_rule}</option>
          {rules?.map((r) => <option key={r.id} value={r.id}>{String(r.name)} — {String(r.amount)} {choiceLabel(lang, String(r.unit))}</option>)}
        </select>
        <p className="hint">{w.compute_hint}</p>
      </div>
      <div>
        <label className="label" htmlFor="dl-title">{fieldLabel(lang, "title")} *</label>
        <input id="dl-title" className="field" value={v.title} onChange={(e) => set("title", e.target.value)} maxLength={200} />
      </div>
      <div className="grid gap-4 sm:grid-cols-2">
        <div>
          <label className="label" htmlFor="dl-start">{fieldLabel(lang, "starts_on")}</label>
          <input id="dl-start" type="date" className="field" value={v.starts_on} onChange={(e) => set("starts_on", e.target.value)} />
        </div>
        <div>
          <label className="label" htmlFor="dl-due">{fieldLabel(lang, "due_on")} *</label>
          <input id="dl-due" type="date" className="field" value={v.due_on} onChange={(e) => { set("due_on", e.target.value); setMoved(null); }} />
        </div>
      </div>
      {moved && <p className="rounded-md bg-brass-soft px-3 py-2 text-sm text-[#7a5a2a]" role="status">{fill(w.moved, { d: longDate(moved, lang) })}</p>}
      <div>
        <label className="label" htmlFor="dl-assignee">{fieldLabel(lang, "assignee")}</label>
        <input id="dl-assignee" className="field" value={v.assignee} onChange={(e) => set("assignee", e.target.value)} maxLength={60} />
      </div>
      {error && <p className="error rounded-md px-3 py-2 text-sm" role="alert">{error}</p>}
      <div className="flex gap-2"><button className="btn-dark">{w.save}</button><button type="button" className="btn-ghost" onClick={onCancel}>{w.cancel}</button></div>
    </form>
  );
}

// ---------------------------------------------------------------- rules and holidays

function Rules() {
  const { lang } = useI18n();
  const w = words[lang];
  const [rows, reload] = useList("deadline_rule", { limit: 500 });
  const [panel, setPanel] = useState<Rec | "new" | null>(null);
  const remove = useDelete("deadline_rule", () => { setPanel(null); reload(); });
  return (
    <>
      <div className="mb-5 flex items-start gap-4">
        <p className="flex-1 text-sm text-ink-soft">{w.rules_intro}</p>
        <button type="button" className="btn-dark" onClick={() => setPanel("new")}>+ {w.new_rule}</button>
      </div>
      <section className="card p-0">
        {rows?.length === 0 ? <Empty text={w.no_rules} /> : (
          <ul className="divide-y divide-line">
            {rows?.map((r) => (
              <li key={r.id}>
                <button type="button" className="flex w-full items-center gap-3 px-6 py-3 text-start hover:bg-paper" onClick={() => setPanel(r)}>
                  <span className="min-w-0 flex-1"><b>{String(r.name)}</b><small className="block text-muted">{[r.legal_basis, `${fieldLabel(lang, "approved_by")}: ${String(r.approved_by)}`].filter(Boolean).join(" · ")}</small></span>
                  <Badge tone="brass">{String(r.amount)} {choiceLabel(lang, String(r.unit))}{r.working_days ? ` · ${fieldLabel(lang, "working_days")}` : ""}</Badge>
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
      {panel && (
        <Panel title={panel === "new" ? w.new_rule : w.edit_rule} onClose={() => setPanel(null)}>
          <RecordForm entity="deadline_rule" record={panel === "new" ? null : panel} onSaved={() => { setPanel(null); reload(); }}
            onCancel={() => setPanel(null)} onDelete={panel === "new" ? undefined : () => remove(panel.id)} />
        </Panel>
      )}
    </>
  );
}

function Holidays() {
  const { lang, t } = useI18n();
  const w = words[lang];
  const [rows, reload] = useList("holiday", { limit: 2000 });
  const [adding, setAdding] = useState(false);
  const remove = useDelete("holiday", reload);
  const sorted = [...(rows ?? [])].sort((a, b) => String(a.day).localeCompare(String(b.day)));
  return (
    <>
      <p className="mb-5 text-sm text-ink-soft">{w.holidays_intro}</p>
      <SubList title={w.holidays} addLabel={w.new_holiday} adding={adding} setAdding={setAdding}
        form={<RecordForm entity="holiday" compact onSaved={() => { setAdding(false); reload(); }} onCancel={() => setAdding(false)} />}>
        {sorted.length === 0 && !adding && <Empty text={w.no_holidays} />}
        <ul className="divide-y divide-line">
          {sorted.map((h) => (
            <li key={h.id} className="flex items-center gap-3 py-2.5">
              <span className="w-32 text-sm text-ink-soft">{dayText(String(h.day), lang)}</span>
              <span className="flex-1 font-medium">{String(h.name)}</span>
              <button type="button" className="text-sm text-muted hover:text-oxblood" onClick={() => remove(h.id)}>{t.delete}</button>
            </li>
          ))}
        </ul>
      </SubList>
    </>
  );
}

// ---------------------------------------------------------------- inside a matter and on the dashboard

export function MatterHearings({ matterId }: { matterId: string }) {
  const { lang } = useI18n();
  const w = words[lang];
  const [rows, reload] = useList("hearing", { filter: ["matter_id", matterId] });
  const [adding, setAdding] = useState(false);
  const [editing, setEditing] = useState<Rec | null>(null);
  const sorted = [...(rows ?? [])].sort((a, b) => String(b.held_on).localeCompare(String(a.held_on)));
  return (
    <SubList title={w.hearings} addLabel={w.add_hearing} adding={adding} setAdding={setAdding}
      form={<RecordForm entity="hearing" fixed={{ matter_id: matterId }} initial={{ held_on: today() }} hide={["outcome", "status"]} compact
        onSaved={() => { setAdding(false); reload(); }} onCancel={() => setAdding(false)} />}>
      {sorted.length === 0 && !adding && <Empty text={w.nothing} />}
      {editing && (
        <div className="mb-4 rounded-lg border border-line bg-paper/60 p-4">
          <EditRecord kind="hearing" record={editing} onDone={() => { setEditing(null); reload(); }} onCancel={() => setEditing(null)} />
        </div>
      )}
      <ul className="divide-y divide-line">
        {sorted.map((h) => (
          <li key={h.id}>
            <button type="button" className="flex w-full items-center gap-3 py-2.5 text-start" onClick={() => setEditing(h)}>
              <span className="w-28 text-sm text-ink-soft">{dateText(String(h.held_on), lang)}</span>
              <span className="w-12 text-sm tabular-nums text-ink-soft" dir="ltr">{h.at_time ? String(h.at_time) : ""}</span>
              <span className="min-w-0 flex-1">{choiceLabel(lang, String(h.kind))}{h.outcome ? <small className="block truncate text-muted">{String(h.outcome)}</small> : null}</span>
              <Badge tone={h.status === "scheduled" ? "green" : "slate"}>{choiceLabel(lang, String(h.status))}</Badge>
            </button>
          </li>
        ))}
      </ul>
    </SubList>
  );
}

/** A reminder to answer a memorandum: a deadline titled after the memorandum. */
function ReplyReminder({ matterId, onDone, onCancel }: { matterId: string; onDone: () => void; onCancel: () => void }) {
  const { lang, errorText } = useI18n();
  const w = words[lang];
  const [memo, setMemo] = useState("");
  const [received, setReceived] = useState(today());
  const [due, setDue] = useState("");
  const [who, setWho] = useState("");
  const [error, setError] = useState("");
  useEffect(() => { records.get("matter", matterId).then((m) => setWho(String(m?.lead_lawyer ?? ""))).catch(() => {}); }, [matterId]);
  async function save(e: FormEvent) {
    e.preventDefault();
    if (!memo.trim() || !due) { setError(`${!memo.trim() ? w.reply_memo : w.reply_by}: ${validationText(lang, "required")}`); return; }
    try {
      await records.create("deadline", { matter_id: matterId, title: `${w.reply_prefix} ${memo.trim()}`, due_on: due, starts_on: received || null, assignee: who.trim() || null });
      onDone();
    } catch (err) { setError(errorText(asUiError(err))); }
  }
  return (
    <form onSubmit={save} className="grid gap-3 sm:grid-cols-2">
      <div className="sm:col-span-2"><label className="label" htmlFor="rr-memo">{w.reply_memo}</label><input id="rr-memo" className="field" value={memo} placeholder={w.reply_memo_ph} onChange={(e) => setMemo(e.target.value)} maxLength={150} autoFocus /></div>
      <div><label className="label" htmlFor="rr-rec">{w.reply_received}</label><input id="rr-rec" type="date" className="field" value={received} onChange={(e) => setReceived(e.target.value)} /></div>
      <div><label className="label" htmlFor="rr-due">{w.reply_by} <span className="text-red-600">*</span></label><input id="rr-due" type="date" className="field" value={due} onChange={(e) => setDue(e.target.value)} /></div>
      <div className="sm:col-span-2"><label className="label" htmlFor="rr-who">{w.reply_who}</label><input id="rr-who" className="field" value={who} onChange={(e) => setWho(e.target.value)} maxLength={60} /></div>
      <p className="hint sm:col-span-2">{w.reply_hint}</p>
      {error && <p className="error sm:col-span-2">{error}</p>}
      <div className="flex gap-2 sm:col-span-2"><button type="submit" className="btn-primary">{w.reply_save}</button><button type="button" className="btn-ghost" onClick={onCancel}>{w.reply_cancel}</button></div>
    </form>
  );
}

export function MatterDeadlines({ matterId }: { matterId: string }) {
  const { lang } = useI18n();
  const w = words[lang];
  const [rows, reload] = useList("deadline", { filter: ["matter_id", matterId] });
  const [adding, setAdding] = useState(false);
  const [replying, setReplying] = useState(false);
  const sorted = [...(rows ?? [])].sort((a, b) => String(a.due_on).localeCompare(String(b.due_on)));
  return (
    <SubList title={w.deadlines} addLabel={w.add_deadline} adding={adding} setAdding={setAdding}
      form={<DeadlineForm matterId={matterId} onSaved={() => { setAdding(false); reload(); }} onCancel={() => setAdding(false)} />}>
      {!adding && !replying && (
        <button type="button" className="mb-3 inline-flex items-center gap-2 rounded-lg border border-brass/40 bg-brass-soft px-3 py-1.5 text-[13.5px] font-semibold text-brass-3 hover:border-brass" onClick={() => setReplying(true)}>
          <svg viewBox="0 0 24 24" className="h-4 w-4" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"><path d="M12 8v4l3 2" /><circle cx="12" cy="12" r="9" /></svg>
          + {w.reply}
        </button>
      )}
      {replying && <div className="mb-4 rounded-xl border border-brass/30 bg-[#fbf7ec] p-4"><ReplyReminder matterId={matterId} onDone={() => { setReplying(false); reload(); }} onCancel={() => setReplying(false)} /></div>}
      {sorted.length === 0 && !adding && !replying && <Empty text={w.nothing} />}
      <ul className="divide-y divide-line">
        {sorted.map((d) => {
          const done = d.status === "done";
          const late = !done && String(d.due_on) < today();
          return (
            <li key={d.id} className="flex items-center gap-3 py-2.5">
              <input type="checkbox" className="h-4 w-4 accent-brass" checked={done} aria-label={`${w.done}: ${String(d.title)}`}
                onChange={() => records.update("deadline", d.id, { status: done ? "open" : "done" }).then(reload)} />
              <span className={`flex-1 ${done ? "text-[#a49d8f] line-through" : ""}`}>{String(d.title)}{d.assignee ? <small className="block text-muted">{String(d.assignee)}</small> : null}</span>
              <Badge tone={late ? "red" : "slate"}>{dateText(String(d.due_on), lang)}</Badge>
            </li>
          );
        })}
      </ul>
    </SubList>
  );
}

export function UpcomingCard() {
  const { lang } = useI18n();
  const w = words[lang];
  const [items, reload] = useAgenda(14);
  if (!items || items.length === 0) return null;
  return (
    <section className="card mb-6">
      <h2 className="sheet-title mb-3">{w.upcoming}</h2>
      <ul className="divide-y divide-line">
        {items.slice(0, 10).map((i) => <AgendaRow key={i.id} item={i} onOpen={() => {}} openMatter={() => {}} reload={reload} showDate />)}
      </ul>
    </section>
  );
}
