import type { Crowd, DriverName } from "./engine";

export interface LinkState {
  seed: number;
  crowd: Crowd;
  driver: DriverName;
  /** One of the fast, hard walks from the test set; only replays use it. */
  hard?: boolean;
}

export const DEFAULTS: LinkState = { seed: 7, crowd: "normal", driver: "astar" };

const CROWDS: readonly string[] = ["empty", "normal", "busy"];
// The learned driver joins once it is trained.
const DRIVERS: readonly string[] = ["bug2", "dijkstra", "astar"];

/** A link to this store, crowd and driver. The seed picks the store. */
export function toLink(state: LinkState, base = location.href) {
  const url = new URL(base);
  url.search = new URLSearchParams({ seed: String(state.seed), crowd: state.crowd, driver: state.driver, ...(state.hard ? { hard: "1" } : {}) }).toString();
  return url.toString();
}

/** The state a link holds; anything missing or broken takes its default. */
export function fromLink(href: string): LinkState {
  let q: URLSearchParams;
  try {
    q = new URL(href).searchParams;
  } catch {
    return DEFAULTS;
  }
  const seed = Number(q.get("seed"));
  const crowd = q.get("crowd") ?? "";
  const driver = q.get("driver") ?? "";
  return {
    seed: q.has("seed") && Number.isInteger(seed) && seed >= 0 && seed < 2 ** 32 ? seed : DEFAULTS.seed,
    crowd: CROWDS.includes(crowd) ? (crowd as Crowd) : DEFAULTS.crowd,
    driver: DRIVERS.includes(driver) ? (driver as DriverName) : DEFAULTS.driver,
    ...(q.get("hard") === "1" ? { hard: true } : {}),
  };
}
