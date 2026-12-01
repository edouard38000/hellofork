// Pictures (ticket #104): every dish is an SVG card drawn from the DishPicture the core works out (its own main
// ingredients and colours), and every ingredient shows an icon from the bundled Noto Emoji set (Apache-2.0,
// src/assets/icons/LICENSE; tofu and tempeh are drawn for HelloFork in its style, ticket #141). Both are local files: no photo, no network call. Which icon a food word gets is the
// core's job (crates/hellofork-core/src/pictures.rs); the screens only draw the names it sends.
import type { DishPicture as DishPictureData } from "../contract";

const FILES = import.meta.glob<string>("../assets/icons/*.svg", { eager: true, query: "?url", import: "default" });

/** Icon name → loadable URL, e.g. "chicken" → the bundled chicken.svg. */
const ICON_URLS: Readonly<Record<string, string>> = Object.fromEntries(
  Object.entries(FILES).map(([path, url]) => [path.slice(path.lastIndexOf("/") + 1, -".svg".length), url]),
);

/** The generic icon for an ingredient the core doesn't know, and the dish picture for a title that names nothing. */
export const GENERIC_ICON = "jar";
const PLATE = "plate";

/** The URL of a bundled icon; the generic jar for a name the bundle doesn't have. */
export function iconUrl(name: string): string {
  return ICON_URLS[name] ?? ICON_URLS[GENERIC_ICON];
}

/** An ingredient's icon: decorative, since its name is always written next to it. */
export function FoodIcon({ name, size = 28, className }: { name: string | undefined; size?: number; className?: string }) {
  return (
    <img
      className={`food-icon${className ? ` ${className}` : ""}`}
      src={iconUrl(name || GENERIC_ICON)}
      width={size}
      height={size}
      alt=""
      aria-hidden="true"
      loading="lazy"
      decoding="async"
    />
  );
}

// The card's drawing space. `meet` keeps the whole plate in view in any box (3:2 Menu cards, the wide featured
// card, the Recipe hero, 16:10 Past weeks); the SVG's own background fills the rest.
const W = 320;
const H = 200;
const CX = W / 2;
const CY = H / 2;

/** Where the smaller icons sit around the plate: spread evenly, starting at the picture's turn. */
function around(count: number, turn: number, radius: number): { x: number; y: number }[] {
  return Array.from({ length: count }, (_, i) => {
    const a = ((turn + (i * 360) / Math.max(count, 1) - 90) * Math.PI) / 180;
    return { x: CX + radius * Math.cos(a), y: CY + radius * Math.sin(a) };
  });
}

/** A dish's picture: its icons on a plate, over a background in the dish's own colours. */
export function DishPicture({ picture, alt, className }: { picture: DishPictureData | null | undefined; alt: string; className?: string }) {
  const icons = picture?.icons.length ? picture.icons : [PLATE];
  const background = picture?.background || "#f3ebdd";
  const accent = picture?.accent || "#b9c4cc";
  const turn = picture?.turn ?? 0;
  const [main, ...rest] = icons;
  const big = rest.length ? 92 : 112;
  const small = 50;
  const spots = around(rest.length, turn, 72);
  // Faint crumbs in the rim colour, placed by the turn, so two dishes with the same icons still differ.
  const crumbs = around(5, turn * 2 + 17, 128).map((p, i) => ({ ...p, r: 10 + ((turn + i * 37) % 4) * 6 }));
  return (
    <svg
      className={`dish-picture${className ? ` ${className}` : ""}`}
      viewBox={`0 0 ${W} ${H}`}
      preserveAspectRatio="xMidYMid meet"
      style={{ background }}
      role="img"
      aria-label={alt}
    >
      <rect width={W} height={H} fill={background} />
      {crumbs.map((c, i) => (
        <circle key={i} cx={c.x} cy={c.y} r={c.r} fill={accent} opacity={0.14} />
      ))}
      <circle cx={CX} cy={CY + 4} r={84} fill="#000" opacity={0.06} />
      <circle cx={CX} cy={CY} r={82} fill={accent} />
      <circle cx={CX} cy={CY} r={70} fill="#fffdf8" />
      <circle cx={CX} cy={CY} r={56} fill="none" stroke={accent} strokeOpacity={0.25} strokeWidth={1.5} />
      <image href={iconUrl(main)} x={CX - big / 2} y={CY - big / 2} width={big} height={big} />
      {rest.map((name, i) => (
        <image key={name} href={iconUrl(name)} x={spots[i].x - small / 2} y={spots[i].y - small / 2} width={small} height={small} />
      ))}
    </svg>
  );
}
