// Onboarding, step 4: pick your Store. With Instacart reach the Agent lists the retailers delivering to the ZIP
// code; without, the person types their Store's name (ticket #5).
import { useEffect, useState } from "react";
import type { Settings, Store } from "../../contract";
import { useAdapters } from "../../adapters";
import { ChoiceCard, OnboardingStep } from "../../components/OnboardingStep/OnboardingStep";
import { navigate } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { ErrorState, Spinner } from "../../ui/components";

const ZIP = /^\d{5}$/;

/** A Store from a typed name (id: a slug of the name, like the core's). */
export function typedStore(name: string): Store {
  const id = name
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
  return { id, name: name.trim(), logoUrl: null, source: "typed" };
}

function StoreTile({ store }: { store: Store }) {
  return store.logoUrl ? <img src={store.logoUrl} alt="" /> : <span aria-hidden>{store.name.slice(0, 1).toUpperCase()}</span>;
}

export function PickStore() {
  const { agent, settings } = useAdapters();
  const [saved, setSaved] = useState<Settings | null>(null);
  const [zip, setZip] = useState("");
  const [stores, setStores] = useState<Store[] | null>(null);
  const [picked, setPicked] = useState<Store | null>(null);
  const [typed, setTyped] = useState(false);
  const [name, setName] = useState("");
  const [finding, setFinding] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    settings.get().then(
      (s) => {
        if (!live) return;
        setSaved(s);
        setZip(s.postalCode ?? "");
        if (s.reach?.reach !== "full_cart_fill") setTyped(true);
        if (s.store?.source === "typed") setName(s.store.name);
      },
      (e: unknown) => live && setError(e instanceof Error ? e.message : String(e)),
    );
    return () => {
      live = false;
    };
  }, [settings]);

  const canList = saved?.reach?.reach === "full_cart_fill" && !!saved.agent;
  const agentLabel = saved?.agent ? { claude: "Claude Code", codex: "Codex CLI", gemini: "Gemini CLI" }[saved.agent] : "your AI";

  async function find() {
    if (finding || !saved?.agent || !ZIP.test(zip)) return;
    setFinding(true);
    setError(null);
    try {
      const list = await agent.listStores(saved.agent, zip);
      setStores(list);
      setPicked(list.find((s) => s.id === saved.store?.id) ?? list[0] ?? null);
      if (list.length === 0) setTyped(true);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setFinding(false);
    }
  }

  const choice: Store | null = typed ? (name.trim() ? typedStore(name) : null) : picked;

  async function finish() {
    if (!choice) return;
    setSaving(true);
    try {
      await settings.update({ store: choice, postalCode: ZIP.test(zip) ? zip : (saved?.postalCode ?? null), onboarded: true });
      navigate(saved?.onboarded ? { screen: "settings" } : { screen: "plan" });
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setSaving(false);
    }
  }

  return (
    <OnboardingStep
      stage="Store"
      title="Where do you shop?"
      lead={canList && !typed ? `Enter your ZIP code and ${agentLabel} lists your Instacart stores (Instacart uses the delivery address saved in your account).` : "Tell us your ZIP code and the store you shop at on Instacart."}
      onBack={() => navigate({ screen: "instacart" })}
      next={{ label: saved?.onboarded ? "Save" : "Finish", onClick: finish, disabled: !choice, busy: saving }}
    >
      <div className="onb-inline">
        <label className="onb-field-label">
          ZIP code
          <span className="field">
            <input
              inputMode="numeric"
              autoComplete="postal-code"
              maxLength={5}
              placeholder="94110"
              value={zip}
              onChange={(e) => {
                const next = e.target.value.replace(/\D/g, "");
                if (next !== zip) {
                  // Stores listed for another ZIP code don't apply any more.
                  setStores(null);
                  setPicked(null);
                }
                setZip(next);
              }}
              onKeyDown={(e) => {
                if (e.key === "Enter" && canList && !typed) void find();
              }}
            />
          </span>
        </label>
        {canList && !typed ? (
          <button type="button" className="btn btn--primary" style={{ minHeight: 56 }} onClick={() => void find()} disabled={!ZIP.test(zip) || finding}>
            {finding ? <Spinner /> : <Icon name="search" size={20} />} Find stores
          </button>
        ) : null}
      </div>

      {error ? <ErrorState message={error} onRetry={canList && !typed ? () => void find() : undefined} /> : null}

      {finding ? (
        <div className="onb-working" role="status">
          <Spinner /> Asking {agentLabel} for Instacart stores near {zip}…
        </div>
      ) : null}

      {!typed && stores && stores.length > 0 ? (
        <div className="store-grid" role="radiogroup" aria-label="Stores">
          {stores.map((s) => (
            <ChoiceCard key={s.id} name="store" selected={picked?.id === s.id} onSelect={() => setPicked(s)} title={s.name} subtitle="on Instacart" media={<StoreTile store={s} />} />
          ))}
        </div>
      ) : null}

      {typed ? (
        <label className="onb-field-label">
          Your store
          <span className="field">
            <Icon name="store" size={22} />
            <input placeholder="Safeway, Costco, Kroger…" value={name} onChange={(e) => setName(e.target.value)} />
          </span>
        </label>
      ) : null}

      {canList ? (
        <button type="button" className="linklike" onClick={() => setTyped((t) => !t)}>
          {typed ? "Find stores near me instead" : "Type your store's name instead"}
        </button>
      ) : null}
    </OnboardingStep>
  );
}
