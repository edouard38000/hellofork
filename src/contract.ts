// The shared contract for this episode. EMPTY ON PURPOSE: writing it is ticket 1's job.
//
// Ticket 1 fills in, and then freezes:
//   1. the screen list: `export type ScreenId = "..." | "..."` and `export const screens: ScreenId[]`
//   2. the data shapes: one exported type per thing the app shows (a Profile, a Card, a Lesson...),
//      named with the words in GLOSSARY.md
//   3. every adapter interface the other tickets need: one per outside service (payments, auth, AI, email...),
//      `export interface <Service>Adapter { ... }` plus the types it takes and returns. src/adapters/<service>/
//      implements it: real.ts (test mode by default) for the app, fake.ts for tests only. See src/adapters/README.md.
//
// Before freezing: check every ticket's asks against this file. Each thing a ticket must show or do has to be
// reachable from these types and adapter methods.
//
// Once ticket 1 has merged, every other ticket imports from here and doesn't change it.
// A change after the freeze goes through the orchestrator (see docs/STATUS.md).

export {};
