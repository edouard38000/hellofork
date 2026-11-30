import type { Settings, SettingsAdapter, SettingsPatch, Transport } from "../../contract";

/** The real SettingsAdapter: each method is one core API call (ticket #3, #5, #6, #12 fills the core side). */
export function createSettingsAdapter(t: Transport): SettingsAdapter {
  return {
    get: () => t.call("settings.get"),
    update: (patch: SettingsPatch) => t.call("settings.update", { patch }),
    setPexelsKey: (key: string | null) => t.call("settings.setPexelsKey", { key }),
    openExternal: (url: string) => t.call("settings.openExternal", { url }),
  };
}
