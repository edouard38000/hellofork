// TEST-ONLY fake: lets automated tests run offline. Never imported by the app or the demo.
import type { GreetingAdapter } from "./index";

export const fakeGreetingAdapter: GreetingAdapter = {
  async getGreeting(name) {
    return { text: `Hello, ${name}!`, from: "fake" };
  },
};
