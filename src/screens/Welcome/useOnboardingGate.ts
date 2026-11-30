// Sends a first-time user to the Welcome step: when Settings say onboarding isn't finished, any screen outside
// onboarding redirects there once (ticket #5). It also tells the shell whether onboarding is finished, so the top
// navigation only offers the other screens once it is (ticket #56, PARITY HK-01).
import { useEffect, useState } from "react";
import type { Route, ScreenId } from "../../contract";
import { isPhone, useAdapters } from "../../adapters";
import { navigate } from "../../lib/router";

const ONBOARDING: ScreenId[] = ["welcome", "agent", "instacart", "store", "settings"];

/** Whether the shell may offer every screen: null while Settings load, false until onboarding is finished. */
export function useOnboardingGate(route: Route): boolean | null {
  const { settings } = useAdapters();
  // Onboarding runs on the computer; the Phone companion never redirects there and always shows its screens.
  const phone = isPhone();
  const outside = !phone && !ONBOARDING.includes(route.screen);
  const [open, setOpen] = useState<boolean | null>(phone ? true : null);
  // Read again on every screen change: finishing onboarding moves on to another screen.
  useEffect(() => {
    if (phone) return;
    let live = true;
    settings.get().then(
      (s) => {
        if (!live) return;
        setOpen(s.onboarded);
        if (outside && !s.onboarded) navigate({ screen: "welcome" }, { replace: true });
      },
      // Settings not reachable yet (no core): stay where we are and don't hide anything.
      () => {
        if (live) setOpen(true);
      },
    );
    return () => {
      live = false;
    };
  }, [settings, phone, outside, route.screen]);
  return open;
}
