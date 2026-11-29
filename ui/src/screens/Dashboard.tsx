// Home page: today's date in both calendars, the agenda as a timeline (missed
// deadlines first), the firm's figures as a short ledger, and the tasks due.
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { useI18n } from "../App";
import { records, type Rec } from "../data";
import { dateText, dayText, daysFromToday, todayBoth } from "../format";
import type { Lang } from "../i18n";
import { choiceLabel } from "../labels";
import { PageHeader } from "./Records";

type Go = (page: "clients" | "matters" | "tasks" | "calendar") => void;
interface AgendaItem {
  kind: "hearing" | "deadline"; id: string; day: string; at_time: string | null; title: string;
  matter_id: string; matter_title: string; status: string; court: string | null; assignee: string | null; overdue: boolean;
}

const words: Record<Lang, Record<string, string>> = {
  ar: {
    morning: "صباح الخير", evening: "مساء الخير", agenda: "جدول الأعمال", next14: "الأيام الأربعة عشر القادمة",
    missed: "آجال فاتت", today: "اليوم", tomorrow: "غداً", nothing: "لا جلسات ولا آجال في الأيام القادمة.",
    deadline: "أجل", ledger: "المكتب في أرقام", clients: "موكل", open: "ملف مفتوح", tasks: "مهمة للإنجاز",
    due: "مهام قريبة", no_tasks: "لا مهام بتاريخ قريب.", all: "عرض الكل", late: "متأخرة",
    local: "معطياتكم محفوظة على هذا الحاسوب ومشفرة، وتعمل بدون إنترنت.",
  },
  fr: {
    morning: "Bonjour", evening: "Bonsoir", agenda: "Agenda", next14: "Les quatorze prochains jours",
    missed: "Délais dépassés", today: "Aujourd'hui", tomorrow: "Demain", nothing: "Aucune audience ni aucun délai dans les jours à venir.",
    deadline: "Délai", ledger: "Le cabinet en chiffres", clients: "clients", open: "dossiers ouverts", tasks: "tâches à faire",
    due: "Tâches proches", no_tasks: "Aucune tâche à échéance proche.", all: "Tout voir", late: "en retard",
    local: "Vos données restent sur cet ordinateur, chiffrées, et fonctionnent sans Internet.",
  },
};

const isoToday = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};
const plusDays = (iso: string, n: number) => {
  const d = new Date(`${iso}T12:00:00`);
  d.setDate(d.getDate() + n);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

export function Dashboard({ go, openMatter, userName }: { go: Go; openMatter: (id: string) => void; userName: string }) {
  const { lang } = useI18n();
  const w = words[lang];
  const [agenda, setAgenda] = useState<AgendaItem[] | null>(null);
  const [counts, setCounts] = useState<[number, number, number] | null>(null);
  const [tasks, setTasks] = useState<Rec[]>([]);

  const load = useCallback(() => {
    const from = isoToday();
    invoke<AgendaItem[]>("agenda", { from, to: plusDays(from, 14), today: from }).then(setAgenda).catch(() => setAgenda([]));
    Promise.all([
      records.list("contact", { filter: ["is_client", true], limit: 5000 }),
      records.list("matter", { filter: ["status", "open"], limit: 5000 }),
      records.list("task", { filter: ["status", "todo"], limit: 5000 }),
    ]).then(([c, m, t]) => {
      setCounts([c.length, m.length, t.length]);
      setTasks(t.filter((x) => x.due_on).sort((a, b) => String(a.due_on).localeCompare(String(b.due_on))).slice(0, 6));
    }).catch(() => {});
  }, []);
  useEffect(load, [load]);

  const { gregorian, hijri } = todayBoth(lang);
  const hour = new Date().getHours();
  const name = userName.trim();
  const greeting = `${hour < 13 ? w.morning : w.evening}${name ? (lang === "ar" ? "، " : ", ") + name : ""}`;

  const missed = (agenda ?? []).filter((i) => i.overdue);
  const byDay = new Map<string, AgendaItem[]>();
  for (const i of (agenda ?? []).filter((i) => !i.overdue)) byDay.set(i.day, [...(byDay.get(i.day) ?? []), i]);
  const dayLabel = (iso: string) => {
    const n = daysFromToday(iso);
    return n === 0 ? w.today : n === 1 ? w.tomorrow : dayText(iso, lang);
  };

  return (
    <>
      <PageHeader eyebrow={<>{gregorian}{hijri && <span className="text-[#a49d8f]"> · {hijri}</span>}</>} title={greeting} />
      <div className="grid gap-x-12 gap-y-10 px-10 pb-12 xl:grid-cols-[minmax(0,1fr)_320px]">
        <section>
          <div className="mb-4 flex items-baseline justify-between border-b border-navy/80 pb-2">
            <h2 className="sheet-title">{w.agenda}</h2>
            <button type="button" className="text-[13.5px] font-semibold text-muted hover:text-navy" onClick={() => go("calendar")}>{w.all} {lang === "ar" ? "←" : "→"}</button>
          </div>
          {missed.length > 0 && (
            <div className="mb-6">
              <p className="eyebrow mb-1 !text-oxblood">{w.missed}</p>
              <ul>{missed.map((i) => <Row key={i.id} item={i} w={w} lang={lang} openMatter={openMatter} showDate />)}</ul>
            </div>
          )}
          {agenda && byDay.size === 0 && missed.length === 0 && <p className="py-8 text-[15px] text-muted">{w.nothing}</p>}
          {[...byDay].map(([day, list]) => (
            <div key={day} className="mb-6">
              <p className={`eyebrow mb-1 ${daysFromToday(day) === 0 ? "!text-navy" : ""}`}>{dayLabel(day)}{daysFromToday(day) > 1 ? "" : <span className="font-normal text-muted"> · {dateText(day, lang)}</span>}</p>
              <ul>{list.map((i) => <Row key={i.id} item={i} w={w} lang={lang} openMatter={openMatter} />)}</ul>
            </div>
          ))}
        </section>

        <aside className="flex flex-col gap-10">
          <section>
            <h2 className="sheet-title mb-1 border-b border-navy/80 pb-2">{w.ledger}</h2>
            <ul>
              {([[counts?.[0], w.clients, "clients"], [counts?.[1], w.open, "matters"], [counts?.[2], w.tasks, "tasks"]] as const).map(([n, label, page]) => (
                <li key={page} className="border-b border-line">
                  <button type="button" onClick={() => go(page)} className="flex w-full items-baseline gap-3 py-3 text-start hover:text-brass">
                    <span className="figure w-14 text-[34px]">{n ?? "·"}</span>
                    <span className="text-[14.5px] text-ink-soft">{label}</span>
                  </button>
                </li>
              ))}
            </ul>
          </section>
          <section>
            <div className="mb-1 flex items-baseline justify-between border-b border-navy/80 pb-2">
              <h2 className="sheet-title">{w.due}</h2>
              <button type="button" className="text-[13.5px] font-semibold text-muted hover:text-navy" onClick={() => go("tasks")}>{w.all} {lang === "ar" ? "←" : "→"}</button>
            </div>
            {tasks.length === 0 && <p className="py-4 text-[14px] text-muted">{w.no_tasks}</p>}
            <ul>
              {tasks.map((task) => {
                const late = daysFromToday(String(task.due_on)) < 0;
                return (
                  <li key={task.id} className="flex items-start gap-3 border-b border-line py-2.5">
                    <input type="checkbox" className="mt-1 h-4 w-4" aria-label={String(task.title)}
                      onChange={() => records.update("task", task.id, { status: "done" }).then(load)} />
                    <span className="min-w-0 flex-1">
                      <span className="block text-[14.5px] leading-snug">{String(task.title)}</span>
                      <small className={`text-[12.5px] ${late ? "font-semibold text-oxblood" : "text-muted"}`}>
                        {dateText(String(task.due_on), lang)}{late ? ` · ${w.late}` : ""}{task.assignee ? ` · ${String(task.assignee)}` : ""}
                      </small>
                    </span>
                  </li>
                );
              })}
            </ul>
          </section>
          <p className="flex items-start gap-2 text-[13px] leading-relaxed text-muted">
            <svg viewBox="0 0 24 24" className="mt-0.5 h-4 w-4 flex-none" fill="none" stroke="currentColor" strokeWidth="1.8"><rect x="4" y="11" width="16" height="10" rx="2" /><path d="M8 11V7a4 4 0 0 1 8 0v4" /></svg>
            {w.local}
          </p>
        </aside>
      </div>
    </>
  );
}

function Row({ item, w, lang, openMatter, showDate }: { item: AgendaItem; w: Record<string, string>; lang: Lang; openMatter: (id: string) => void; showDate?: boolean }) {
  const isDeadline = item.kind === "deadline";
  const muted = item.status === "postponed" || item.status === "cancelled" || item.status === "done";
  return (
    <li className="grid grid-cols-[64px_minmax(0,1fr)_auto] items-baseline gap-4 border-b border-line py-3">
      <span className={`figure text-[19px] ${item.overdue ? "text-oxblood" : "text-navy"}`}>
        {isDeadline ? <span className="font-sans text-[12.5px] font-semibold tracking-[0.02em]">{w.deadline}</span> : <span className="ltr">{item.at_time ?? "—"}</span>}
      </span>
      <button type="button" className="min-w-0 text-start" onClick={() => openMatter(item.matter_id)}>
        <span className={`block truncate text-[15px] font-semibold ${muted ? "text-muted line-through decoration-1" : ""}`}>
          {isDeadline ? item.title : choiceLabel(lang, item.title)}
          <span className="font-normal text-ink-soft"> — {item.matter_title}</span>
        </span>
        <small className="block truncate text-[13px] text-muted">
          {[showDate ? dateText(item.day, lang) : null, item.court, item.assignee].filter(Boolean).join(" · ")}
        </small>
      </button>
      {!isDeadline && muted && <span className="text-[12.5px] text-muted">{choiceLabel(lang, item.status)}</span>}
    </li>
  );
}
