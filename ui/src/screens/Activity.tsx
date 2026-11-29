import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { useI18n } from "../App";
import type { Lang } from "../i18n";

interface LogEntry {
  at: number; action: string; actor_id: string; actor_name: string | null; device_id: string; device_name: string | null;
  device_seq: number; entity: string | null; entity_id: string | null; record_label: string | null;
}

const words: Record<Lang, Record<string, string>> = {
  ar: {
    create: "إضافة", update: "تعديل", delete: "حذف",
    contact: "شخص", matter: "ملف", matter_party: "طرف في ملف", task: "مهمة", time_entry: "وقت مصروف", conflict_check: "فحص تعارض المصالح",
    "vault.created": "إعداد البرنامج على هذا الجهاز", "session.unlocked": "فتح البرنامج", "session.locked": "قفل البرنامج",
    "vault.password_changed": "تغيير كلمة المرور", "firm.profile_updated": "تعديل معلومات المكتب", "vault.recovered": "استرجاع بمفتاح الاسترجاع", "license.activated": "تفعيل مفتاح الاشتراك", "backup.created": "نسخة احتياطية", "backup.settings_changed": "تعديل إعدادات النسخ الاحتياطية",
    when: "التاريخ والوقت", who: "المستخدم", computer: "الجهاز", what: "العملية", record: "العنصر", more: "عرض المزيد",
    title: "سجل العمليات", sub: "كل تعديل مسجل باسم من قام به، ووقته، والجهاز الذي تم منه. لا يمكن تعديل هذا السجل.",
    history: "سجل التعديلات", deleted: "عنصر محذوف",
  },
  fr: {
    create: "Ajout", update: "Modification", delete: "Suppression",
    contact: "personne", matter: "dossier", matter_party: "partie au dossier", task: "tâche", time_entry: "temps passé", conflict_check: "vérification de conflit",
    "vault.created": "Configuration du logiciel sur cet ordinateur", "session.unlocked": "Ouverture du logiciel", "session.locked": "Verrouillage",
    "vault.password_changed": "Changement de mot de passe", "firm.profile_updated": "Modification du profil du cabinet", "vault.recovered": "Récupération par clé", "license.activated": "Activation de la clé d'abonnement", "backup.created": "Sauvegarde", "backup.settings_changed": "Modification des réglages de sauvegarde",
    when: "Date et heure", who: "Utilisateur", computer: "Ordinateur", what: "Opération", record: "Élément", more: "Afficher plus",
    title: "Journal d'activité", sub: "Chaque modification est inscrite avec son auteur, l'heure et l'ordinateur utilisé. Ce journal ne peut pas être modifié.",
    history: "Historique des modifications", deleted: "élément supprimé",
  },
};

function describe(e: LogEntry, w: Record<string, string>) {
  if (w[e.action]) return w[e.action];
  const [entity, op] = e.action.split(".");
  return `${w[op] ?? op} · ${w[entity] ?? entity}`;
}

/** Short computer code: the end of the device id, which differs between computers. */
const shortId = (id: string) => id.replace(/-/g, "").slice(-6).toUpperCase();

export function ActivityLog({ entityId, embedded }: { entityId?: string; embedded?: boolean }) {
  const { lang } = useI18n();
  const w = words[lang];
  const [rows, setRows] = useState<LogEntry[]>([]);
  const [more, setMore] = useState(false);
  const pageSize = embedded ? 15 : 100;

  const load = (before?: number) =>
    invoke<LogEntry[]>("activity_log", { query: { entity_id: entityId ?? null, limit: pageSize, before: before ?? null } }).then((page) => {
      setRows((r) => (before ? [...r, ...page] : page));
      setMore(page.length === pageSize);
    });
  useEffect(() => { load(); }, [entityId]); // eslint-disable-line react-hooks/exhaustive-deps

  const fmt = new Intl.DateTimeFormat(lang === "ar" ? "ar-MA" : "fr-MA", { dateStyle: "medium", timeStyle: "medium" });

  const table = (
    <div className="overflow-x-auto">
      <table className="w-full text-sm">
        <thead className="text-slate-500">
          <tr className="border-b border-line">
            {["when", "who", "computer", "what", "record"].map((k) => <th key={k} className="px-4 py-2.5 text-start font-semibold">{w[k]}</th>)}
          </tr>
        </thead>
        <tbody className="divide-y divide-line">
          {rows.map((e) => (
            <tr key={`${e.device_id}-${e.device_seq}`}>
              <td className="whitespace-nowrap px-4 py-2.5 tabular-nums">{fmt.format(new Date(e.at))}</td>
              <td className="px-4 py-2.5 font-medium">{e.actor_name ?? e.actor_id}</td>
              <td className="px-4 py-2.5">
                {e.device_name ?? "—"}
                <small className="ms-1.5 rounded bg-slate-100 px-1.5 py-0.5 font-mono text-[11px] text-slate-600" title={e.device_id} dir="ltr">{shortId(e.device_id)}</small>
              </td>
              <td className="px-4 py-2.5">{describe(e, w)}</td>
              <td className="px-4 py-2.5 text-slate-600">{e.entity ? (e.record_label ?? <i>{w.deleted}</i>) : "—"}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {more && (
        <div className="p-3 text-center">
          <button type="button" className="btn-outline h-9" onClick={() => load(rows[rows.length - 1]?.at)}>{w.more}</button>
        </div>
      )}
    </div>
  );

  if (embedded) {
    return (
      <section className="card p-0 xl:col-span-2">
        <h2 className="px-6 pt-5 pb-3 text-lg font-bold">{w.history}</h2>
        {table}
      </section>
    );
  }
  return (
    <>
      <header className="sticky top-0 z-10 border-b border-line bg-paper/85 px-8 py-4 backdrop-blur">
        <h1 className="text-xl font-bold">{w.title}</h1>
        <p className="text-sm text-slate-500">{w.sub}</p>
      </header>
      <div className="p-8"><div className="card p-0">{table}</div></div>
    </>
  );
}
