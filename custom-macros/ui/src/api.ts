import { invoke } from "@tauri-apps/api/core";
import type { EngineStatus, OpenWindow, PickResult, Profile, ProfileList, Validation } from "./types";

export const api = {
  status: () => invoke<EngineStatus | null>("engine_status"),
  toggle: () => invoke<EngineStatus | null>("engine_toggle"),
  reload: () => invoke<void>("engine_reload"),
  pick: () => invoke<PickResult | null>("pick_point"),
  cancelPick: () => invoke<void>("cancel_pick"),
  startEngine: () => invoke<void>("start_engine"),
  list: () => invoke<ProfileList>("list_profiles"),
  validate: (profile: Profile) => invoke<Validation>("validate_profile", { profile }),
  save: (file: string | null, profile: Profile) => invoke<string>("save_profile", { file, profile }),
  remove: (file: string) => invoke<void>("delete_profile", { file }),
  openDir: () => invoke<void>("open_profiles_dir"),
  windows: () => invoke<OpenWindow[]>("list_windows"),
};

export function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return JSON.stringify(e);
}
