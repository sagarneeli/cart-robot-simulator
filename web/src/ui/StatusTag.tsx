import type { DriverName } from "../sim/engine";
import type { WalkStatus } from "../sim/useWalk";

export const DRIVER_NAMES: Record<DriverName, string> = {
  bug2: "Bug2",
  dijkstra: "Dijkstra",
  astar: "A*",
  learned: "Learned",
};

const WORD = { following: "Following", searching: "Looking", lost: "Lost" } as const;

function sentence(status: WalkStatus | null, driver: DriverName, paused: boolean) {
  const name = DRIVER_NAMES[driver];
  if (!status) return "Loading the store.";
  const now =
    status.state === "following"
      ? `Following the shopper with ${name}.`
      : status.state === "searching"
        ? `Looking for the shopper with ${name}.`
        : `The shopper is lost. ${name} is searching.`;
  return (paused ? "Paused. " : "") + now;
}

interface Props {
  status: WalkStatus | null;
  driver: DriverName;
  paused: boolean;
  waiting: boolean;
  touch: boolean;
  loading: boolean;
  /** What the cart made of the last thing typed to it. */
  heard?: string | null;
  onStart: () => void;
}

/** The shelf-edge tag in the top left: what the cart is doing, in a word and a number. */
export function StatusTag({ status, driver, paused, waiting, touch, loading, heard, onStart }: Props) {
  const state = status?.state ?? "searching";
  const hint = waiting
    ? null
    : status?.mode === "you"
      ? "You are the shopper."
      : touch
        ? "Demo walk. Use the stick to walk yourself."
        : "Demo walk. Arrow keys or WASD to walk yourself.";
  return (
    <section className="tag status-tag" aria-label="Cart status" data-state={paused ? "paused" : state}>
      <p className="sr-only" role="status">
        {sentence(status, driver, paused)}
      </p>
      <div className="status-row" aria-hidden="true">
        <span className="dot" />
        <span className="word">{loading ? "Loading" : paused ? "Paused" : WORD[state]}</span>
        <span className="confidence">{status ? Math.round(status.confidence * 100) : 0}%</span>
      </div>
      <div className="measure" aria-hidden="true">
        <span className="number">{status ? status.distance.toFixed(1) : "0.0"}</span>
        <span className="unit">m to the shopper</span>
      </div>
      <p className="meta">
        <span>Driver</span> {DRIVER_NAMES[driver]}
        {status?.stopped && <span className="stop"> · safety stop</span>}
      </p>
      <p className="heard" aria-live="polite">
        {heard}
      </p>
      {waiting ? (
        <button className="button primary" onClick={onStart}>
          Start the walk
        </button>
      ) : (
        <p className="hint">{hint}</p>
      )}
    </section>
  );
}
