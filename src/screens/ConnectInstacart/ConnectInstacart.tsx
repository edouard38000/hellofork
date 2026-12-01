// Onboarding, step 3: can the Agent reach Instacart? Claude: add the claude.ai Instacart connector, then check again
// (ticket #5, ADR-004).
import { useCallback, useEffect, useState } from "react";
import type { AgentKind, ReachCheck } from "../../contract";
import { AGENT_LABEL } from "../../lib/agents";
import { useAdapters } from "../../adapters";
import { OnboardingStep } from "../../components/OnboardingStep/OnboardingStep";
import { navigate } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { ErrorState, Spinner } from "../../ui/components";


export function ConnectInstacart() {
  const { agent, settings } = useAdapters();
  const [kind, setKind] = useState<AgentKind | null>(null);
  const [reach, setReach] = useState<ReachCheck | null>(null);
  const [checking, setChecking] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const check = useCallback(
    async (k: AgentKind) => {
      setChecking(true);
      setError(null);
      try {
        setReach(await agent.checkInstacart(k));
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
      } finally {
        setChecking(false);
      }
    },
    [agent],
  );

  useEffect(() => {
    let live = true;
    settings.get().then(
      (s) => {
        if (!live) return;
        if (!s.agent) {
          navigate({ screen: "agent" }, { replace: true });
          return;
        }
        setKind(s.agent);
        void check(s.agent);
      },
      (e: unknown) => {
        if (!live) return;
        setError(e instanceof Error ? e.message : String(e));
        setChecking(false);
      },
    );
    return () => {
      live = false;
    };
  }, [settings, check]);

  async function next() {
    if (!reach) return;
    setSaving(true);
    try {
      await settings.update({ reach });
      navigate({ screen: "store" });
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setSaving(false);
    }
  }

  const label = kind ? AGENT_LABEL[kind] : "your AI";
  // Demo mode never reaches Instacart (ticket #94): Order is the shopping list.
  const demo = kind === "demo";
  const full = reach?.reach === "full_cart_fill";
  const setup = reach?.reach === "list_only" ? reach.setup : null;
  return (
    <OnboardingStep
      stage="Instacart"
      title={setup ? "Add Instacart to Claude" : "Connect Instacart"}
      lead={
        demo
          ? "Demo mode doesn't connect to Instacart. Order gives you a shopping list for your Store instead."
          : `HelloFork orders through ${label}. Let's check whether it can reach your Instacart cart.`
      }
      onBack={() => navigate({ screen: "agent" })}
      next={{
        label: full || !reach ? "Next" : "Continue with a shopping list",
        onClick: next,
        disabled: checking || !reach,
        busy: saving,
      }}
    >
      {checking && !demo ? (
        <div className="onb-working" role="status">
          <Spinner /> Asking {label} whether it can reach Instacart…
        </div>
      ) : null}

      {error ? <ErrorState message={error} onRetry={kind ? () => void check(kind) : undefined} /> : null}

      {!checking && reach && full ? (
        <div className="onb-panel">
          <div className="notice notice--ok" role="status">
            <Icon name="check" />
            <div className="notice__body">
              <strong>{label} can fill your Instacart cart.</strong> {reach.detail}
            </div>
          </div>
          <p>When you press Order, {label} adds every ingredient to your cart and gives you the checkout link. You always pay on Instacart yourself.</p>
        </div>
      ) : null}

      {!checking && reach && setup ? (
        <div className="onb-panel">
          <p>{reach.detail}</p>
          <ol className="onb-steps">
            {setup.steps.map((s) => (
              <li key={s}>{s}</li>
            ))}
          </ol>
          <div className="onb-panel__actions">
            <button type="button" className="btn btn--primary" onClick={() => void settings.openExternal(setup.url)}>
              <Icon name="external" size={18} /> Open claude.ai connectors
            </button>
            <button type="button" className="btn btn--secondary" onClick={() => kind && void check(kind)}>
              <Icon name="refresh" size={18} /> Check again
            </button>
          </div>
          <p className="muted">No connector? You can still continue: Order then gives you a shopping list with one Instacart link per item.</p>
        </div>
      ) : null}

      {!checking && reach && demo ? (
        <div className="onb-panel">
          <div className="notice notice--info" role="status">
            <Icon name="info" />
            <div className="notice__body">
              <strong>No Instacart in Demo mode.</strong> {reach.detail}
            </div>
          </div>
          <p>Pick a real AI in Settings whenever you want HelloFork to fill your Instacart cart.</p>
        </div>
      ) : null}

      {!checking && reach && !full && !setup && !demo ? (
        <div className="onb-panel">
          <div className="notice notice--warn" role="status">
            <Icon name="info" />
            <div className="notice__body">
              <strong>{label} can't reach Instacart from here.</strong> {reach.detail}
            </div>
          </div>
          <p>That's fine: Order gives you a shopping list for your Store, with one Instacart search link per item.</p>
          <div className="onb-panel__actions">
            <button type="button" className="btn btn--secondary" onClick={() => kind && void check(kind)}>
              <Icon name="refresh" size={18} /> Check again
            </button>
          </div>
        </div>
      ) : null}
    </OnboardingStep>
  );
}
