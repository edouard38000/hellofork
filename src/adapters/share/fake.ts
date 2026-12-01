// TEST-ONLY fake ShareAdapter (ticket #109): keeps what was copied and shared, so a screen test can read it.
import type { ShareAdapter } from "../../contract";
import type { FakeStore } from "../fixtures";

export function createFakeShareAdapter(store: FakeStore): ShareAdapter {
  return {
    copy: async (text) => {
      store.clipboard.push(text);
    },
    share: async (text) => {
      store.shared.push(text);
    },
    canShare: () => true,
  };
}
