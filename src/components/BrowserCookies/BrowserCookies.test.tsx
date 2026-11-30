import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { BrowserCookies } from "./BrowserCookies";

test("off by default; turning it on saves a browser, and it can change or turn off again", async () => {
  const fakes = createFakeAdapters();
  fakes.store.settings = { ...fakes.store.settings, cookieBrowser: null };
  render(
    <AdaptersProvider value={fakes}>
      <BrowserCookies value={null} />
    </AdaptersProvider>,
  );
  const toggle = screen.getByRole("switch", { name: "Use my browser's cookies" });
  expect(toggle).toHaveAttribute("aria-checked", "false");
  expect(screen.queryByLabelText("Browser")).not.toBeInTheDocument();

  fireEvent.click(toggle);
  await waitFor(() => expect(fakes.store.settings.cookieBrowser).toBe("chrome"));
  expect(toggle).toHaveAttribute("aria-checked", "true");

  fireEvent.change(screen.getByLabelText("Browser"), { target: { value: "firefox" } });
  await waitFor(() => expect(fakes.store.settings.cookieBrowser).toBe("firefox"));

  fireEvent.click(toggle);
  await waitFor(() => expect(fakes.store.settings.cookieBrowser).toBe(null));
  expect(screen.queryByLabelText("Browser")).not.toBeInTheDocument();
});
