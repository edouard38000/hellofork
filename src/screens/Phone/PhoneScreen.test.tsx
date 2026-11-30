import { fireEvent, render, screen } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { createFakePhoneAdapter } from "../../adapters/phone/fake";
import { PhoneScreen } from "./PhoneScreen";

test("opening the screen starts the companion and shows its QR code and link", async () => {
  const a = createFakeAdapters();
  render(
    <AdaptersProvider value={a}>
      <PhoneScreen />
    </AdaptersProvider>,
  );
  const qr = await screen.findByRole("img", { name: /QR code/ });
  expect(qr.querySelector("svg")).not.toBeNull();
  expect(screen.getByText("http://192.168.1.20:47321/?token=fake-token")).toBeInTheDocument();
  expect((await a.phone.status()).running).toBe(true);
});

test("the link can be stopped and turned back on", async () => {
  const a = createFakeAdapters();
  render(
    <AdaptersProvider value={a}>
      <PhoneScreen />
    </AdaptersProvider>,
  );
  fireEvent.click(await screen.findByRole("button", { name: "Stop the phone link" }));
  expect(await screen.findByText(/The phone link is off/)).toBeInTheDocument();
  expect((await a.phone.status()).running).toBe(false);
  fireEvent.click(screen.getByRole("button", { name: /Turn the phone link on/ }));
  expect(await screen.findByRole("img", { name: /QR code/ })).toBeInTheDocument();
});

test("with several network addresses the person picks the one their phone is on", async () => {
  const a = createFakeAdapters();
  render(
    <AdaptersProvider value={a}>
      <PhoneScreen />
    </AdaptersProvider>,
  );
  const picker = (await screen.findByLabelText(/Network address/)) as HTMLSelectElement;
  expect(picker.value).toBe("192.168.1.20");
  expect(Array.from(picker.options).map((o) => o.value)).toEqual(["192.168.1.20", "10.0.0.7"]);
  fireEvent.change(picker, { target: { value: "10.0.0.7" } });
  expect(await screen.findByText("http://10.0.0.7:47321/?token=fake-token")).toBeInTheDocument();
  expect((await a.phone.status()).address).toBe("10.0.0.7");
});

test("with one network address there is nothing to pick", async () => {
  const a = createFakeAdapters();
  const one = { ...a, phone: createFakePhoneAdapter(a.store, ["192.168.1.20"]) };
  render(
    <AdaptersProvider value={one}>
      <PhoneScreen />
    </AdaptersProvider>,
  );
  expect(await screen.findByText("http://192.168.1.20:47321/?token=fake-token")).toBeInTheDocument();
  expect(screen.queryByLabelText(/Network address/)).toBeNull();
});
