// Example adapter: a "greeting" service. Copy this folder for each outside service in an episode.
//
// In an episode, the interface and its types live in src/contract.ts (ticket 1 writes them) and this file
// re-exports them. They sit here only because the template's contract is empty on purpose.

import { createRealGreetingAdapter } from "./real";

export interface Greeting {
  text: string;
  from: string;
}

export interface GreetingAdapter {
  getGreeting(name: string): Promise<Greeting>;
}

// Screens import this: the REAL service, in test mode unless VITE_EXAMPLE_MODE=live.
// Tests never use it; they pass fakeGreetingAdapter (fake.ts) instead.
export const greetingAdapter: GreetingAdapter = createRealGreetingAdapter();
