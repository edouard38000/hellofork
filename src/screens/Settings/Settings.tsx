// Settings (ticket #5 builds the screen and its "Your Agent" and "Your store" sections). Tickets #6 (Pexels key) and
// #12 (browser cookies) add their own section components to SECTIONS below.
import type { ReactNode } from "react";
import type { Settings as SettingsData } from "../../contract";
import { AGENT_LABEL } from "../../lib/agents";
import { useAdapters } from "../../adapters";
import { href } from "../../lib/router";
import { ErrorState, Spinner, useAsync } from "../../ui/components";
import { PexelsKey } from "../../components/PexelsKey/PexelsKey";
import { BrowserCookies } from "../../components/BrowserCookies/BrowserCookies";
import { PantryStaples } from "./PantryStaples";
import "../../components/OnboardingStep/onboarding.css";


function AgentSection({ s }: { s: SettingsData }) {
  return (
    <section className="settings-section" aria-labelledby="settings-agent">
      <h2 id="settings-agent">Your Agent</h2>
      <div className="settings-row">
        <div className="settings-row__value">
          <strong>{s.agent === "demo" ? "Demo mode" : s.agent ? AGENT_LABEL[s.agent] : "Not chosen yet"}</strong>
          <span className="text-14 muted">
            {s.agent === "demo"
              ? "Demo recipes, no Agent and no Instacart cart. Switch to a real Agent any time: your Plan, Pantry and past weeks stay."
              : "Writes your recipes and fills your cart."}
          </span>
        </div>
        <a className="btn btn--secondary" href={href({ screen: "agent" })}>
          {s.agent === "demo" ? "Switch to a real Agent" : "Change Agent"}
        </a>
      </div>
      <div className="settings-row">
        <div className="settings-row__value">
          <strong>
            Instacart{" "}
            {s.reach ? (
              s.reach.reach === "full_cart_fill" ? (
                <span className="badge badge--green">Full cart fill</span>
              ) : (
                <span className="badge">Shopping list</span>
              )
            ) : (
              <span className="badge">Not checked</span>
            )}
          </strong>
          {s.reach ? <span className="text-14 muted">{s.reach.detail}</span> : null}
        </div>
        <a className="btn btn--secondary" href={href({ screen: "instacart" })}>
          Check again
        </a>
      </div>
    </section>
  );
}

function StoreSection({ s }: { s: SettingsData }) {
  return (
    <section className="settings-section" aria-labelledby="settings-store">
      <h2 id="settings-store">Your store</h2>
      <div className="settings-row">
        <div className="settings-row__value">
          <strong>{s.store ? s.store.name : "Not picked yet"}</strong>
          <span className="text-14 muted">
            {s.store ? (s.store.source === "instacart" ? "Listed by Instacart" : "Typed by you") : "Pick the Instacart store that fills your cart."}
            {s.postalCode ? ` · ZIP ${s.postalCode}` : ""}
          </span>
        </div>
        <a className="btn btn--secondary" href={href({ screen: "store" })}>
          Change store
        </a>
      </div>
    </section>
  );
}

/** Each section gets the saved Settings and a reload. Other tickets append theirs. */
const SECTIONS: ((s: SettingsData, reload: () => void) => ReactNode)[] = [
  (s) => <AgentSection key="agent" s={s} />,
  (s) => <StoreSection key="store" s={s} />,
  (s, reload) => <PexelsKey key="pexels" keySet={s.pexelsKeySet} onSaved={reload} />,
  (s, reload) => <BrowserCookies key="cookies" value={s.cookieBrowser} onSaved={reload} />,
  (s, reload) => <PantryStaples key="staples" staples={s.staples} defaults={s.defaultStaples} onSaved={reload} />,
];

export function Settings() {
  const { settings } = useAdapters();
  const { data, error, loading, reload } = useAsync(() => settings.get(), [settings]);
  return (
    <div className="settings">
      <h1>Settings</h1>
      {loading && !data ? <Spinner label="Loading your settings" /> : null}
      {error ? <ErrorState message={error} onRetry={reload} /> : null}
      {data ? SECTIONS.map((section) => section(data, reload)) : null}
    </div>
  );
}
