// CookbookAdapter: screens import `cookbook` from here, never real.ts or fake.ts.
import { transport } from "../transport";
import { createCookbookAdapter } from "./real";

export type { CookbookAdapter, CookbookEntry, CookbookSource, CookbookStatus, Stars } from "../../contract";
export { createCookbookAdapter };

export const cookbook = createCookbookAdapter(transport);
