import type { Rect } from "../store/scene";

export interface Slot {
  x: number;
  y: number;
  product: string;
  aisle: number;
}

export interface Stop {
  id: string;
  x: number;
  y: number;
  aisle: number;
}

type Point = [number, number];

/** Spots to visit in order, each time the nearest one left. Products the store has no spot for are skipped. */
export function plan(ids: string[], slots: Slot[], from: Point): Stop[] {
  // ponytail: nearest-next by straight distance; good enough for a dozen items.
  const left = new Set(ids);
  const stops: Stop[] = [];
  let [x, y] = from;
  while (left.size) {
    let best: Slot | null = null;
    for (const s of slots) if (left.has(s.product) && (!best || Math.hypot(s.x - x, s.y - y) < Math.hypot(best.x - x, best.y - y))) best = s;
    if (!best) break;
    left.delete(best.product);
    stops.push({ id: best.product, x: best.x, y: best.y, aisle: best.aisle });
    [x, y] = [best.x, best.y];
  }
  return stops;
}

/** The nearest spot not yet picked within `reach` metres, or null. */
export function nearby(stops: Stop[], picked: Set<string>, at: Point, reach = 1.5): Stop | null {
  let best: Stop | null = null;
  for (const s of stops) {
    const d = Math.hypot(s.x - at[0], s.y - at[1]);
    if (!picked.has(s.id) && d <= reach && (!best || d < Math.hypot(best.x - at[0], best.y - at[1]))) best = s;
  }
  return best;
}

const PAD = 0.25;

function clear(a: Point, b: Point, shelves: Rect[]) {
  const n = Math.max(1, Math.ceil(Math.hypot(b[0] - a[0], b[1] - a[1]) / 0.1));
  for (let i = 0; i <= n; i++) {
    const [x, y] = [a[0] + ((b[0] - a[0]) * i) / n, a[1] + ((b[1] - a[1]) * i) / n];
    if (shelves.some((r) => x > r.x0 - PAD && x < r.x1 + PAD && y > r.y0 - PAD && y < r.y1 + PAD)) return false;
  }
  return true;
}

const length = (p: Point[]) => p.slice(1).reduce((sum, q, i) => sum + Math.hypot(q[0] - p[i][0], q[1] - p[i][1]), 0);

/** A line through the points that goes round shelves by the cross aisles, for drawing on the floor. */
export function walkway(points: Point[], shelves: Rect[]): Point[] {
  const out: Point[] = points.slice(0, 1);
  const ys = shelves.flatMap((r) => [r.y0 - 0.55, r.y1 + 0.55]);
  const xs = shelves.flatMap((r) => [r.x0 - 0.55, r.x1 + 0.55]);
  for (let i = 1; i < points.length; i++) {
    const [a, b] = [points[i - 1], points[i]];
    let best: Point[] = [b];
    if (!clear(a, b, shelves)) {
      const ways: Point[][] = [...ys.map((y): Point[] => [[a[0], y], [b[0], y], b]), ...xs.map((x): Point[] => [[x, a[1]], [x, b[1]], b])];
      const good = ways.filter((w) => clear(a, w[0], shelves) && clear(w[0], w[1], shelves) && clear(w[1], w[2], shelves));
      if (good.length) best = good.reduce((p, q) => (length([a, ...q]) < length([a, ...p]) ? q : p));
    }
    out.push(...best);
  }
  return out;
}
