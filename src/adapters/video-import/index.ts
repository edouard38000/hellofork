// VideoImportAdapter: screens import `videoImport` from here, never real.ts or fake.ts.
import { transport } from "../transport";
import { createVideoImportAdapter } from "./real";

export type { Job, VideoImportAdapter, WeekId } from "../../contract";
export { createVideoImportAdapter };

export const videoImport = createVideoImportAdapter(transport);
