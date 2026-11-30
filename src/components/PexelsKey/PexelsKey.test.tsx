import { fireEvent, render, screen } from "@testing-library/react";
import { AdaptersProvider } from "../../adapters";
import { createFakeAdapters } from "../../adapters/fake";
import { createFakeStore } from "../../adapters/fixtures";
import { PEXELS_KEY_PAGE, PexelsKey } from "./PexelsKey";

function setup(keySet = false) {
  const store = createFakeStore();
  const onSaved = vi.fn();
  render(
    <AdaptersProvider value={createFakeAdapters(store)}>
      <PexelsKey keySet={keySet} onSaved={onSaved} />
    </AdaptersProvider>,
  );
  return { store, onSaved };
}

test("saves a pasted key, then shows only that a key is saved", async () => {
  const { store, onSaved } = setup();
  expect(screen.getByText("Using Openverse")).toBeInTheDocument();
  const input = screen.getByLabelText("Pexels API key");
  expect(input).toHaveAttribute("type", "password");
  fireEvent.change(input, { target: { value: "  my-key  " } });
  fireEvent.click(screen.getByRole("button", { name: "Save key" }));

  expect(await screen.findByText("Pexels key saved")).toBeInTheDocument();
  expect(store.pexelsKey).toBe("my-key");
  expect(onSaved).toHaveBeenCalledWith(expect.objectContaining({ pexelsKeySet: true }));
  expect(input).toHaveValue("");
  expect(document.body.textContent).not.toContain("my-key");
});

test("removes a saved key", async () => {
  const { store } = setup(true);
  fireEvent.click(screen.getByRole("button", { name: "Remove key" }));
  expect(await screen.findByText("Using Openverse")).toBeInTheDocument();
  expect(store.pexelsKey).toBeNull();
});

test("links to Pexels to get a free key", () => {
  const { store } = setup();
  fireEvent.click(screen.getByRole("button", { name: /Get a free key/ }));
  expect(store.opened).toEqual([PEXELS_KEY_PAGE]);
});
