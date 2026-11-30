import { serviceBaseUrl, serviceMode } from "./env";
import { fakeGreetingAdapter } from "./example/fake";
import { createRealGreetingAdapter } from "./example/real";

test("test mode is the default; live only when asked", () => {
  expect(serviceMode("example", {})).toBe("test");
  expect(serviceMode("example", { VITE_EXAMPLE_MODE: "live" })).toBe("live");
});

test("the base URL follows the mode", () => {
  const env = { VITE_EXAMPLE_TEST_URL: "https://sandbox.test/v1/", VITE_EXAMPLE_LIVE_URL: "https://live.test/v1" };
  expect(serviceBaseUrl("example", env)).toBe("https://sandbox.test/v1");
  expect(serviceBaseUrl("example", { ...env, VITE_EXAMPLE_MODE: "live" })).toBe("https://live.test/v1");
  expect(() => serviceBaseUrl("example", {})).toThrow(/VITE_EXAMPLE_TEST_URL/);
});

test("the real adapter calls the test URL (fetch stubbed, no network)", async () => {
  const fetchMock = vi.fn(async () => new Response(JSON.stringify({ text: "Hi, Ed", from: "sandbox" })));
  vi.stubGlobal("fetch", fetchMock);
  const adapter = createRealGreetingAdapter({ VITE_EXAMPLE_TEST_URL: "https://sandbox.test" });
  await expect(adapter.getGreeting("Ed")).resolves.toEqual({ text: "Hi, Ed", from: "sandbox" });
  expect(fetchMock).toHaveBeenCalledWith("https://sandbox.test/greeting?name=Ed");
  vi.unstubAllGlobals();
});

test("the test-only fake answers offline", async () => {
  await expect(fakeGreetingAdapter.getGreeting("Ed")).resolves.toEqual({ text: "Hello, Ed!", from: "fake" });
});
