// The "Demo" badge in the app header while Demo mode is the Agent (ticket #94). It reads Settings again on every
// screen change, so picking Demo on Choose your AI (or leaving it in Settings) shows on the next screen.
import { useEffect, useState } from "react";
import type { ScreenId } from "../../contract";
import { useAdapters } from "../../adapters";
import { href } from "../../lib/router";

export function DemoBadge({ screen }: { screen: ScreenId }) {
  const { settings } = useAdapters();
  const [demo, setDemo] = useState(false);
  useEffect(() => {
    let live = true;
    settings.get().then(
      (s) => {
        if (live) setDemo(s.agent === "demo");
      },
      // No Settings (the Phone companion can't read them): no badge.
      () => {
        if (live) setDemo(false);
      },
    );
    return () => {
      live = false;
    };
  }, [settings, screen]);
  if (!demo) return null;
  return (
    <a className="badge badge--demo" href={href({ screen: "settings" })} title="Demo mode: demo recipes, no AI. Switch to a real AI in Settings.">
      Demo
    </a>
  );
}
