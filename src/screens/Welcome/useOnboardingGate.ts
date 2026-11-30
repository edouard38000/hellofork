// Sends a first-time user to the Welcome step: when Settings say onboarding isn't finished, any screen outside
// onboarding redirects there once (ticket #5).
import { useEffect } from "react";
import type { Route, ScreenId } from "../../contract";
import { isPhone, useAdapters } from "../../adapters";
import { navigate } from "../../lib/router";

const ONBOARDING: ScreenId[] = ["welcome", "agent", "instacart", "store", "settings"];

export function useOnboardingGate(route: Route) {
  const { settings } = useAdapters();
  // Onboarding runs on the computer; the Phone companion never redirects there.
  const outside = !isPhone() && !ONBOARDING.includes(route.screen);
  useEffect(() => {
    if (!outside) return;
    let live = true;
    settings.get().then(
      (s) => {
        if (live && !s.onboarded) navigate({ screen: "welcome" }, { replace: true });
      },
      // Settings not reachable yet (no core): stay where we are.
      () => undefined,
    );
    return () => {
      live = false;
    };
  }, [settings, outside]);
}
