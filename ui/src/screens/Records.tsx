import { useCallback, useEffect, useState, type ReactNode } from "react";
import { asUiError } from "../api";
import { useI18n } from "../App";
import { RecordForm } from "../components/RecordForm";
import { contactName, records, today, type ListQuery, type Rec } from "../data";
import { choiceLabel, fieldLabel } from "../labels";
import { ActivityLog } from "./Activity";
import { MatterDeadlines, MatterHearings, UpcomingCard } from "./Calendar";
import { MatterDocuments } from "./Documents";
import { MatterDrafts } from "./Drafts";
import { MatterMoney } from "./Money";
import { dateText } from "../format";

// ---------------------------------------------------------------- shared pieces

export function PageHeader({ title, sub, action, eyebrow }: { title: string; sub?: string; action?: ReactNode; eyebrow?: ReactNode }) {
  return (
    <header className="px-10 pt-9 pb-7">
      <div className="flex items-end gap-6">
        <div className="min-w-0 flex-1">
          {eyebrow && <p className="mb-1.5 text-[12.5px] font-semibold tracking-[0.02em] text-brass-3">{eyebrow}</p>}
          <h1 className="display text-[36px] leading-tight text-navy">{title}</h1>
          {sub && <p className="mt-1.5 max-w-2xl text-[14.5px] leading-relaxed text-muted">{sub}</p>}
        </div>
        {action && <div className="flex flex-none items-center gap-2 pb-1">{action}</div>}
      </div>
      <div className="mt-6 h-px bg-gradient-to-l from-brass/50 via-line to-transparent rtl:bg-gradient-to-l ltr:bg-gradient-to-r" />
    </header>
  );
}

export function useList(entity: string, query: ListQuery) {
  const [rows, setRows] = useState<Rec[] | null>(null);
  const key = JSON.stringify(query);
  const reload = useCallback(() => { records.list(entity, query).then(setRows).catch(() => setRows([])); }, [entity, key]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(reload, [reload]);
  return [rows, reload] as const;
}

function SearchBox({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const { t } = useI18n();
  return (
    <div className="relative min-w-56 flex-1">
      <svg viewBox="0 0 24 24" className="pointer-events-none absolute inset-y-0 start-3 my-auto h-[18px] w-[18px] text-[#a49d8f]" fill="none" stroke="currentColor" strokeWidth="1.8"><circle cx="11" cy="11" r="7" /><path d="M21 21l-4.3-4.3" /></svg>
      <input type="search" className="field ps-10" placeholder={t.search} value={value} onChange={(e) => onChange(e.target.value)} aria-label={t.search} />
    </div>
  );
}

export function Panel({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  const { t } = useI18n();
  useEffect(() => {
    const esc = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", esc);
    return () => window.removeEventListener("keydown", esc);
  }, [onClose]);
  return (
    <div className="fixed inset-0 z-30 flex justify-end bg-navy/25" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <aside className="h-full w-full max-w-xl overflow-y-auto border-s border-line bg-sheet px-8 py-7 shadow-[0_0_60px_-20px_rgba(17,26,36,.45)]" role="dialog" aria-label={title}>
        <div className="mb-6 flex items-center justify-between border-b border-line pb-4">
          <h2 className="display text-[24px]">{title}</h2>
          <button type="button" className="btn-ghost h-9 w-9 p-0" onClick={onClose} aria-label={t.close}>✕</button>
        </div>
        {children}
      </aside>
    </div>
  );
}

export function Empty({ text }: { text: string }) {
  return <p className="px-4 py-10 text-center text-[14.5px] text-muted">{text}</p>;
}

/** A status: a small coloured dot and a word, not a pill. */
export function Badge({ children, tone = "slate" }: { children: ReactNode; tone?: "slate" | "green" | "brass" | "red" }) {
  const tones = {
    slate: "bg-[#eef0f3] text-ink-soft [--dot:#8a94a3]",
    green: "bg-olive-soft text-olive [--dot:var(--color-olive)]",
    brass: "bg-brass-soft text-brass-3 [--dot:var(--color-brass)]",
    red: "bg-oxblood-soft text-oxblood [--dot:var(--color-oxblood)]",
  };
  return (
    <span className={`inline-flex flex-none items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[12.5px] font-semibold whitespace-nowrap ${tones[tone]}`}>
      <span className="h-1.5 w-1.5 rounded-full bg-[var(--dot)]" />{children}
    </span>
  );
}

export function useDelete(entity: string, after: () => void) {
  const { t, errorText } = useI18n();
  return async (id: string) => {
    if (!window.confirm(t.confirm_delete)) return;
    try { await records.remove(entity, id); after(); }
    catch (err) { window.alert(errorText(asUiError(err))); }
  };
}

const minutesText = (m: number, t: { hours_short: string; minutes_short: string }) =>
  `${Math.floor(m / 60)} ${t.hours_short} ${String(m % 60).padStart(2, "0")} ${t.minutes_short}`;

// ---------------------------------------------------------------- clients

export function Clients({ openMatter }: { openMatter: (id: string) => void }) {
  const { t, lang } = useI18n();
  const [search, setSearch] = useState("");
  const [onlyClients, setOnlyClients] = useState(true);
  const [rows, reload] = useList("contact", { search, filter: onlyClients ? ["is_client", true] : undefined });
  const [panel, setPanel] = useState<Rec | "new" | null>(null);
  const remove = useDelete("contact", () => { setPanel(null); reload(); });

  return (
    <>
      <PageHeader title={t.clients_title} sub={t.clients_sub}
        action={<button type="button" className="btn-primary" onClick={() => setPanel("new")}>+ {t.new_contact}</button>} />
      <div className="px-10 pb-12">
        <div className="mb-4 flex flex-wrap items-center gap-3">
          <SearchBox value={search} onChange={setSearch} />
          <label className="flex items-center gap-2 text-sm">
            <input type="checkbox" className="h-4 w-4 accent-brass" checked={onlyClients} onChange={(e) => setOnlyClients(e.target.checked)} />
            {t.only_clients}
          </label>
        </div>
        <div className="card p-0">
          {rows && rows.length === 0 && <Empty text={search ? t.no_results : t.no_records} />}
          <ul className="divide-y divide-line">
            {rows?.map((c) => (
              <li key={c.id}>
                <button type="button" onClick={() => setPanel(c)} className="flex w-full items-center gap-4 px-5 py-3.5 text-start hover:bg-paper">
                  <span className="display grid h-10 w-10 flex-none place-items-center rounded-md border border-line-strong text-[19px] text-ink-soft">{contactName(c).slice(0, 1)}</span>
                  <span className="min-w-0 flex-1">
                    <b className="block truncate">{contactName(c)}</b>
                    <small className="text-muted">
                      {[c.name_ar && c.name_latin ? c.name_latin : null, c.phone, c.city].filter(Boolean).join(" · ") || choiceLabel(lang, String(c.kind))}
                    </small>
                  </span>
                  {c.is_client ? <Badge tone="brass">{choiceLabel(lang, "client")}</Badge> : null}
                </button>
              </li>
            ))}
          </ul>
        </div>
      </div>
      {panel && (
        <Panel title={panel === "new" ? t.new_contact : contactName(panel)} onClose={() => setPanel(null)}>
          <RecordForm entity="contact" record={panel === "new" ? null : panel} initial={{ is_client: onlyClients }}
            onSaved={() => { setPanel(null); reload(); }} onCancel={() => setPanel(null)}
            onDelete={panel === "new" ? undefined : () => remove(panel.id)} />
          {panel !== "new" && <ClientMatters clientId={panel.id} openMatter={openMatter} />}
        </Panel>
      )}
    </>
  );
}

function ClientMatters({ clientId, openMatter }: { clientId: string; openMatter: (id: string) => void }) {
  const { t, lang } = useI18n();
  const [rows] = useList("matter", { filter: ["client_id", clientId] });
  if (!rows?.length) return null;
  return (
    <section className="mt-8 border-t border-line pt-5">
      <h3 className="mb-3 font-bold">{t.contact_matters}</h3>
      <ul className="space-y-2">
        {rows.map((m) => (
          <li key={m.id}>
            <button type="button" className="flex w-full items-center justify-between rounded-md border border-line px-4 py-2.5 text-start hover:bg-paper" onClick={() => openMatter(m.id)}>
              <span>{String(m.title)}</span>
              <Badge tone={m.status === "open" ? "green" : "slate"}>{choiceLabel(lang, String(m.status))}</Badge>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

// ---------------------------------------------------------------- matters

export function Matters({ openId, onOpen }: { openId: string | null; onOpen: (id: string | null) => void }) {
  const { t, lang } = useI18n();
  const [search, setSearch] = useState("");
  const [status, setStatus] = useState<string>("open");
  const [rows, reload] = useList("matter", { search, filter: status ? ["status", status] : undefined });
  const [creating, setCreating] = useState(false);

  if (openId) return <MatterDetail id={openId} onBack={() => { onOpen(null); reload(); }} />;

  return (
    <>
      <PageHeader title={t.matters_title} sub={t.matters_sub}
        action={<button type="button" className="btn-primary" onClick={() => setCreating(true)}>+ {t.new_matter}</button>} />
      <div className="px-10 pb-12">
        <div className="mb-4 flex flex-wrap items-center gap-3">
          <SearchBox value={search} onChange={setSearch} />
          <div className="flex rounded-md border border-line bg-sheet p-1" role="group">
            {["open", "pending", "closed", ""].map((s) => (
              <button key={s || "all"} type="button" aria-pressed={status === s} onClick={() => setStatus(s)}
                className={`rounded px-3 py-1 text-[13.5px] font-medium ${status === s ? "bg-navy text-white" : "text-ink-soft hover:bg-paper"}`}>
                {s ? choiceLabel(lang, s) : t.all}
              </button>
            ))}
          </div>
        </div>
        <div className="card p-0">
          {rows && rows.length === 0 && <Empty text={search ? t.no_results : t.no_records} />}
          {rows && rows.length > 0 && (
            <table className="w-full text-sm">
              <thead className="text-muted">
                <tr className="border-b border-line text-start">
                  {["title", "client_id", "lead_lawyer", "court", "status"].map((k) => (
                    <th key={k} className="eyebrow px-5 py-2.5 text-start">{fieldLabel(lang, k)}</th>
                  ))}
                </tr>
              </thead>
              <tbody className="divide-y divide-line">
                {rows.map((m) => (
                  <tr key={m.id} className="cursor-pointer hover:bg-paper" onClick={() => onOpen(m.id)}>
                    <td className="px-5 py-3.5"><b className="text-[15px]">{String(m.title)}</b>{m.reference ? <small className="ms-2 text-muted">{String(m.reference)}</small> : null}</td>
                    <td className="px-5 py-3">{String(m.client_name ?? "—")}</td>
                    <td className="px-5 py-3">{m.lead_lawyer ? String(m.lead_lawyer) : "—"}{m.practice_area ? <small className="block text-muted">{choiceLabel(lang, String(m.practice_area))}</small> : null}</td>
                    <td className="px-5 py-3">{String(m.court ?? "—")}{m.court_file_no ? <small className="block text-muted" dir="ltr">{String(m.court_file_no)}</small> : null}</td>
                    <td className="px-5 py-3"><Badge tone={m.status === "open" ? "green" : m.status === "pending" ? "brass" : "slate"}>{choiceLabel(lang, String(m.status))}</Badge></td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </div>
      {creating && (
        <Panel title={t.new_matter} onClose={() => setCreating(false)}>
          <RecordForm entity="matter" initial={{ opened_on: today() }} hide={["closed_on"]}
            onSaved={(m) => { setCreating(false); onOpen(m.id); }} onCancel={() => setCreating(false)} />
        </Panel>
      )}
    </>
  );
}

function MatterDetail({ id, onBack }: { id: string; onBack: () => void }) {
  const { t, lang } = useI18n();
  const [matter, setMatter] = useState<Rec | null>(null);
  const [editing, setEditing] = useState(false);
  const load = useCallback(() => { records.get("matter", id).then(setMatter); }, [id]);
  useEffect(load, [load]);
  const remove = useDelete("matter", onBack);

  if (!matter) return null;
  return (
    <>
      <PageHeader title={String(matter.title)} sub={[matter.reference, matter.court, matter.court_file_no].filter(Boolean).join(" · ") || undefined}
        action={<button type="button" className="btn-outline" onClick={onBack}>{t.back_to_list}</button>} />
      <div className="grid gap-6 px-10 pb-12 xl:grid-cols-[1fr_1fr]">
        <section className="card">
          <div className="mb-4 flex items-center justify-between">
            <h2 className="sheet-title">{t.matter_info}</h2>
            {!editing && <button type="button" className="btn-outline h-9" onClick={() => setEditing(true)}>{t.edit}</button>}
          </div>
          {editing ? (
            <RecordForm entity="matter" record={matter} onSaved={(m) => { setMatter(m); setEditing(false); }}
              onCancel={() => setEditing(false)} onDelete={() => remove(matter.id)} />
          ) : (
            <dl className="grid grid-cols-2 gap-x-4 gap-y-3 text-sm">
              {([["client_id", matter.client_name], ["practice_area", matter.practice_area && choiceLabel(lang, String(matter.practice_area))],
                 ["status", choiceLabel(lang, String(matter.status))], ["lead_lawyer", matter.lead_lawyer], ["court", matter.court],
                 ["court_file_no", matter.court_file_no], ["opened_on", matter.opened_on && dateText(String(matter.opened_on), lang)], ["closed_on", matter.closed_on && dateText(String(matter.closed_on), lang)]] as [string, unknown][])
                .map(([k, v]) => (
                  <div key={k} className="border-b border-line pb-2"><dt className="eyebrow">{fieldLabel(lang, k)}</dt><dd className="mt-0.5 text-[15px] font-medium">{v ? String(v) : "—"}</dd></div>
                ))}
              {matter.notes ? <div className="col-span-2"><dt className="text-muted">{fieldLabel(lang, "notes")}</dt><dd className="whitespace-pre-wrap">{String(matter.notes)}</dd></div> : null}
            </dl>
          )}
        </section>
        <Parties matterId={id} />
        <MatterMoney matterId={id} />
        <MatterHearings matterId={id} />
        <MatterDeadlines matterId={id} />
        <MatterDrafts matterId={id} />
        <MatterDocuments matterId={id} />
        <Tasks matterId={id} />
        <TimeEntries matterId={id} />
        <ActivityLog entityId={id} embedded />
      </div>
    </>
  );
}

export function SubList({ title, addLabel, children, form, adding, setAdding }: {
  title: string; addLabel: string; children: ReactNode; form: ReactNode; adding: boolean; setAdding: (v: boolean) => void;
}) {
  return (
    <section className="card">
      <div className="mb-4 flex items-center justify-between">
        <h2 className="sheet-title">{title}</h2>
        {!adding && <button type="button" className="btn-outline h-9" onClick={() => setAdding(true)}>+ {addLabel}</button>}
      </div>
      {adding && <div className="mb-5 rounded-lg border border-line bg-paper/60 p-4">{form}</div>}
      {children}
    </section>
  );
}

function Parties({ matterId }: { matterId: string }) {
  const { t, lang } = useI18n();
  const [rows, reload] = useList("matter_party", { filter: ["matter_id", matterId] });
  const [adding, setAdding] = useState(false);
  const remove = useDelete("matter_party", reload);
  return (
    <SubList title={t.parties} addLabel={t.add_party} adding={adding} setAdding={setAdding}
      form={<RecordForm entity="matter_party" fixed={{ matter_id: matterId }} compact onSaved={() => { setAdding(false); reload(); }} onCancel={() => setAdding(false)} />}>
      {rows?.length === 0 && !adding && <Empty text={t.no_records} />}
      <ul className="divide-y divide-line">
        {rows?.map((p) => (
          <li key={p.id} className="flex items-center justify-between py-2.5">
            <span><b>{String(p.contact_name ?? "—")}</b> <Badge tone={p.role === "adverse" || p.role === "adverse_counsel" ? "red" : "slate"}>{choiceLabel(lang, String(p.role))}</Badge></span>
            <button type="button" className="text-sm text-muted hover:text-oxblood" onClick={() => remove(p.id)}>{t.delete}</button>
          </li>
        ))}
      </ul>
    </SubList>
  );
}

function TaskRow({ task, reload, showMatter }: { task: Rec; reload: () => void; showMatter?: boolean }) {
  const { t, lang } = useI18n();
  const done = task.status === "done";
  const overdue = !done && typeof task.due_on === "string" && task.due_on < today();
  const toggle = () => records.update("task", task.id, { status: done ? "todo" : "done" }).then(reload);
  return (
    <li className="flex items-center gap-3 py-2.5">
      <input type="checkbox" className="h-4 w-4 accent-brass" checked={done} onChange={toggle} aria-label={String(task.title)} />
      <span className="min-w-0 flex-1">
        <span className={done ? "text-[#a49d8f] line-through" : ""}>{String(task.title)}</span>
        {showMatter && task.matter_title ? <small className="block truncate text-muted">{String(task.matter_title)}</small> : null}
      </span>
      {task.assignee ? <small className="text-muted">{String(task.assignee)}</small> : null}
      {task.due_on ? <Badge tone={overdue ? "red" : "slate"}>{overdue ? `${t.overdue} · ` : ""}{dateText(String(task.due_on), lang)}</Badge> : null}
    </li>
  );
}

function Tasks({ matterId }: { matterId: string }) {
  const { t } = useI18n();
  const [rows, reload] = useList("task", { filter: ["matter_id", matterId] });
  const [adding, setAdding] = useState(false);
  return (
    <SubList title={t.tasks} addLabel={t.add_task} adding={adding} setAdding={setAdding}
      form={<RecordForm entity="task" fixed={{ matter_id: matterId }} hide={["status", "notes"]} compact onSaved={() => { setAdding(false); reload(); }} onCancel={() => setAdding(false)} />}>
      {rows?.length === 0 && !adding && <Empty text={t.no_records} />}
      <ul className="divide-y divide-line">{rows?.map((task) => <TaskRow key={task.id} task={task} reload={reload} />)}</ul>
    </SubList>
  );
}

function TimeEntries({ matterId }: { matterId: string }) {
  const { t, lang } = useI18n();
  const [rows, reload] = useList("time_entry", { filter: ["matter_id", matterId] });
  const [adding, setAdding] = useState(false);
  const remove = useDelete("time_entry", reload);
  const total = (rows ?? []).reduce((sum, r) => sum + Number(r.minutes ?? 0), 0);
  return (
    <SubList title={t.time} addLabel={t.add_time} adding={adding} setAdding={setAdding}
      form={<RecordForm entity="time_entry" fixed={{ matter_id: matterId }} initial={{ work_date: today() }} compact onSaved={() => { setAdding(false); reload(); }} onCancel={() => setAdding(false)} />}>
      {rows?.length === 0 && !adding && <Empty text={t.no_records} />}
      <ul className="divide-y divide-line">
        {rows?.map((r) => (
          <li key={r.id} className="flex items-center gap-3 py-2.5">
            <small className="w-24 text-muted">{dateText(String(r.work_date), lang)}</small>
            <span className="flex-1">{String(r.description ?? "")}</span>
            <b className="tabular-nums">{minutesText(Number(r.minutes), t)}</b>
            <button type="button" className="text-sm text-muted hover:text-oxblood" onClick={() => remove(r.id)}>{t.delete}</button>
          </li>
        ))}
      </ul>
      {total > 0 && <p className="mt-3 border-t border-line pt-3 text-end font-bold">{t.total}: {minutesText(total, t)}</p>}
    </SubList>
  );
}

// ---------------------------------------------------------------- all tasks

export function AllTasks() {
  const { t, lang } = useI18n();
  const [search, setSearch] = useState("");
  const [status, setStatus] = useState("todo");
  const [rows, reload] = useList("task", { search, filter: status ? ["status", status] : undefined });
  const [adding, setAdding] = useState(false);
  return (
    <>
      <PageHeader title={t.tasks_title} sub={t.tasks_sub}
        action={<button type="button" className="btn-primary" onClick={() => setAdding(true)}>+ {t.add_task}</button>} />
      <div className="px-10 pb-12">
        <div className="mb-4 flex flex-wrap items-center gap-3">
          <SearchBox value={search} onChange={setSearch} />
          <select className="field w-auto" value={status} onChange={(e) => setStatus(e.target.value)} aria-label={t.tasks}>
            <option value="todo">{choiceLabel(lang, "todo")}</option>
            <option value="done">{choiceLabel(lang, "done")}</option>
            <option value="">{t.all}</option>
          </select>
        </div>
        <div className="card">
          {rows?.length === 0 && <Empty text={t.no_records} />}
          <ul className="divide-y divide-line">{rows?.map((task) => <TaskRow key={task.id} task={task} reload={reload} showMatter />)}</ul>
        </div>
      </div>
      {adding && (
        <Panel title={t.add_task} onClose={() => setAdding(false)}>
          <RecordForm entity="task" hide={["status"]} onSaved={() => { setAdding(false); reload(); }} onCancel={() => setAdding(false)} />
        </Panel>
      )}
    </>
  );
}

// ---------------------------------------------------------------- dashboard

export function Overview({ go }: { go: (page: "clients" | "matters" | "tasks") => void }) {
  const { t } = useI18n();
  const [clients] = useList("contact", { filter: ["is_client", true], limit: 2000 });
  const [open] = useList("matter", { filter: ["status", "open"], limit: 2000 });
  const [todo, reload] = useList("task", { filter: ["status", "todo"], limit: 2000 });
  const upcoming = (todo ?? []).filter((x) => x.due_on).sort((a, b) => String(a.due_on).localeCompare(String(b.due_on))).slice(0, 8);
  const stat = (label: string, n: number | undefined, page: "clients" | "matters" | "tasks") => (
    <button type="button" onClick={() => go(page)} className="card flex items-center justify-between p-5 text-start hover:border-brass">
      <span className="text-ink-soft">{label}</span><b className="text-3xl tabular-nums">{n ?? "…"}</b>
    </button>
  );
  return (
    <div className="max-w-5xl px-10 pb-12">
      <div className="mb-6 grid gap-4 sm:grid-cols-3">
        {stat(t.stats_clients, clients?.length, "clients")}
        {stat(t.stats_matters, open?.length, "matters")}
        {stat(t.stats_tasks, todo?.length, "tasks")}
      </div>
      <UpcomingCard />
      <section className="card">
        <h2 className="sheet-title mb-3">{t.upcoming_tasks}</h2>
        {upcoming.length === 0 && <Empty text={t.no_records} />}
        <ul className="divide-y divide-line">{upcoming.map((task) => <TaskRow key={task.id} task={task} reload={reload} showMatter />)}</ul>
      </section>
    </div>
  );
}
