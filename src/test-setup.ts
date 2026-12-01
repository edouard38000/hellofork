import { configure } from "@testing-library/react";
import "@testing-library/jest-dom/vitest";

// Screen tests render whole pages, and role queries over them are slow in jsdom. Under a loaded full run (many
// workers at once) a first render can pass Testing Library's 1 s default, so every wait gets 5 s, once for the whole
// suite (#138). Each test's own limit is `testTimeout` in vite.config.ts.
configure({ asyncUtilTimeout: 5000 });
