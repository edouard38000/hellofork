// The app shell: wordmark, top navigation and one placeholder route per screen in the contract.
// Each screen ticket replaces its placeholder in SCREEN_VIEWS with the real screen from src/screens/.
import { useEffect, type ReactNode } from "react";
import { SCREENS, type Route, type ScreenId, type ScreenInfo } from "./contract";
import { isPhone } from "./adapters";
import { href, navigate, useRoute } from "./lib/router";
import { PhoneScreen } from "./screens/Phone/PhoneScreen";
import { BoxScreen } from "./screens/Box/BoxScreen";
import { OrderScreen } from "./screens/Order/OrderScreen";
import { CookScreen } from "./screens/Cook/CookScreen";
import { CookbookScreen } from "./screens/Cookbook/CookbookScreen";
import { RecipeScreen } from "./screens/Recipe/RecipeScreen";
import { Icon } from "./ui/Icon";
import { Wordmark } from "./ui/components";
import { DemoBadge } from "./components/DemoBadge/DemoBadge";
import { ChooseAgent } from "./screens/ChooseAgent/ChooseAgent";
import { ConnectInstacart } from "./screens/ConnectInstacart/ConnectInstacart";
import { MenuScreen } from "./screens/Menu/MenuScreen";
import { PastWeeksScreen } from "./screens/PastWeeks/PastWeeksScreen";
import { PlanPicker } from "./screens/PlanPicker/PlanPicker";
import { PickStore } from "./screens/PickStore/PickStore";
import { Settings } from "./screens/Settings/Settings";
import { VideoImportScreen } from "./screens/VideoImport/VideoImportScreen";
import { Welcome } from "./screens/Welcome/Welcome";
import { useOnboardingGate } from "./screens/Welcome/useOnboardingGate";

function Placeholder({ info }: { info: ScreenInfo }) {
  return (
    <section className="placeholder" aria-labelledby="screen-title">
      <p className="placeholder__tag">Coming in ticket #{info.ticket}</p>
      <h1 id="screen-title">{info.title}</h1>
      <p className="muted">This screen is part of HelloFork's contract. Its ticket replaces this placeholder.</p>
      <h2 className="visually-hidden">All screens</h2>
      <nav className="screen-grid" aria-label="All screens">
        {SCREENS.map((s) => (
          <a key={s.id} className="card" href={href(sampleRoute(s.id))} aria-current={s.id === info.id ? "page" : undefined}>
            <span>{s.title}</span>
            <span className="badge">#{s.ticket}</span>
          </a>
        ))}
      </nav>
    </section>
  );
}

/** A route to reach each screen from the placeholder list (the recipe screens need an id). */
function sampleRoute(id: ScreenId): Route {
  if (id === "recipe" || id === "cook") return { screen: id, id: "r_sample" };
  return { screen: id } as Route;
}

/** Screen tickets swap their entry here for the real screen. */
const SCREEN_VIEWS: Partial<Record<ScreenId, (route: Route) => ReactNode>> = {
  welcome: () => <Welcome />,
  agent: () => <ChooseAgent />,
  instacart: () => <ConnectInstacart />,
  store: () => <PickStore />,
  settings: () => <Settings />,
  box: (route) => <BoxScreen week={route.screen === "box" ? route.week : undefined} />,
  order: (route) => <OrderScreen week={route.screen === "order" ? route.week : undefined} />,
  recipe: (route) => (route.screen === "recipe" ? <RecipeScreen key={route.id} id={route.id} week={route.week} /> : null),
  cook: (route) => (route.screen === "cook" ? <CookScreen key={route.id} id={route.id} week={route.week} /> : null),
  plan: () => <PlanPicker />,
  menu: (route) => <MenuScreen week={route.screen === "menu" ? route.week : undefined} />,
  "video-import": () => <VideoImportScreen />,
  "past-weeks": () => <PastWeeksScreen />,
  cookbook: () => <CookbookScreen />,
  phone: () => <PhoneScreen />,
};

export function App() {
  const route = useRoute();
  // Until onboarding is finished the top nav offers Settings only (the other screens send you back to Welcome);
  // while Settings load it offers nothing, so neither list flickers in.
  const onboarded = useOnboardingGate(route);
  // The Phone companion shows the phone screens only (Menu, recipe, cook mode, Box); the rest stays on the computer.
  const phone = isPhone();
  const offPhone = phone && !SCREENS.some((s) => s.id === route.screen && s.onPhone);
  useEffect(() => {
    if (offPhone) navigate({ screen: "menu" }, { replace: true });
  }, [offPhone]);
  const info = SCREENS.find((s) => s.id === route.screen) ?? SCREENS[0];
  const view = offPhone ? null : SCREEN_VIEWS[route.screen];
  return (
    <div className={phone ? "app app--phone" : "app"}>
      <header className="topbar">
        <div className="topbar__inner">
          <Wordmark />
          <DemoBadge screen={route.screen} />
          <nav className="topnav" aria-label="Main">
            {SCREENS.filter((s) => s.inNav && (!phone || s.onPhone) && (onboarded === true || (onboarded === false && s.id === "settings"))).map((s) => (
              <a key={s.id} href={href({ screen: s.id } as Route)} aria-current={s.id === route.screen ? "page" : undefined}>
                {s.id === "settings" ? <Icon name="settings" title="Settings" /> : s.title}
              </a>
            ))}
          </nav>
        </div>
      </header>
      <main className="stage">{offPhone ? null : view ? view(route) : <Placeholder info={info} />}</main>
    </div>
  );
}
