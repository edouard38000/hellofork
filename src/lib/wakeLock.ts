// Keeps the screen on while cook mode is open, in the page (the phone; the desktop also asks the core).
// The Screen Wake Lock API only exists in a secure context, and the Phone companion is plain HTTP on the local
// network, so there NoSleep.js (a tiny looping video) keeps the screen on instead. Browsers only start it from a
// tap, so it starts on the first one.
import NoSleep from "nosleep.js";

type Sentinel = { release: () => Promise<void> };
type WakeLockNavigator = Navigator & { wakeLock?: { request: (t: "screen") => Promise<Sentinel> } };

const GESTURES = ["click", "touchend", "keydown"] as const;

/** Holds the screen awake until the returned function is called: the Wake Lock API where the page has it, else
 *  NoSleep.js when `noSleep` is set (the phone). */
export function holdScreenAwake({ noSleep: useNoSleep = true }: { noSleep?: boolean } = {}): () => void {
  let live = true;
  const nav = navigator as WakeLockNavigator;
  if (nav.wakeLock) {
    let lock: Sentinel | null = null;
    nav.wakeLock.request("screen").then(
      (l) => {
        if (live) lock = l;
        else l.release().catch(() => undefined);
      },
      () => undefined,
    );
    return () => {
      live = false;
      lock?.release().catch(() => undefined);
    };
  }
  if (!useNoSleep) return () => undefined;
  let noSleep: InstanceType<typeof NoSleep> | null = null;
  const start = () => {
    GESTURES.forEach((g) => document.removeEventListener(g, start, true));
    if (!live) return;
    try {
      noSleep = new NoSleep();
      noSleep.enable().catch(() => undefined);
    } catch {
      // No video playback here (tests): the screen just follows the phone's own sleep setting.
    }
  };
  GESTURES.forEach((g) => document.addEventListener(g, start, true));
  return () => {
    live = false;
    GESTURES.forEach((g) => document.removeEventListener(g, start, true));
    noSleep?.disable();
  };
}
