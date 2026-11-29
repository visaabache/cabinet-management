// Typed wrappers around the Tauri commands in src-tauri/src/lib.rs.
import { invoke } from "@tauri-apps/api/core";

export type VaultStatus = "not_created" | "locked";
export interface Status { status: VaultStatus; unlocked: boolean; device_id: string | null; user_name: string | null }
export interface VerifyReport { events: number; devices: number; ok: boolean; problem: [string, number, string] | null }
export interface UiError { code: string; detail: string | null }
export interface FirmProfile { name: string; logo: string | null }

export const api = {
  status: () => invoke<Status>("status"),
  createVault: (password: string, deviceName: string, ownerName: string) => invoke<string>("create_vault", { password, deviceName, ownerName }),
  unlock: (password: string) => invoke<void>("unlock", { password }),
  recover: (recoveryKey: string, newPassword: string) => invoke<void>("recover", { recoveryKey, newPassword }),
  lock: () => invoke<void>("lock"),
  changePassword: (current: string, newPassword: string) => invoke<void>("change_password", { current, newPassword }),
  verifyAudit: () => invoke<VerifyReport>("verify_audit"),
  firmProfile: () => invoke<FirmProfile>("firm_profile"),
  setFirmProfile: (name: string, logo: string | null) => invoke<FirmProfile>("set_firm_profile", { name, logo }),
};

export function asUiError(e: unknown): UiError {
  if (e && typeof e === "object" && "code" in e) return e as UiError;
  return { code: "internal", detail: String(e) };
}
