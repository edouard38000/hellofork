// Onboarding, step 4 (and Settings): pick your Store. With Instacart reach the Agent lists the grocery retailers for
// the person's Instacart default address (the core filters to grocers; the claude.ai tool takes no ZIP code), says
// when that address isn't in the ZIP code typed, says so when there are none, and a typed name is looked up in that
// list; without reach, the person types their Store's name and search links use it (tickets #5, #62). The Store
// already saved is kept across an Agent switch (Demo and back, ticket #114): its name fills the typed field, and an
// unchanged name or an Instacart Store not listed again yet saves that same Store.
import { useEffect, useRef, useState } from "react";
import type { Settings, Store } from "../../contract";
import { useAdapters } from "../../adapters";
import { ChoiceCard, OnboardingStep } from "../../components/OnboardingStep/OnboardingStep";
import { navigate } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { ErrorState, Spinner } from "../../ui/components";
import { AGENT_LABEL } from "../../lib/agents";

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

/** A name folded for comparing: accents and marks dropped, lower case, letters and digits only ("Lowe's" → "lowes"). */
function fold(name: string): string {
  return name
    .normalize("NFKD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/[^a-z0-9]/g, "");
}

/** The listed Store a typed name means: the same name, else one whose name starts with the other ("Costco Wholesale"
 * and "Costco"). Null when none does. */
export function matchStore(name: string, stores: Store[]): Store | null {
  const typed = fold(name);
  if (typed.length === 0) return null;
  const exact = stores.find((s) => fold(s.name) === typed);
  if (exact) return exact;
  if (typed.length < 3) return null;
  return (
    stores.find((s) => {
      const listed = fold(s.name);
      return listed.length >= 3 && (listed.startsWith(typed) || typed.startsWith(listed));
    }) ?? null
  );
}

/** The Store's logo, or its first letter when there is none or it doesn't load (ticket #140: the window's CSP loads
 * HTTPS logos only, and a Store saved before then may carry a plain-HTTP one). */
function StoreTile({ store }: { store: Store }) {
  const [failed, setFailed] = useState(false);
  return store.logoUrl && !failed ? (
    <img src={store.logoUrl} alt="" onError={() => setFailed(true)} />
  ) : (
    <span aria-hidden>{store.name.slice(0, 1).toUpperCase()}</span>
  );
}

export function PickStore() {
  const { agent, settings } = useAdapters();
  const [saved, setSaved] = useState<Settings | null>(null);
  const [zip, setZip] = useState("");
  const [stores, setStores] = useState<Store[] | null>(null);
  /** The ZIP code `stores` were listed for. */
  const [listedFor, setListedFor] = useState("");
  /** The ZIP code of the Instacart address `stores` deliver to; null when the Agent's tool didn't show it. */
  const [addressZip, setAddressZip] = useState<string | null>(null);
  const [picked, setPicked] = useState<Store | null>(null);
  const [typed, setTyped] = useState(false);
  const [name, setName] = useState("");
  /** The typed name the Agent couldn't find on Instacart. */
  const [notFound, setNotFound] = useState<string | null>(null);
  const [finding, setFinding] = useState(false);
  /** The typed name being looked up while `finding`; empty while the Agent lists stores for a ZIP code. */
  const [asking, setAsking] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const zipInput = useRef<HTMLInputElement>(null);
  const nameInput = useRef<HTMLInputElement>(null);
  // What the fields hold now, for answers that arrive after the person changed them.
  const zipNow = useRef(zip);
  zipNow.current = zip;
  const nameNow = useRef(name);
  nameNow.current = name;

  useEffect(() => {
    let live = true;
    settings.get().then(
      (s) => {
        if (!live) return;
        setSaved(s);
        setZip(s.postalCode ?? "");
        const full = s.reach?.reach === "full_cart_fill";
        if (!full) setTyped(true);
        if (s.store && (!full || s.store.source === "typed")) setName(s.store.name);
        if (full && s.store?.source === "instacart") setPicked(s.store);
      },
      (e: unknown) => live && setError(e instanceof Error ? e.message : String(e)),
    );
    return () => {
      live = false;
    };
  }, [settings]);

  const canList = saved?.reach?.reach === "full_cart_fill" && !!saved.agent;
  const agentLabel = saved?.agent ? AGENT_LABEL[saved.agent] : "your AI";
  const zipOk = ZIP.test(zip);

  /** The grocers delivering to the ZIP code, listed once per ZIP code. Never runs the Agent for a bad ZIP code. */
  async function listFor(code: string): Promise<Store[] | null> {
    if (!saved?.agent || !ZIP.test(code)) return null;
    if (stores && listedFor === code) return stores;
    const listing = await agent.listStores(saved.agent, code);
    // The ZIP code changed while the Agent ran: this list is for the old one.
    if (zipNow.current !== code) return null;
    setStores(listing.stores);
    setAddressZip(listing.addressPostalCode);
    setListedFor(code);
    return listing.stores;
  }

  async function find() {
    if (finding || !zipOk) return;
    setAsking("");
    setFinding(true);
    setError(null);
    try {
      const list = await listFor(zip);
      if (list) setPicked(list.find((s) => s.id === saved?.store?.id) ?? list[0] ?? null);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setFinding(false);
    }
  }

  async function save(store: Store) {
    setSaving(true);
    try {
      await settings.update({ store, postalCode: zipOk ? zip : (saved?.postalCode ?? null), onboarded: true });
      navigate(saved?.onboarded ? { screen: "settings" } : { screen: "plan" });
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setSaving(false);
    }
  }

  /** With reach, a typed name is looked up among the ZIP code's Instacart grocers before it is saved. */
  async function checkTyped() {
    const asked = name.trim();
    setAsking(asked);
    setFinding(true);
    setError(null);
    try {
      const list = await listFor(zip);
      // Nothing to do for a ZIP code or a name the person changed meanwhile: they press Finish again.
      if (!list || nameNow.current.trim() !== asked) return;
      const hit = matchStore(asked, list);
      if (hit) await save(hit);
      else setNotFound(asked);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setFinding(false);
    }
  }

  const checks = typed && canList;
  const ready = typed ? name.trim().length > 0 && (!checks || (zipOk && notFound === null)) : picked !== null;

  function finish() {
    if (!ready || saving || finding) return;
    if (checks) void checkTyped();
    else if (typed) void save(saved?.store && saved.store.name === name.trim() ? saved.store : typedStore(name));
    else if (picked) void save(picked);
  }

  function tryAnotherZip() {
    setZip("");
    setStores(null);
    setListedFor("");
    setPicked(null);
    zipInput.current?.focus();
  }

  const empty = !typed && stores !== null && stores.length === 0 && listedFor === zip;

  return (
    <OnboardingStep
      stage="Store"
      title="Where do you shop?"
      lead={canList && !typed ? `Enter your ZIP code and ${agentLabel} lists the grocery stores that deliver there on Instacart.` : "Tell us your ZIP code and the store you shop at on Instacart."}
      onBack={() => navigate({ screen: "instacart" })}
      next={{ label: saved?.onboarded ? "Save" : "Finish", onClick: finish, disabled: !ready, busy: saving || (checks && finding) }}
    >
      <div className="onb-inline">
        <label className="onb-field-label">
          ZIP code
          <span className="field">
            <input
              ref={zipInput}
              inputMode="numeric"
              autoComplete="postal-code"
              maxLength={5}
              placeholder="94110"
              value={zip}
              aria-invalid={zip.length > 0 && !zipOk}
              onChange={(e) => {
                const next = e.target.value.replace(/\D/g, "").slice(0, 5);
                if (next !== zip) {
                  // Stores listed for another ZIP code don't apply any more.
                  setStores(null);
                  setListedFor("");
                  setPicked(null);
                  setNotFound(null);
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
          <button type="button" className="btn btn--primary" style={{ minHeight: 56 }} onClick={() => void find()} disabled={!zipOk || finding}>
            {finding ? <Spinner /> : <Icon name="search" size={20} />} Find stores
          </button>
        ) : null}
      </div>
      {zip.length > 0 && !zipOk ? <p role="note">A ZIP code has 5 digits.</p> : null}

      {error ? <ErrorState message={error} onRetry={canList && !typed ? () => void find() : undefined} /> : null}

      {finding ? (
        <div className="onb-working" role="status">
          <Spinner /> {asking ? `Looking for ${asking} on Instacart near ${zip}…` : `Asking ${agentLabel} for Instacart stores near ${zip}…`}
        </div>
      ) : null}

      {!typed && picked && !(stores && listedFor === zip) ? (
        <p role="note">
          Your store: <strong>{picked.name}</strong>. Find stores to pick another.
        </p>
      ) : null}

      {!typed && stores && stores.length > 0 && listedFor === zip ? (
        <div className="store-grid" role="radiogroup" aria-label="Stores">
          {stores.map((s) => (
            <ChoiceCard key={s.id} name="store" selected={picked?.id === s.id} onSelect={() => setPicked(s)} title={s.name} subtitle="on Instacart" media={<StoreTile store={s} />} />
          ))}
        </div>
      ) : null}

      {!typed && stores && stores.length > 0 && listedFor === zip && addressZip !== zip ? (
        <p role="note">
          {addressZip === null
            ? "These stores deliver to your Instacart default address."
            : `These stores deliver to your Instacart address (ZIP ${addressZip}), not ${zip}. Change your default address in Instacart, or type your store's name.`}
        </p>
      ) : null}

      {empty ? (
        <div className="notice notice--info" role="status">
          <Icon name="store" />
          <div className="notice__body">
            <strong>No stores found near {listedFor}</strong> {agentLabel} found no grocery store on Instacart that delivers there.
            <div className="notice__actions">
              <button type="button" className="btn btn--secondary" onClick={tryAnotherZip}>
                Try another ZIP
              </button>
              <button type="button" className="btn btn--secondary" onClick={() => setTyped(true)}>
                Type your store's name instead
              </button>
            </div>
          </div>
        </div>
      ) : null}

      {typed ? (
        <label className="onb-field-label">
          Your store
          <span className="field">
            <Icon name="store" size={22} />
            <input
              ref={nameInput}
              placeholder="Safeway, Costco, Kroger…"
              value={name}
              onChange={(e) => {
                setName(e.target.value);
                setNotFound(null);
              }}
            />
          </span>
        </label>
      ) : null}

      {typed && !canList ? <p>Instacart search links will use the store name you type here.</p> : null}

      {typed && notFound !== null ? (
        <div className="notice notice--warn" role="alert">
          <Icon name="alert" />
          <div className="notice__body">
            <strong>We couldn't find {notFound} on Instacart</strong> near {zip}. Keep it to use that name in search links, or change it.
            <div className="notice__actions">
              <button type="button" className="btn btn--primary" onClick={() => void save(typedStore(notFound))} disabled={saving}>
                Keep it anyway
              </button>
              <button
                type="button"
                className="btn btn--secondary"
                onClick={() => {
                  setNotFound(null);
                  nameInput.current?.focus();
                }}
              >
                Change
              </button>
            </div>
          </div>
        </div>
      ) : null}

      {canList && !empty ? (
        <button
          type="button"
          className="linklike"
          onClick={() => {
            setTyped((t) => !t);
            setNotFound(null);
          }}
        >
          {typed ? "Find stores near me instead" : "Type your store's name instead"}
        </button>
      ) : null}
    </OnboardingStep>
  );
}
