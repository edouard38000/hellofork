// TEST-ONLY fake SettingsAdapter over the shared fixtures.
import type { SettingsAdapter } from "../../contract";
import { type FakeStore, createFakeStore } from "../fixtures";

export function createFakeSettingsAdapter(store: FakeStore = createFakeStore()): SettingsAdapter {
  return {
    get: async () => store.settings,
    update: async (patch) => (store.settings = { ...store.settings, ...patch }),
    openExternal: async (url) => {
      store.opened.push(url);
    },
  };
}
