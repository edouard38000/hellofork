// The contract, checked from the TS side:
// - the shared fixtures match the JSON Schema the Rust core generates (src/data/schemas/contract.schema.json);
// - the real adapters cover every core method, once each, with the names in src/data/fixtures/methods.json;
// - the transports speak the core's wire format (fetch and invoke stubbed, no network, no Tauri);
// - the test-only fakes answer offline from the same fixtures.
import Ajv2020 from "ajv/dist/2020";
import { CORE_METHODS, CoreError, type Adapters, type CoreMethod, type Transport } from "../contract";
import boxJson from "../data/fixtures/box.json";
import jobsJson from "../data/fixtures/jobs.json";
import menuJson from "../data/fixtures/menu.json";
import methodsJson from "../data/fixtures/methods.json";
import orderJson from "../data/fixtures/order-result.json";
import planJson from "../data/fixtures/plan.json";
import recipesJson from "../data/fixtures/recipes.json";
import settingsJson from "../data/fixtures/settings.json";
import weeksJson from "../data/fixtures/weeks.json";
import schemas from "../data/schemas/contract.schema.json";
import { createAgentAdapter } from "./agent";
import { createFakeAdapters } from "./fake";
import { createJobsAdapter } from "./jobs";
import { createMenuAdapter } from "./menu";
import { createOrderAdapter } from "./order";
import { createPhoneAdapter } from "./phone";
import { createPhotosAdapter } from "./photos";
import { createRecipeAdapter } from "./recipe";
import { createSettingsAdapter } from "./settings";
import { createHttpTransport, createTauriTransport, toCoreError } from "./transport";
import { createVideoImportAdapter } from "./video-import";
import { invoke } from "@tauri-apps/api/core";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  convertFileSrc: (p: string) => `asset://localhost/${p}`,
}));

describe("fixtures match the Rust JSON Schema", () => {
  const ajv = new Ajv2020({ strict: false, validateFormats: false, allErrors: true });
  const all = schemas as Record<string, object>;
  const check = (type: string, value: unknown) => {
    const validate = ajv.compile(all[type]);
    const ok = validate(value);
    expect(ok, `${type}: ${ajv.errorsText(validate.errors)}`).toBe(true);
  };

  it("has a schema for every shared type", () => {
    for (const t of ["Plan", "Recipe", "RecipeDraft", "Menu", "MenuDraft", "Box", "OrderResult", "Settings", "WeekSummary", "Job", "CoreError"]) {
      expect(all[t], t).toBeTruthy();
    }
  });

  it("validates every fixture", () => {
    for (const r of recipesJson) check("Recipe", r);
    check("Menu", menuJson);
    check("Plan", planJson);
    check("Box", boxJson);
    check("OrderResult", orderJson);
    check("Settings", settingsJson);
    for (const w of weeksJson) check("WeekSummary", w);
    for (const j of jobsJson) check("Job", j);
  });

  it("rejects a Recipe the Agent got wrong", () => {
    const validate = ajv.compile(all.RecipeDraft);
    const { id: _id, photo: _photo, origin: _origin, createdAt: _createdAt, ...draft } = recipesJson[0];
    expect(validate(draft)).toBe(true);
    expect(validate({ ...draft, difficulty: "spicy" })).toBe(false);
    expect(validate({ ...draft, steps: undefined })).toBe(false);
  });
});

/** Calls every method of every real adapter through the given transport. */
async function callEverything(t: Transport) {
  const a: Adapters = {
    agent: createAgentAdapter(t),
    menu: createMenuAdapter(t),
    recipe: createRecipeAdapter(t),
    order: createOrderAdapter(t),
    photos: createPhotosAdapter(t),
    videoImport: createVideoImportAdapter(t),
    phone: createPhoneAdapter(t),
    settings: createSettingsAdapter(t),
    jobs: createJobsAdapter(t),
  };
  const w = "2026-W49";
  const r = "r_honey_garlic_chicken";
  await a.agent.detectAll();
  await a.agent.detect("claude");
  await a.agent.install("codex");
  await a.agent.signIn("gemini");
  await a.agent.checkInstacart("claude");
  await a.agent.listStores("claude", "94110");
  await a.settings.get();
  await a.settings.update({ postalCode: "94110" });
  await a.settings.setPexelsKey(null);
  await a.settings.openExternal("https://example.com");
  await a.menu.getPlan();
  await a.menu.savePlan(planJson as never);
  await a.menu.listWeeks();
  await a.menu.getMenu(w);
  await a.menu.writeMenu(w);
  await a.menu.setPicks(w, [r]);
  await a.menu.swapCard(w, r);
  await a.menu.listPastWeeks();
  await a.menu.addToWeek(r, "2026-W50");
  await a.menu.markOrdered(w, true);
  await a.recipe.get(r);
  await a.recipe.write(r);
  await a.recipe.scale(r, 4);
  await a.recipe.markCooked(r, w, true);
  await a.recipe.keepAwake(true);
  await a.order.getBox(w);
  await a.order.setPantry(w, "honey|tbsp", false);
  await a.order.setChecked(w, "honey|tbsp", true);
  await a.order.start(w);
  await a.order.answer("j_order_w49", "keep_items");
  await a.order.getResult(w);
  await a.order.storeList(w);
  await a.photos.find("honey garlic chicken");
  await a.videoImport.start("https://www.youtube.com/shorts/sample00001", w);
  await a.videoImport.list();
  await a.videoImport.addToBox(r, w, null);
  await a.phone.start();
  await a.phone.stop();
  await a.phone.status();
  await a.jobs.get("j_menu_w50");
}

function recorder() {
  const calls: { method: CoreMethod; args?: Record<string, unknown> }[] = [];
  const t: Transport = {
    call: async (method, args) => {
      calls.push({ method, args });
      return null as never;
    },
    fileUrl: (p) => p,
  };
  return { t, calls };
}

describe("real adapters", () => {
  it("cover every core method once, in the shared order", async () => {
    const { t, calls } = recorder();
    await callEverything(t);
    expect(calls.map((c) => c.method)).toEqual([...CORE_METHODS]);
    expect(methodsJson.methods).toEqual([...CORE_METHODS]);
    for (const m of methodsJson.desktopOnly) expect(CORE_METHODS).toContain(m);
  });

  it("send named arguments in camelCase", async () => {
    const { t, calls } = recorder();
    await callEverything(t);
    const args = new Map(calls.map((c) => [c.method, c.args]));
    expect(args.get("agent.listStores")).toEqual({ kind: "claude", postalCode: "94110" });
    expect(args.get("menu.swapCard")).toEqual({ week: "2026-W49", recipeId: "r_honey_garlic_chicken" });
    expect(args.get("order.setPantry")).toEqual({ week: "2026-W49", lineId: "honey|tbsp", pantry: false });
    expect(args.get("order.answer")).toEqual({ jobId: "j_order_w49", answer: "keep_items" });
    expect(args.get("settings.setPexelsKey")).toEqual({ key: null });
    expect(args.get("videoImport.addToBox")).toEqual({ recipeId: "r_honey_garlic_chicken", week: "2026-W49", swapOut: null });
    expect(args.get("menu.markOrdered")).toEqual({ week: "2026-W49", ordered: true });
    expect(args.get("menu.listWeeks")).toBeUndefined();
  });

  it("resolve photo sources: remote url, or a data-folder file through the transport", () => {
    const p = createPhotosAdapter({ call: async () => null as never, fileUrl: (path) => `file-route/${path}` });
    const [remote, , frame] = recipesJson;
    expect(p.src(remote.photo as never)).toBe(remote.photo.url);
    expect(p.src(frame.photo as never)).toBe("file-route/photos/r_lemon_butter_salmon.jpg");
  });
});

describe("transports", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("HTTP: POST /api/<method> with the pairing token, JSON in and out", async () => {
    const fetchMock = vi.fn(async (_url: string, _init: RequestInit) => new Response(JSON.stringify(menuJson), { status: 200 }));
    vi.stubGlobal("fetch", fetchMock);
    const t = createHttpTransport({ baseUrl: "http://192.168.1.20:47321/", token: "tok" });
    await expect(createMenuAdapter(t).getMenu("2026-W49")).resolves.toEqual(menuJson);
    expect(fetchMock).toHaveBeenCalledWith("http://192.168.1.20:47321/api/menu.getMenu", {
      method: "POST",
      headers: { "Content-Type": "application/json", Authorization: "Bearer tok" },
      body: JSON.stringify({ week: "2026-W49" }),
    });
    expect(t.fileUrl("photos/r 1.jpg")).toBe("http://192.168.1.20:47321/files/photos/r%201.jpg?token=tok");
  });

  it("HTTP: the core's error comes back as a CoreError", async () => {
    vi.stubGlobal("fetch", vi.fn(async () => new Response(JSON.stringify({ code: "not_built_yet", message: "menu.getMenu is not built yet" }), { status: 501 })));
    const err = await createMenuAdapter(createHttpTransport({ token: null }))
      .getMenu("2026-W49")
      .catch((e: unknown) => e);
    expect(err).toBeInstanceOf(CoreError);
    expect(err).toMatchObject({ code: "not_built_yet", message: "menu.getMenu is not built yet" });
  });

  it("HTTP: a refused token and a dead network say what happened", async () => {
    vi.stubGlobal("fetch", vi.fn(async () => new Response("", { status: 401 })));
    await expect(createPhoneAdapter(createHttpTransport({ token: "old" })).status()).rejects.toMatchObject({ code: "unauthorized" });
    vi.stubGlobal("fetch", vi.fn(async () => Promise.reject(new TypeError("Failed to fetch"))));
    await expect(createPhoneAdapter(createHttpTransport({ token: "old" })).status()).rejects.toMatchObject({ code: "upstream" });
  });

  it("Tauri: invoke core_call { method, args }, errors mapped", async () => {
    const mocked = vi.mocked(invoke);
    mocked.mockResolvedValueOnce(planJson);
    const t = createTauriTransport({ dataDir: "/data/" });
    await expect(createMenuAdapter(t).getPlan()).resolves.toEqual(planJson);
    expect(mocked).toHaveBeenLastCalledWith("core_call", { method: "menu.getPlan", args: null });
    mocked.mockRejectedValueOnce({ code: "agent_not_installed", message: "Install Claude Code first." });
    await expect(createAgentAdapter(t).checkInstacart("claude")).rejects.toMatchObject({ code: "agent_not_installed" });
    expect(t.fileUrl("photos/a.jpg")).toBe("asset://localhost//data/photos/a.jpg");
  });

  it("maps anything thrown to a CoreError", () => {
    expect(toCoreError(new Error("boom"))).toMatchObject({ code: "internal", message: "boom" });
    expect(toCoreError({ code: "made_up", message: "x" })).toMatchObject({ code: "internal" });
  });
});

describe("test-only fakes", () => {
  it("answer from the fixtures and keep state across adapters", async () => {
    const f = createFakeAdapters();
    const menu = await f.menu.getMenu("2026-W49");
    expect(menu.cards).toHaveLength(4);
    await expect(f.menu.setPicks("2026-W49", menu.cards.map((c) => c.id))).rejects.toMatchObject({ code: "invalid" });
    expect((await f.recipe.scale("r_honey_garlic_chicken", 4)).people).toBe(4);
    expect(await f.recipe.get("r_steak_fajita_bowls")).toBeNull();
    const card = await f.recipe.markCooked("r_honey_garlic_chicken", "2026-W49", true);
    expect(card.cooked).toBe(true);
    expect((await f.menu.getMenu("2026-W49")).cards[0].cooked).toBe(true);
  });

  it("run an Order through the cart question", async () => {
    const f = createFakeAdapters();
    const job = await f.order.start("2026-W49");
    expect(job.status).toBe("waiting_for_you");
    expect(job.question?.itemCount).toBe(2);
    const done = await f.order.answer(job.id, "keep_items");
    expect(done.status).toBe("done");
    expect((await f.jobs.get(job.id)).orderId).toBe("o_2026_w49");
    expect((await f.order.storeList("2026-W49")).items.every((i) => i.searchUrl.startsWith("https://www.instacart.com/"))).toBe(true);
  });

  it("keep the Pexels key write-only", async () => {
    const f = createFakeAdapters();
    const s = await f.settings.setPexelsKey("secret");
    expect(s.pexelsKeySet).toBe(true);
    expect(JSON.stringify(s)).not.toContain("secret");
  });

  it("stream Menu cards through a writing job", async () => {
    const f = createFakeAdapters();
    const job = await f.menu.writeMenu("2026-W51");
    expect((await f.menu.getMenu("2026-W51")).status).toBe("writing");
    expect((await f.jobs.get(job.id)).kind).toBe("menu");
    await expect(f.jobs.get("nope")).rejects.toBeInstanceOf(CoreError);
  });
});
