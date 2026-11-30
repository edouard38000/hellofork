import { fireEvent, render, screen } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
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
