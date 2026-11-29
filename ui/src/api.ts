// Typed wrappers around the Tauri commands in src-tauri/src/lib.rs.
import { invoke } from "@tauri-apps/api/core";

export type VaultStatus = "not_created" | "locked";
export interface Status { status: VaultStatus; unlocked: boolean; device_id: string | null; user_name: string | null }
export interface VerifyReport { events: number; devices: number; ok: boolean; problem: [string, number, string] | null }
export interface UiError { code: string; detail: string | null }
export interface FirmProfile { name: string; logo: string | null }
export interface License { id: string; licensee: string; seats: number; edition: string; issued: string; expires: string }
export type LicenseStatus =
  | { state: "trial"; days_left: number }
  | { state: "active"; license: License; days_left: number }
  | { state: "grace"; license: License; days_left: number }
  | { state: "expired"; license: License | null }
  | { state: "clock_problem" };

export const api = {
  status: () => invoke<Status>("status"),
  createVault: (password: string, deviceName: string, ownerName: string) => invoke<string>("create_vault", { password, deviceName, ownerName }),
  unlock: (password: string) => invoke<void>("unlock", { password }),
  recover: (recoveryKey: string, newPassword: string) => invoke<void>("recover", { recoveryKey, newPassword }),
  lock: () => invoke<void>("lock"),
  changePassword: (current: string, newPassword: string) => invoke<void>("change_password", { current, newPassword }),
  verifyAudit: () => invoke<VerifyReport>("verify_audit"),
  firmProfile: () => invoke<FirmProfile>("firm_profile"),
  licenseStatus: () => invoke<LicenseStatus>("license_status"),
  activateLicense: (text: string) => invoke<LicenseStatus>("activate_license", { text }),
  setFirmProfile: (name: string, logo: string | null) => invoke<FirmProfile>("set_firm_profile", { name, logo }),
};

export function asUiError(e: unknown): UiError {
  if (e && typeof e === "object" && "code" in e) return e as UiError;
  return { code: "internal", detail: String(e) };
}
