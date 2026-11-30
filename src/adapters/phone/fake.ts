// TEST-ONLY fake PhoneAdapter: a companion on a made-up LAN address.
import type { PhoneAdapter } from "../../contract";
import { type FakeStore, createFakeStore } from "../fixtures";

const QR = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect width="8" height="8" fill="#fff"/><rect width="3" height="3" fill="#000"/></svg>';

export function createFakePhoneAdapter(store: FakeStore = createFakeStore()): PhoneAdapter {
  return {
    start: async () => (store.companion = { running: true, url: "http://192.168.1.20:47321/?token=fake-token", token: "fake-token", qrSvg: QR }),
    stop: async () => (store.companion = { running: false, url: null, token: null, qrSvg: null }),
    status: async () => store.companion,
  };
}
