// TEST-ONLY: every fake adapter over one shared store. Never imported by the app.
import type { Adapters } from "../contract";
import { createFakeAgentAdapter } from "./agent/fake";
import { type FakeStore, createFakeStore } from "./fixtures";
import { createFakeJobsAdapter } from "./jobs/fake";
import { createFakeMenuAdapter } from "./menu/fake";
import { createFakeOrderAdapter } from "./order/fake";
import { createFakePhoneAdapter } from "./phone/fake";
import { createFakePhotosAdapter } from "./photos/fake";
import { createFakeRecipeAdapter } from "./recipe/fake";
import { createFakeSettingsAdapter } from "./settings/fake";
import { createFakeVideoImportAdapter } from "./video-import/fake";

export function createFakeAdapters(store: FakeStore = createFakeStore()): Adapters & { store: FakeStore } {
  return {
    store,
    agent: createFakeAgentAdapter(store),
    menu: createFakeMenuAdapter(store),
    recipe: createFakeRecipeAdapter(store),
    order: createFakeOrderAdapter(store),
    photos: createFakePhotosAdapter(store),
    videoImport: createFakeVideoImportAdapter(store),
    phone: createFakePhoneAdapter(store),
    settings: createFakeSettingsAdapter(store),
    jobs: createFakeJobsAdapter(store),
  };
}
