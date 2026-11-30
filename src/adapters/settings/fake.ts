// TEST-ONLY fake SettingsAdapter over the shared fixtures. The Pexels key goes in and never comes back.
import type { SettingsAdapter } from "../../contract";
import { type FakeStore, createFakeStore } from "../fixtures";

export function createFakeSettingsAdapter(store: FakeStore = createFakeStore()): SettingsAdapter {
  return {
    get: async () => store.settings,
    update: async (patch) => (store.settings = { ...store.settings, ...patch }),
    setPexelsKey: async (key) => {
      store.pexelsKey = key;
      return (store.settings = { ...store.settings, pexelsKeySet: key !== null && key !== "" });
    },
    openExternal: async (url) => {
      store.opened.push(url);
    },
  };
}
