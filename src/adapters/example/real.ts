// The real implementation, used by the app and the demo. Test (sandbox) mode by default; live only when
// VITE_EXAMPLE_MODE=live. Settings are read when a call is made, so importing this never needs a network or keys.
import { serviceBaseUrl, type Env } from "../env";
import type { Greeting, GreetingAdapter } from "./index";

export function createRealGreetingAdapter(env?: Env): GreetingAdapter {
  return {
    async getGreeting(name) {
      const baseUrl = serviceBaseUrl("example", env);
      const res = await fetch(`${baseUrl}/greeting?name=${encodeURIComponent(name)}`);
      if (!res.ok) throw new Error(`example service: HTTP ${res.status}`);
      return (await res.json()) as Greeting;
    },
  };
}
