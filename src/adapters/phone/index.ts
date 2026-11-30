// PhoneAdapter: screens import `phone` from here, never real.ts or fake.ts.
import { transport } from "../transport";
import { createPhoneAdapter } from "./real";

export type { Companion, PhoneAdapter } from "../../contract";
export { createPhoneAdapter };

export const phone = createPhoneAdapter(transport);
