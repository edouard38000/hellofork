// Onboarding, step 2: choose your AI, then install and sign in through the tool's own official flow (ticket #5).
import { useEffect, useState } from "react";
import type { AgentAction, AgentKind, AgentStatus } from "../../contract";
import { useAdapters } from "../../adapters";
import { AGENT_LABEL } from "../../lib/agents";
import { ChoiceCard, CommandBox, OnboardingStep } from "../../components/OnboardingStep/OnboardingStep";
import { navigate } from "../../lib/router";
import { Icon } from "../../ui/Icon";
import { ErrorState, Spinner } from "../../ui/components";

const MAKER: Record<AgentKind, string> = { claude: "by Anthropic", codex: "by OpenAI", gemini: "by Google", demo: "No AI needed" };
/** The real Agents, checked on this computer. Demo is offered below them and needs no check (ticket #94). */
const ORDER: AgentKind[] = ["claude", "codex", "gemini"];

/** Ready to use: installed and not known to be signed out. */
export function isReady(s: AgentStatus | undefined): boolean {
  return !!s && s.installed && s.signedIn !== false;
}

function StatusLine({ s, checking }: { s?: AgentStatus; checking: boolean }) {
  if (checking || !s)
    return (
      <>
        <Spinner /> Checking this computer…
      </>
    );
  if (!s.installed) return <span className="badge">Not installed</span>;
  if (s.signedIn === false)
    return (
      <>
        <span className="badge badge--danger">Not signed in</span>
        {s.version ? <span className="muted">v{s.version}</span> : null}
      </>
    );
  return (
    <>
      <span className="badge badge--green">{s.signedIn ? "Ready" : "Installed"}</span>
      {s.version ? <span className="muted">v{s.version}</span> : null}
    </>
  );
}

export function ChooseAgent() {
  const { agent, settings } = useAdapters();
  const [statuses, setStatuses] = useState<Partial<Record<AgentKind, AgentStatus>>>({});
  const [checking, setChecking] = useState<Set<AgentKind>>(() => new Set(ORDER));
  const [chosen, setChosen] = useState<AgentKind | null>(null);
  const [saved, setSaved] = useState<AgentKind | null>(null);
  const [action, setAction] = useState<AgentAction | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const done = (kind: AgentKind) =>
    setChecking((c) => {
      const next = new Set(c);
      next.delete(kind);
      return next;
    });

  // Each AI is checked on its own, so one slow sign-in check never holds up the others.
  useEffect(() => {
    let live = true;
    settings.get().then(
      (s) => {
        if (live && s.agent) {
          setSaved(s.agent);
          setChosen(s.agent);
        }
      },
      () => undefined,
    );
    for (const kind of ORDER) {
      agent.detect(kind).then(
        (s) => {
          if (!live) return;
          setStatuses((all) => ({ ...all, [kind]: s }));
          if (isReady(s)) setChosen((c) => c ?? kind);
          done(kind);
        },
        (e: unknown) => {
          if (!live) return;
          setError(e instanceof Error ? e.message : String(e));
          done(kind);
        },
      );
    }
    return () => {
      live = false;
    };
  }, [agent, settings]);

  // Nothing ready once every check is back: point at Claude Code.
  useEffect(() => {
    if (checking.size === 0) setChosen((c) => c ?? "claude");
  }, [checking]);

  const demo = chosen === "demo";
  const current = chosen ? statuses[chosen] : undefined;

  async function recheck(kind: AgentKind) {
    setChecking((c) => new Set(c).add(kind));
    setError(null);
    try {
      const s = await agent.detect(kind);
      setStatuses((all) => ({ ...all, [kind]: s }));
      if (isReady(s)) setAction(null);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      done(kind);
    }
  }

  async function run(kind: AgentKind, what: "install" | "signIn") {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      setAction(await (what === "install" ? agent.install(kind) : agent.signIn(kind)));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  async function next() {
    if (!chosen) return;
    setSaving(true);
    try {
      // A different Agent means the old Instacart reach no longer applies.
      await settings.update(saved === chosen ? { agent: chosen } : { agent: chosen, reach: null });
      navigate({ screen: "instacart" });
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setSaving(false);
    }
  }

  const label = current?.label ?? "your AI";
  const chosenChecking = chosen !== null && checking.has(chosen);
  const ready = demo || isReady(current);
  return (
    <OnboardingStep
      stage="Your AI"
      title="Which AI do you use?"
      lead="HelloFork runs on the AI you already pay for. Pick the one installed on this computer."
      onBack={() => navigate({ screen: "welcome" })}
      next={{ label: "Next", onClick: next, disabled: chosenChecking || !ready, busy: saving }}
    >
      <div className="choices" role="radiogroup" aria-label="Your AI">
        {ORDER.map((kind) => {
          const s = statuses[kind];
          return (
            <ChoiceCard
              key={kind}
              name="agent"
              selected={chosen === kind}
              onSelect={() => {
                setChosen(kind);
                setAction(null);
              }}
              title={s?.label ?? AGENT_LABEL[kind]}
              subtitle={MAKER[kind]}
              status={<StatusLine s={s} checking={checking.has(kind)} />}
              media={<Icon name="decide" size={28} />}
            />
          );
        })}
        <ChoiceCard
          name="agent"
          selected={demo}
          onSelect={() => {
            setChosen("demo");
            setAction(null);
          }}
          title="Try it without an Agent"
          subtitle="Demo mode: HelloFork's own demo recipes"
          status={<span className="badge">No install or sign-in</span>}
          media={<Icon name="fork" size={28} />}
        />
      </div>

      {error ? <ErrorState message={error} onRetry={chosen ? () => void recheck(chosen) : undefined} /> : null}

      {demo ? (
        <div className="onb-panel" aria-live="polite">
          <div className="notice notice--info" role="status">
            <Icon name="info" />
            <div className="notice__body">
              <strong>Demo mode needs no AI.</strong> Your Menus and recipes come from a set of demo recipes picked to
              fit your Plan. Order gives you a shopping list with Instacart search links, never a cart, and Video
              import needs a real AI. Switch to a real AI any time in Settings: your Plan and Pantry stay.
            </div>
          </div>
        </div>
      ) : null}

      {!demo && !chosenChecking && chosen && current ? (
        <div className="onb-panel" aria-live="polite">
          {!current.installed ? (
            <>
              <h2>{label} isn't installed yet</h2>
              <p>Install it with its official installer. HelloFork opens a terminal window and runs this command:</p>
              <CommandBox command={current.installCommand} />
              <div className="onb-panel__actions">
                <button type="button" className="btn btn--primary" onClick={() => void run(chosen, "install")} disabled={busy}>
                  Install {label}
                </button>
                <button type="button" className="btn btn--secondary" onClick={() => void recheck(chosen)} disabled={chosenChecking}>
                  {chosenChecking ? <Spinner /> : <Icon name="refresh" size={18} />} Check again
                </button>
              </div>
            </>
          ) : current.signedIn === false ? (
            <>
              <h2>Sign in to {label}</h2>
              <p>{label} is installed but not signed in. Sign in with its own sign-in, in a terminal window HelloFork opens for you.</p>
              {current.signInCommand ? <CommandBox command={current.signInCommand} /> : null}
              <div className="onb-panel__actions">
                <button type="button" className="btn btn--primary" onClick={() => void run(chosen, "signIn")} disabled={busy}>
                  Sign in to {label}
                </button>
                <button type="button" className="btn btn--secondary" onClick={() => void recheck(chosen)} disabled={chosenChecking}>
                  {chosenChecking ? <Spinner /> : <Icon name="refresh" size={18} />} Check again
                </button>
              </div>
            </>
          ) : (
            <div className="notice notice--ok" role="status">
              <Icon name="check" />
              <div className="notice__body">
                <strong>
                  {label}
                  {current.version ? ` ${current.version}` : ""} is {current.signedIn ? "installed and signed in" : "installed"}.
                </strong>{" "}
                {current.signedIn ? "You're good to go." : "We couldn't confirm sign-in; HelloFork will tell you if it needs it."}
              </div>
            </div>
          )}
          {action ? (
            <div className="notice notice--info" role="status">
              <Icon name="info" />
              <div className="notice__body">{action.message}</div>
            </div>
          ) : null}
        </div>
      ) : null}

      <p className="privacy-note">
        <Icon name="shield" size={20} />
        <span>HelloFork never sees your password: install and sign-in happen in the tool's own official flow.</span>
      </p>
    </OnboardingStep>
  );
}
