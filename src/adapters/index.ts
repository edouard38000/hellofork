// Every adapter, for screens. Screens import from here (or a service's index.ts), never real.ts or fake.ts.
// Tests wrap a screen in <AdaptersProvider value={createFakeAdapters()}> (src/adapters/fake.ts).
import { createContext, createElement, useContext, type ReactNode } from "react";
import type { Adapters } from "../contract";
import { agent } from "./agent";
import { cookbook } from "./cookbook";
import { jobs } from "./jobs";
import { menu } from "./menu";
import { order } from "./order";
import { phone } from "./phone";
import { recipe } from "./recipe";
import { settings } from "./settings";
import { share } from "./share";
import { videoImport } from "./video-import";

export { isPhone } from "./transport";

export const adapters: Adapters = { agent, menu, recipe, order, videoImport, phone, settings, jobs, cookbook, share };

const AdaptersContext = createContext<Adapters>(adapters);

export function AdaptersProvider({ value, children }: { value: Adapters; children: ReactNode }) {
  return createElement(AdaptersContext.Provider, { value }, children);
}

/** The adapters a screen uses: the real ones, or the fakes a test provided. */
export function useAdapters(): Adapters {
  return useContext(AdaptersContext);
}
