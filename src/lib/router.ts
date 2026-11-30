import { useEffect, useState } from "react";
import type { Route, ScreenId } from "../contract";
import { SCREENS } from "../contract";

// Hash routing (lifted from the earlier recipe-video project): the Phone companion only has to serve index.html, deep links still work.
//   #/menu?week=2026-W49   #/recipe/r_7f3a?week=2026-W49   #/cook/r_7f3a?week=2026-W49   #/settings

const IDS = new Set<ScreenId>(SCREENS.map((s) => s.id));
const HOME: Route = { screen: "menu" };

export function parseRoute(hash: string): Route {
  const [path, query = ""] = hash.replace(/^#/, "").split("?");
  const parts = path.split("/").filter(Boolean).map(decodeURIComponent);
  const q = new URLSearchParams(query);
  const week = q.get("week") ?? undefined;
  const screen = parts[0] as ScreenId | undefined;
  if (!screen || !IDS.has(screen)) return HOME;
  switch (screen) {
    case "recipe":
    case "cook":
      return parts[1] ? { screen, id: parts[1], ...(week ? { week } : {}) } : HOME;
    case "menu":
    case "box":
    case "order":
      return week ? { screen, week } : { screen };
    default:
      return { screen } as Route;
  }
}

export function href(r: Route): string {
  const week = "week" in r && r.week ? `?week=${encodeURIComponent(r.week)}` : "";
  if (r.screen === "recipe" || r.screen === "cook") return `#/${r.screen}/${encodeURIComponent(r.id)}${week}`;
  return `#/${r.screen}${week}`;
}

export function navigate(r: Route, opts: { replace?: boolean } = {}) {
  const target = href(r);
  if (opts.replace) {
    history.replaceState(null, "", target);
    window.dispatchEvent(new HashChangeEvent("hashchange"));
  } else {
    location.hash = target;
  }
}

export function goBack(fallback: Route = HOME) {
  if (history.length > 1) history.back();
  else navigate(fallback, { replace: true });
}

export function useRoute(): Route {
  const [route, setRoute] = useState(() => parseRoute(location.hash));
  useEffect(() => {
    let last = location.hash.split("?")[0];
    const on = () => {
      setRoute(parseRoute(location.hash));
      // A new screen starts at the top; a week change on the same screen keeps the scroll.
      const path = location.hash.split("?")[0];
      if (path !== last) window.scrollTo(0, 0);
      last = path;
    };
    window.addEventListener("hashchange", on);
    return () => window.removeEventListener("hashchange", on);
  }, []);
  return route;
}
