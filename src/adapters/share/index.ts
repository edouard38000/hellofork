// ShareAdapter (ticket #109): screens import `share` from here, never real.ts or fake.ts.
import { createShareAdapter } from "./real";

export type { ShareAdapter } from "../../contract";
export { createShareAdapter };

export const share = createShareAdapter();
