import type { Transport, VideoImportAdapter, WeekId } from "../../contract";

/** The real VideoImportAdapter: each method is one core API call (ticket #12 fills the core side). */
export function createVideoImportAdapter(t: Transport): VideoImportAdapter {
  return {
    start: (url: string, week: WeekId) => t.call("videoImport.start", { url, week }),
    list: () => t.call("videoImport.list"),
  };
}
