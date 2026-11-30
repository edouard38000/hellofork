// TEST-ONLY fake PhoneAdapter: a companion on a made-up LAN address.
import type { PhoneAdapter } from "../../contract";
import { type FakeStore, createFakeStore } from "../fixtures";

const QR = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect width="8" height="8" fill="#fff"/><rect width="3" height="3" fill="#000"/></svg>';

/** The fake computer's addresses, best first: Wi-Fi, then Ethernet. `addresses` replaces them (one: no choice). */
export function createFakePhoneAdapter(store: FakeStore = createFakeStore(), addresses: string[] = ["192.168.1.20", "10.0.0.7"]): PhoneAdapter {
  return {
    start: async (address) => {
      if (address !== undefined && !addresses.includes(address)) throw { code: "invalid", message: `${address} is not one of this computer's network addresses.` };
      const ip = address ?? (store.companion.running && store.companion.address ? store.companion.address : addresses[0]);
      return (store.companion = { running: true, url: `http://${ip}:47321/?token=fake-token`, token: "fake-token", qrSvg: QR, address: ip, addresses });
    },
    stop: async () => (store.companion = { running: false, url: null, token: null, qrSvg: null, address: null, addresses: [] }),
    status: async () => store.companion,
  };
}
