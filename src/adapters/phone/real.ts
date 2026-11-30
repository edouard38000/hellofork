import type { PhoneAdapter, Transport } from "../../contract";

/** The real PhoneAdapter: each method is one core API call (ticket #13 fills the core side). */
export function createPhoneAdapter(t: Transport): PhoneAdapter {
  return {
    start: (address) => t.call("phone.start", address ? { address } : undefined),
    stop: () => t.call("phone.stop"),
    status: () => t.call("phone.status"),
  };
}
