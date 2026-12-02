// M3: fees, payments and court expenses of a matter, and the office's finances
// (money received, office expenses, what clients still owe). Amounts are free: the
// lawyer types what was agreed, there is no price list.
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useI18n } from "../App";
import { RecordForm } from "../components/RecordForm";
import { today, type Rec } from "../data";
import { dateText, money } from "../format";
import type { Lang } from "../i18n";
import { choiceLabel } from "../labels";
import { Empty, PageHeader, useDelete, useList } from "./Records";

interface Account { fees: number; expenses: number; billable: number; paid: number; remaining: number }
interface Outstanding extends Account { matter_id: string; title: string; client_name: string | null; lead_lawyer: string | null }
interface Overview {
  received: number; office: number; court: number; office_by_kind: [string, number][];
  months: { month: string; received: number; office: number; court: number }[];
  outstanding: Outstanding[]; owed: number;
}

const words: Record<Lang, Record<string, string>> = {
  ar: {
    title: "الأتعاب والمصاريف", fees: "الأتعاب المتفق عليها", payments: "المؤدى", expenses: "المصاريف القضائية",
    agreed: "المتفق عليه", court: "المصاريف القضائية", paid: "المؤدى", remaining: "الباقي", advance: "تسبيق زائد",
    add_fee: "أتعاب", add_payment: "أداء", add_expense: "مصروف", none: "لا شيء بعد.", not_billable: "على حساب المكتب",
    finance: "المالية", finance_sub: "مداخيل المكتب ومصاريفه، وما بقي على الموكلين.", month: "هذا الشهر", last_month: "الشهر الماضي", year: "هذه السنة", custom: "فترة أخرى",
    received: "المداخيل المحصلة", office: "مصاريف المكتب", net: "الصافي", owed: "مستحقات لم تؤد بعد",
    office_expenses: "مصاريف المكتب", add_office: "مصروف المكتب", by_kind: "حسب النوع", outstanding: "ما بقي على الموكلين",
    matter: "الملف", client: "الموكل", lawyer: "المحامي المكلف", months: "حسب الشهر", from: "من", to: "إلى", all_paid: "كل الأتعاب مؤداة.",
  },
  fr: {
    title: "Honoraires et frais", fees: "Honoraires convenus", payments: "Encaissements", expenses: "Frais de justice",
    agreed: "Convenu", court: "Frais de justice", paid: "Payé", remaining: "Reste dû", advance: "Avance en trop",
    add_fee: "Honoraires", add_payment: "Paiement", add_expense: "Frais", none: "Rien pour l'instant.", not_billable: "À la charge du cabinet",
    finance: "Finances", finance_sub: "Recettes et dépenses du cabinet, et ce que les clients doivent encore.", month: "Ce mois-ci", last_month: "Le mois dernier", year: "Cette année", custom: "Autre période",
    received: "Encaissé", office: "Frais du cabinet", net: "Solde", owed: "Restant dû par les clients",
    office_expenses: "Frais du cabinet", add_office: "Frais du cabinet", by_kind: "Par nature", outstanding: "Restant dû par les clients",
    matter: "Dossier", client: "Client", lawyer: "Avocat responsable", months: "Par mois", from: "Du", to: "au", all_paid: "Tous les honoraires sont réglés.",
  },
};

function Figure({ label, value, tone = "navy", hint }: { label: string; value: string; tone?: "navy" | "green" | "red" | "brass"; hint?: string }) {
  const colors = { navy: "text-navy", green: "text-olive", red: "text-oxblood", brass: "text-brass-3" };
  return (
    <div className="rounded-xl border border-line bg-[#fbfaf7] px-4 py-3">
      <p className="text-[12.5px] font-semibold text-muted">{label}</p>
      <p className={`figure mt-1 text-[22px] ${colors[tone]}`} dir="ltr">{value}</p>
      {hint && <p className="mt-0.5 text-[12px] text-muted">{hint}</p>}
    </div>
  );
}

function MoneyList({ title, add, rows, onAdd, render, form, adding }: {
  title: string; add: string; rows: Rec[] | null; onAdd: () => void; render: (r: Rec) => ReactNode; form: ReactNode; adding: boolean;
}) {
  const { lang } = useI18n();
  const w = words[lang];
  return (
    <div>
      <div className="mb-2 flex items-center justify-between">
        <h3 className="text-[15px] font-bold text-navy">{title}</h3>
        {!adding && <button type="button" className="btn-outline h-8 text-[13px]" onClick={onAdd}>+ {add}</button>}
      </div>
      {adding && <div className="mb-3 rounded-xl border border-line bg-paper/60 p-4">{form}</div>}
      {rows?.length === 0 && !adding && <p className="py-2 text-[13.5px] text-muted">{w.none}</p>}
      <ul className="divide-y divide-line">{rows?.map((r) => <li key={r.id} className="flex items-center gap-3 py-2">{render(r)}</li>)}</ul>
    </div>
  );
}

/** The money card of a matter: fees, payments, court expenses and the balance. */
export function MatterMoney({ matterId }: { matterId: string }) {
  const { lang } = useI18n();
  const w = words[lang];
  const [account, setAccount] = useState<Account | null>(null);
  const [fees, reloadFees] = useList("fee", { filter: ["matter_id", matterId], limit: 500 });
  const [payments, reloadPayments] = useList("fee_payment", { filter: ["matter_id", matterId], limit: 2000 });
  const [expenses, reloadExpenses] = useList("court_expense", { filter: ["matter_id", matterId], limit: 2000 });
  const [adding, setAdding] = useState<"" | "fee" | "payment" | "expense">("");
  const loadAccount = useCallback(() => { invoke<Account>("matter_account", { matterId }).then(setAccount).catch(() => {}); }, [matterId]);
  useEffect(loadAccount, [loadAccount]);
  const after = (reload: () => void) => () => { reload(); loadAccount(); };
  const delFee = useDelete("fee", after(reloadFees));
  const delPayment = useDelete("fee_payment", after(reloadPayments));
  const delExpense = useDelete("court_expense", after(reloadExpenses));
  const byDate = (key: string) => (a: Rec, b: Rec) => String(b[key]).localeCompare(String(a[key]));
  const amount = (r: Rec) => <b className="figure w-36 flex-none text-end text-[16px]" dir="ltr">{money(Number(r.money), lang)}</b>;
  const del = (fn: (id: string) => void, id: string) => <button type="button" className="text-[12.5px] text-muted hover:text-oxblood" onClick={() => fn(id)}>✕</button>;
  const saved = (reload: () => void) => () => { setAdding(""); after(reload)(); };

  return (
    <section className="card xl:col-span-2">
      <h2 className="sheet-title mb-4">{w.title}</h2>
      {account && (
        <div className="mb-6 grid gap-3 sm:grid-cols-4">
          <Figure label={w.agreed} value={money(account.fees, lang)} />
          <Figure label={w.court} value={money(account.expenses, lang)} tone="brass" hint={account.expenses !== account.billable ? `${w.not_billable}: ${money(account.expenses - account.billable, lang)}` : undefined} />
          <Figure label={w.paid} value={money(account.paid, lang)} tone="green" />
          <Figure label={account.remaining < 0 ? w.advance : w.remaining} value={money(Math.abs(account.remaining), lang)} tone={account.remaining > 0 ? "red" : "green"} />
        </div>
      )}
      <div className="grid gap-8 lg:grid-cols-3">
        <MoneyList title={w.fees} add={w.add_fee} rows={fees} adding={adding === "fee"} onAdd={() => setAdding("fee")}
          form={<RecordForm entity="fee" fixed={{ matter_id: matterId }} initial={{ agreed_on: today() }} compact onSaved={saved(reloadFees)} onCancel={() => setAdding("")} />}
          render={(r) => <>
            <span className="min-w-0 flex-1"><span className="block truncate text-[14.5px]">{String(r.label)}</span>{r.agreed_on ? <small className="text-muted">{dateText(String(r.agreed_on), lang)}</small> : null}</span>
            {amount(r)}{del(delFee, r.id)}
          </>} />
        <MoneyList title={w.payments} add={w.add_payment} rows={payments && [...payments].sort(byDate("paid_on"))} adding={adding === "payment"} onAdd={() => setAdding("payment")}
          form={<RecordForm entity="fee_payment" fixed={{ matter_id: matterId }} initial={{ paid_on: today() }} compact onSaved={saved(reloadPayments)} onCancel={() => setAdding("")} />}
          render={(r) => <>
            <span className="min-w-0 flex-1"><span className="block text-[14.5px]">{dateText(String(r.paid_on), lang)}</span><small className="text-muted">{[choiceLabel(lang, String(r.method)), r.payer ? String(r.payer) : null].filter(Boolean).join(" · ")}</small></span>
            <span className="text-olive">{amount(r)}</span>{del(delPayment, r.id)}
          </>} />
        <MoneyList title={w.expenses} add={w.add_expense} rows={expenses && [...expenses].sort(byDate("spent_on"))} adding={adding === "expense"} onAdd={() => setAdding("expense")}
          form={<RecordForm entity="court_expense" fixed={{ matter_id: matterId }} initial={{ spent_on: today() }} compact onSaved={saved(reloadExpenses)} onCancel={() => setAdding("")} />}
          render={(r) => <>
            <span className="min-w-0 flex-1"><span className="block text-[14.5px]">{choiceLabel(lang, String(r.kind))}{r.billable === false && <span className="ms-2 text-[12px] text-muted">({w.not_billable})</span>}</span><small className="text-muted">{dateText(String(r.spent_on), lang)}{r.notes ? ` · ${String(r.notes)}` : ""}</small></span>
            {amount(r)}{del(delExpense, r.id)}
          </>} />
      </div>
    </section>
  );
}

// ---------------------------------------------------------------- finance page

const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
function period(kind: string): [string, string] {
  const now = new Date();
  if (kind === "last_month") return [iso(new Date(now.getFullYear(), now.getMonth() - 1, 1)), iso(new Date(now.getFullYear(), now.getMonth(), 0))];
  if (kind === "year") return [`${now.getFullYear()}-01-01`, `${now.getFullYear()}-12-31`];
  return [iso(new Date(now.getFullYear(), now.getMonth(), 1)), iso(new Date(now.getFullYear(), now.getMonth() + 1, 0))];
}

export function FinancePage({ openMatter }: { openMatter: (id: string) => void }) {
  const { lang } = useI18n();
  const w = words[lang];
  const [kind, setKind] = useState("month");
  const [range, setRange] = useState<[string, string]>(period("month"));
  const [data, setData] = useState<Overview | null>(null);
  const [adding, setAdding] = useState(false);
  const [rows, reloadRows] = useList("office_expense", { limit: 5000 });
  const load = useCallback(() => { invoke<Overview>("finance_overview", { from: range[0], to: range[1] }).then(setData).catch(() => {}); }, [range]);
  useEffect(load, [load]);
  const remove = useDelete("office_expense", () => { reloadRows(); load(); });
  const inRange = (rows ?? []).filter((r) => String(r.spent_on) >= range[0] && String(r.spent_on) <= range[1]).sort((a, b) => String(b.spent_on).localeCompare(String(a.spent_on)));
  const pick = (k: string) => { setKind(k); if (k !== "custom") setRange(period(k)); };
  const maxKind = Math.max(1, ...(data?.office_by_kind ?? []).map(([, v]) => v));

  return (
    <>
      <PageHeader title={w.finance} sub={w.finance_sub}
        action={<button type="button" className="btn-primary" onClick={() => setAdding(true)}>+ {w.add_office}</button>} />
      <div className="px-10 pb-12">
        <div className="mb-5 flex flex-wrap items-center gap-3">
          <div className="flex rounded-lg border border-line bg-white p-1" role="group">
            {(["month", "last_month", "year", "custom"] as const).map((k) => (
              <button key={k} type="button" aria-pressed={kind === k} onClick={() => pick(k)}
                className={`rounded-md px-3 py-1 text-[13.5px] font-medium ${kind === k ? "bg-navy text-white" : "text-ink-soft hover:bg-paper"}`}>{w[k]}</button>
            ))}
          </div>
          {kind === "custom" && (
            <span className="flex items-center gap-2 text-[13.5px] text-muted">
              {w.from} <input type="date" className="field w-auto py-1.5" value={range[0]} onChange={(e) => setRange([e.target.value, range[1]])} />
              {w.to} <input type="date" className="field w-auto py-1.5" value={range[1]} onChange={(e) => setRange([range[0], e.target.value])} />
            </span>
          )}
        </div>

        {data && (
          <div className="mb-6 grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
            <div className="card p-5"><p className="eyebrow">{w.received}</p><p className="figure mt-2 text-[28px] text-olive" dir="ltr">{money(data.received, lang)}</p></div>
            <div className="card p-5"><p className="eyebrow">{w.office}</p><p className="figure mt-2 text-[28px] text-oxblood" dir="ltr">{money(data.office, lang)}</p></div>
            <div className="card p-5"><p className="eyebrow">{w.net}</p><p className={`figure mt-2 text-[28px] ${data.received - data.office >= 0 ? "text-navy" : "text-oxblood"}`} dir="ltr">{data.received - data.office < 0 ? "−" : ""}{money(Math.abs(data.received - data.office), lang)}</p><p className="mt-1 text-[12px] text-muted">{w.court}: {money(data.court, lang)}</p></div>
            <div className="card hero relative overflow-hidden border-0 p-5 text-white"><p className="text-[12.5px] font-semibold text-brass-2">{w.owed}</p><p className="figure mt-2 text-[28px]" dir="ltr">{money(data.owed, lang)}</p></div>
          </div>
        )}

        {adding && (
          <div className="card mb-6">
            <h2 className="sheet-title mb-4">{w.add_office}</h2>
            <RecordForm entity="office_expense" initial={{ spent_on: today() }} onSaved={() => { setAdding(false); reloadRows(); load(); }} onCancel={() => setAdding(false)} />
          </div>
        )}

        <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_380px]">
          <section className="card">
            <h2 className="sheet-title mb-3">{w.office_expenses}</h2>
            {inRange.length === 0 && <Empty text={w.none} />}
            <ul className="divide-y divide-line">
              {inRange.map((r) => (
                <li key={r.id} className="flex items-center gap-3 py-2.5">
                  <span className="w-28 flex-none text-[13px] text-muted">{dateText(String(r.spent_on), lang)}</span>
                  <span className="min-w-0 flex-1"><b className="block text-[14.5px] font-semibold">{choiceLabel(lang, String(r.kind))}</b>{r.label ? <small className="text-muted">{String(r.label)}</small> : null}</span>
                  <b className="figure text-[16px]" dir="ltr">{money(Number(r.money), lang)}</b>
                  <button type="button" className="text-[12.5px] text-muted hover:text-oxblood" onClick={() => remove(r.id)}>✕</button>
                </li>
              ))}
            </ul>
          </section>
          <section className="card">
            <h2 className="sheet-title mb-4">{w.by_kind}</h2>
            {(data?.office_by_kind ?? []).length === 0 && <p className="text-[13.5px] text-muted">{w.none}</p>}
            <ul className="flex flex-col gap-3">
              {(data?.office_by_kind ?? []).map(([k, v]) => (
                <li key={k}>
                  <div className="flex justify-between text-[13.5px]"><span>{choiceLabel(lang, k)}</span><b dir="ltr">{money(v, lang)}</b></div>
                  <div className="mt-1 h-2 overflow-hidden rounded-full bg-line/70"><div className="h-full rounded-full bg-gradient-to-l from-brass to-brass-2" style={{ width: `${Math.round((v / maxKind) * 100)}%` }} /></div>
                </li>
              ))}
            </ul>
          </section>
        </div>

        <section className="card mt-6 p-0">
          <h2 className="sheet-title px-6 pt-6 pb-3">{w.outstanding}</h2>
          {data && data.outstanding.length === 0 && <Empty text={w.all_paid} />}
          {data && data.outstanding.length > 0 && (
            <table className="w-full text-sm">
              <thead className="text-muted">
                <tr className="border-y border-line">
                  {[w.matter, w.client, w.lawyer, w.agreed, w.court, w.paid, w.remaining].map((h) => <th key={h} className="eyebrow px-5 py-2.5 text-start">{h}</th>)}
                </tr>
              </thead>
              <tbody className="divide-y divide-line">
                {data.outstanding.map((o) => (
                  <tr key={o.matter_id} className="cursor-pointer" onClick={() => openMatter(o.matter_id)}>
                    <td className="px-5 py-3 font-semibold">{o.title}</td>
                    <td className="px-5 py-3">{o.client_name ?? "—"}</td>
                    <td className="px-5 py-3">{o.lead_lawyer ?? "—"}</td>
                    <td className="px-5 py-3" dir="ltr">{money(o.fees, lang)}</td>
                    <td className="px-5 py-3" dir="ltr">{money(o.billable, lang)}</td>
                    <td className="px-5 py-3 text-olive" dir="ltr">{money(o.paid, lang)}</td>
                    <td className={`px-5 py-3 font-bold ${o.remaining > 0 ? "text-oxblood" : "text-olive"}`} dir="ltr">{money(Math.abs(o.remaining), lang)}{o.remaining < 0 ? ` (${w.advance})` : ""}</td>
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
