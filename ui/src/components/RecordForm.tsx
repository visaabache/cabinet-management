import { useEffect, useState, type FormEvent } from "react";
import { asUiError } from "../api";
import { useI18n } from "../App";
import { contactName, records, useSchema, type Field, type Rec } from "../data";
import { choiceLabel, fieldLabel, validationText } from "../labels";

interface Props {
  entity: string;
  /** Existing record to edit; omit to create. */
  record?: Rec | null;
  /** Values set by the context and not shown (e.g. the matter of a new task). */
  fixed?: Record<string, unknown>;
  /** Fields to leave out of the form. */
  hide?: string[];
  /** Initial values for a new record. */
  initial?: Record<string, unknown>;
  onSaved: (r: Rec) => void;
  onCancel?: () => void;
  onDelete?: () => void;
  compact?: boolean;
}

const WIDE = new Set(["notes", "address", "title", "description"]);

function initialValues(fields: Field[], record: Rec | null | undefined, initial: Record<string, unknown> = {}) {
  const v: Record<string, unknown> = {};
  for (const f of fields) {
    if (record) v[f.name] = record[f.name] ?? (f.type === "bool" ? false : "");
    else v[f.name] = initial[f.name] ?? (f.type === "bool" ? f.default === "1" : f.default ?? "");
  }
  return v;
}

/** Options for reference fields: contacts by name, matters by title. */
function useRefOptions(fields: Field[]) {
  const [opts, setOpts] = useState<Record<string, { id: string; label: string }[]>>({});
  const refs = fields.filter((f) => f.type === "ref").map((f) => (f as { entity: string }).entity);
  const key = refs.join(",");
  useEffect(() => {
    for (const entity of new Set(refs)) {
      records.list(entity, { limit: 2000 }).then((rows) =>
        setOpts((o) => ({ ...o, [entity]: rows.map((r) => ({ id: r.id, label: entity === "contact" ? contactName(r) : String(r.title ?? r.name ?? r.id) })) })));
    }
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  return opts;
}

export function RecordForm({ entity, record, fixed = {}, hide = [], initial, onSaved, onCancel, onDelete, compact }: Props) {
  const { t, lang, errorText } = useI18n();
  const schema = useSchema();
  const fields = (schema?.[entity]?.fields ?? []).filter((f) => !(f.name in fixed) && !hide.includes(f.name));
  const [values, setValues] = useState<Record<string, unknown>>({});
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [general, setGeneral] = useState("");
  const [busy, setBusy] = useState(false);
  const refOptions = useRefOptions(fields);

  useEffect(() => { if (schema) setValues(initialValues(schema[entity].fields, record, initial)); }, [schema, record?.id]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!schema) return null;

  const set = (name: string, value: unknown) => { setValues((v) => ({ ...v, [name]: value })); setErrors((e) => ({ ...e, [name]: "" })); };

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true); setErrors({}); setGeneral("");
    const payload: Record<string, unknown> = { ...fixed };
    for (const f of fields) {
      let v = values[f.name];
      if (f.type === "int" && v !== "" && v != null) v = Number(v);
      if (record && (record[f.name] ?? (f.type === "bool" ? false : "")) === v) continue; // unchanged
      payload[f.name] = v;
    }
    try {
      const saved = record ? await records.update(entity, record.id, payload) : await records.create(entity, payload);
      onSaved(saved);
    } catch (err) {
      const ui = asUiError(err);
      if (ui.code === "validation" && ui.detail) {
        const [field, code] = ui.detail.split(":");
        if (fields.some((f) => f.name === field)) setErrors({ [field]: validationText(lang, code) });
        else setGeneral(`${fieldLabel(lang, field)}: ${validationText(lang, code)}`);
      } else setGeneral(errorText(ui));
    }
    setBusy(false);
  }

  const input = (f: Field) => {
    const v = values[f.name];
    const common = { id: `f-${entity}-${f.name}`, "aria-invalid": !!errors[f.name] || undefined };
    switch (f.type) {
      case "bool":
        return (
          <label className="flex h-[42px] items-center gap-2">
            <input type="checkbox" {...common} checked={!!v} onChange={(e) => set(f.name, e.target.checked)} className="h-4 w-4 accent-brass" />
            {fieldLabel(lang, f.name)}
          </label>
        );
      case "choice":
        return (
          <select {...common} className="field" value={String(v ?? "")} onChange={(e) => set(f.name, e.target.value)}>
            {!f.required && <option value="">—</option>}
            {f.options.map((o) => <option key={o} value={o}>{choiceLabel(lang, o)}</option>)}
          </select>
        );
      case "ref":
        return (
          <select {...common} className="field" value={String(v ?? "")} onChange={(e) => set(f.name, e.target.value)}>
            <option value="">—</option>
            {(refOptions[f.entity] ?? []).map((o) => <option key={o.id} value={o.id}>{o.label}</option>)}
          </select>
        );
      case "long_text":
        return <textarea {...common} className="field min-h-24" value={String(v ?? "")} onChange={(e) => set(f.name, e.target.value)} />;
      case "date":
        return <input {...common} type="date" className="field" value={String(v ?? "")} onChange={(e) => set(f.name, e.target.value)} />;
      case "int":
        return <input {...common} type="number" min={f.min} max={f.max} className="field" value={String(v ?? "")} onChange={(e) => set(f.name, e.target.value)} />;
      default:
        return <input {...common} className="field" dir={["email", "phone", "id_number", "name_latin"].includes(f.name) ? "ltr" : undefined}
          maxLength={f.max} value={String(v ?? "")} onChange={(e) => set(f.name, e.target.value)} />;
    }
  };

  return (
    <form onSubmit={submit} noValidate>
      <div className={`grid gap-x-4 gap-y-3 ${compact ? "" : "sm:grid-cols-2"}`}>
        {fields.map((f) => (
          <div key={f.name} className={WIDE.has(f.name) && !compact ? "sm:col-span-2" : ""}>
            {f.type !== "bool" && (
              <label className="label" htmlFor={`f-${entity}-${f.name}`}>
                {fieldLabel(lang, f.name)}{f.required && <span className="text-red-600"> *</span>}
              </label>
            )}
            {input(f)}
            {errors[f.name] && <p className="mt-1 text-[13px] text-oxblood" role="alert">{errors[f.name]}</p>}
          </div>
        ))}
      </div>
      {general && <p className="error mt-4" role="alert">{general}</p>}
      <div className="mt-5 flex flex-wrap items-center gap-2">
        <button className="btn-dark" disabled={busy}>{record ? t.save : t.add}</button>
        {onCancel && <button type="button" className="btn-ghost" onClick={onCancel}>{t.cancel}</button>}
        <span className="flex-1" />
        {onDelete && <button type="button" className="btn-ghost text-oxblood hover:bg-oxblood-soft" onClick={onDelete}>{t.delete}</button>}
      </div>
    </form>
  );
}
