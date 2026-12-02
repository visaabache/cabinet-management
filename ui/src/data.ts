// Records API (src-tauri record_* commands) and the shared schema.
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

export type Rec = Record<string, unknown> & { id: string; updated_hlc: string };
export type FieldKind =
  | { type: "text"; max: number } | { type: "long_text" } | { type: "json"; max: number } | { type: "int"; min: number; max: number }
  | { type: "money"; max: number } | { type: "bool" } | { type: "date" } | { type: "choice"; options: string[] } | { type: "ref"; entity: string };
export type Field = FieldKind & { name: string; required: boolean; default?: string };
export interface Entity { name: string; fields: Field[] }
export interface ListQuery { search?: string; filter?: [string, unknown]; limit?: number }

export const records = {
  list: (entity: string, query: ListQuery = {}) => invoke<Rec[]>("record_list", { entity, query }),
  get: (entity: string, id: string) => invoke<Rec | null>("record_get", { entity, id }),
  create: (entity: string, values: Record<string, unknown>) => invoke<Rec>("record_create", { entity, values }),
  update: (entity: string, id: string, changes: Record<string, unknown>) => invoke<Rec>("record_update", { entity, id, changes }),
  remove: (entity: string, id: string) => invoke<void>("record_delete", { entity, id }),
};

let schemaCache: Promise<Entity[]> | null = null;
export function useSchema(): Record<string, Entity> | null {
  const [schema, setSchema] = useState<Record<string, Entity> | null>(null);
  useEffect(() => {
    schemaCache ??= invoke<Entity[]>("schema");
    schemaCache.then((list) => setSchema(Object.fromEntries(list.map((e) => [e.name, e]))));
  }, []);
  return schema;
}

/** Display name of a contact: Arabic first, then Latin. */
export const contactName = (c: Rec | undefined | null) =>
  (c?.name_ar as string) || (c?.name_latin as string) || "—";

/** Today's date in the computer's local time zone, as YYYY-MM-DD. */
export const today = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};
