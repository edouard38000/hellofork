// "Open on your phone" (ticket #13): starts the Phone companion and shows its QR code. Scanning it opens this
// week's Menu, recipes, cook mode and the Box checklist on the phone, over the same Wi-Fi, paired by the token
// inside the QR code's URL. The server, the token and the QR code are the core's (`phone.*`); this is the screen.
// When the computer has several local network addresses that fit, the person picks the one their phone is on.
import { useEffect, useState } from "react";
import type { Companion, CoreError } from "../../contract";
import { useAdapters } from "../../adapters";
import { Icon } from "../../ui/Icon";
import { ErrorState, Spinner } from "../../ui/components";
import "./phone.css";

type State = { kind: "loading" } | { kind: "ready"; companion: Companion } | { kind: "error"; message: string };

export function PhoneScreen() {
  const { phone } = useAdapters();
  const [state, setState] = useState<State>({ kind: "loading" });
  const [busy, setBusy] = useState(false);

  const run = async (call: () => Promise<Companion>) => {
    setBusy(true);
    try {
      setState({ kind: "ready", companion: await call() });
    } catch (e) {
      setState({ kind: "error", message: (e as CoreError).message ?? String(e) });
    } finally {
      setBusy(false);
    }
  };

  // Opening the screen starts the companion (or shows the running one).
  useEffect(() => {
    void run(() => phone.start());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [phone]);

  return (
    <section className="phone" aria-labelledby="phone-title">
      <h1 id="phone-title">Open on your phone</h1>
      <p className="phone__lede">Cook from your phone: this week's Menu, the recipes, cook mode and your Box checklist.</p>
      {state.kind === "loading" ? <Spinner label="Starting the phone link" /> : null}
      {state.kind === "error" ? <ErrorState message={state.message} onRetry={() => void run(() => phone.start())} /> : null}
      {state.kind === "ready" && state.companion.running && state.companion.qrSvg && state.companion.url ? (
        <div className="phone__card card">
          {/* The core draws the QR code as an SVG document (the `qrcode` crate). */}
          <div className="phone__qr" role="img" aria-label="QR code to open HelloFork on your phone" dangerouslySetInnerHTML={{ __html: state.companion.qrSvg }} />
          <ol className="phone__steps">
            <li>Join the same Wi-Fi as this computer.</li>
            <li>Point your phone's camera at the code and open the link.</li>
            <li>
              Add it to your home screen: <strong>Share → Add to Home Screen</strong> on iPhone, <strong>⋮ → Add to Home screen</strong> on Android.
            </li>
          </ol>
          <p className="phone__url text-14 muted">
            Or type <code>{state.companion.url}</code>
          </p>
          {state.companion.addresses.length > 1 ? (
            // Several networks fit (Wi-Fi and Ethernet, say): the person picks the one their phone is on.
            <div className="phone__network">
              <label htmlFor="phone-address">
                <strong>Network address</strong>
                <span className="text-14 muted"> Pick another one if your phone can't open the link.</span>
              </label>
              <select
                id="phone-address"
                value={state.companion.address ?? ""}
                disabled={busy}
                onChange={(e) => {
                  const address = e.target.value;
                  void run(() => phone.start(address));
                }}
              >
                {state.companion.addresses.map((a) => (
                  <option key={a} value={a}>
                    {a}
                  </option>
                ))}
              </select>
            </div>
          ) : null}
          <p className="phone__note text-14 muted">
            <Icon name="shield" size={18} /> The code carries a private pairing key: others on the Wi-Fi can't open your HelloFork without it.
          </p>
          <button type="button" className="btn btn--secondary" onClick={() => void run(() => phone.stop())} disabled={busy}>
            Stop the phone link
          </button>
        </div>
      ) : null}
      {state.kind === "ready" && !state.companion.running ? (
        <div className="phone__card card">
          <p>The phone link is off. Phones that scanned the code can't reach HelloFork until you turn it back on.</p>
          <button type="button" className="btn btn--primary" onClick={() => void run(() => phone.start())} disabled={busy}>
            <Icon name="phone" size={20} /> Turn the phone link on
          </button>
        </div>
      ) : null}
    </section>
  );
}
