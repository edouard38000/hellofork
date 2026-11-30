// SettingsAdapter: screens import `settings` from here, never real.ts or fake.ts.
import { transport } from "../transport";
import { createSettingsAdapter } from "./real";

export type { Settings, SettingsAdapter, SettingsPatch } from "../../contract";
export { createSettingsAdapter };

export const settings = createSettingsAdapter(transport);
