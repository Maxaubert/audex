/** Where modules sit in a lane and how the cables run between them. Pixels, no DOM. */

export interface Point {
  x: number;
  y: number;
}

export const PITCH = 184;
export const HALF = 70;
/** The part of a lane that scrolls (a whole number of pixels at every usual scaling); the cable leaves it on the right for "Playing on". */
export const VIEW = 792;
export const HEIGHT = 190;
const SOURCE: Point = { x: 40, y: 78 };
const BUS = 182;
/** Both cable parts run on past the join and are cut there, so the glow has no seam. */
export const OVER = 30;

export const source = SOURCE;

/** The resting place of the module at a position. Every second one hangs lower. */
export const slot = (index: number): Point => ({
  x: 162 + index * PITCH,
  y: SOURCE.y + (index % 2 ? 24 : 0),
});

export function width(count: number): number {
  const end = slot(Math.max(0, count - 1)).x + HALF + 6;
  // Room for the last module to scroll clear of the fade at the edge.
  return end > VIEW ? end + 46 : VIEW;
}

/** The position nearest to a module that is being dragged. */
export const nearest = (x: number, count: number): number =>
  Math.max(0, Math.min(count - 1, Math.round((x - slot(0).x) / PITCH)));

export function move<T>(list: readonly T[], from: number, to: number): T[] {
  const next = [...list];
  next.splice(to, 0, ...next.splice(from, 1));
  return next;
}

const curve = (a: Point, b: Point): string => {
  const middle = (a.x + b.x) / 2;
  return `C${middle} ${a.y} ${middle} ${b.y} ${b.x} ${b.y}`;
};

export interface Wires {
  /** From the source, through the skipped modules, to the one in use and out. */
  live: string;
  /** The dead cable after the one in use. */
  rest: string;
  /** Where the "else" labels go, and whether the live cable passes there. */
  links: (Point & { lit: boolean })[];
}

/** `live` is the position of the module in use, or -1. */
export function wires(at: readonly Point[], live: number, end: number): Wires {
  let lit = `M${SOURCE.x} ${SOURCE.y}`;
  let rest = '';
  const links: Wires['links'] = [];
  let from = SOURCE;
  at.forEach((p, i) => {
    const into = { x: p.x - HALF, y: p.y };
    const piece = curve(from, into);
    if (i <= live) lit += `${piece}L${i === live ? p.x : p.x + HALF} ${p.y}`;
    else rest += `M${from.x} ${from.y}${piece}`;
    if (i) links.push({ x: (from.x + into.x) / 2, y: (from.y + into.y) / 2, lit: i <= live });
    from = { x: p.x + HALF, y: p.y };
  });
  const used = at[live];
  if (!used) return { live: '', rest, links };
  const down = used.x + 18;
  lit += `L${down} ${used.y}L${down} ${BUS - 14}Q${down} ${BUS} ${down + 14} ${BUS}L${end + OVER} ${BUS}`;
  return { live: lit, rest, links };
}

/** The last bit, outside the scrolling part, up into the "Playing on" box. */
export const OUTLET = `M${-OVER} ${BUS}H8C36 ${BUS} 6 ${SOURCE.y + 1} 36 ${SOURCE.y + 1}`;
