import { useEffect, useRef, useState } from "react";
import type { Frame, StoreData } from "../store/scene";
import { loadEngine, openWalk, storeData, type Crowd, type DriverName, type Sim } from "./engine";
import { WalkLoop } from "./walk";

export interface WalkOptions {
  seed: number;
  crowd: Crowd;
  driver: DriverName;
  hard?: boolean;
  reducedMotion: boolean;
}

export interface WalkStatus {
  state: "following" | "searching" | "lost";
  confidence: number;
  /** Metres between the cart and where it thinks the shopper is. */
  distance: number;
  tick: number;
  cart: [number, number];
  shopper: [number, number];
  mode: "demo" | "you";
  stopped: boolean;
}

export interface Walk {
  ready: boolean;
  error: string | null;
  store: StoreData | null;
  status: WalkStatus | null;
  loop: React.RefObject<WalkLoop | null>;
  sim: React.RefObject<Sim | null>;
  /** Called every animation frame with the newest step and the blend toward the next. */
  onFrame: React.RefObject<((frame: Frame, alpha: number, dt: number) => void) | null>;
}

const STATES = ["following", "searching", "lost"] as const;

function read(sim: Sim): Frame {
  return { view: sim.view(), people: sim.people(), scan: sim.scan(), path: sim.path() };
}

/** Runs one walk: loads the simulator, steps it on animation frames and reports status a few times a second. */
export function useWalk(options: WalkOptions): Walk {
  const { seed, crowd, reducedMotion, hard = false } = options;
  const sim = useRef<Sim | null>(null);
  const loop = useRef<WalkLoop | null>(null);
  const onFrame = useRef<Walk["onFrame"]["current"]>(null);
  const [store, setStore] = useState<StoreData | null>(null);
  const [status, setStatus] = useState<WalkStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const driver = useRef(options.driver);
  driver.current = options.driver;

  useEffect(() => {
    let raf = 0;
    let alive = true;
    let last = performance.now();
    let lastStatus = 0;
    loadEngine()
      .then(() => {
        if (!alive) return;
        const s = openWalk(seed, crowd, driver.current, hard);
        sim.current = s;
        const l = new WalkLoop(s, { reducedMotion });
        loop.current = l;
        let frame = read(s);
        setStore(storeData(s));
        const onVisibility = () => l.setHidden(document.visibilityState === "hidden");
        document.addEventListener("visibilitychange", onVisibility);
        onVisibility();
        const tick = (now: number) => {
          raf = requestAnimationFrame(tick);
          const dt = Math.min(0.1, (now - last) / 1000);
          last = now;
          const { steps, alpha } = l.frame(now);
          if (steps) frame = read(s);
          onFrame.current?.(frame, alpha, dt);
          if (now - lastStatus > 250) {
            lastStatus = now;
            const v = frame.view;
            setStatus({
              state: STATES[v[7]] ?? "searching",
              confidence: v[10],
              distance: Math.hypot(v[8] - v[16], v[9] - v[17]),
              tick: v[15],
              cart: [v[0], v[1]],
              shopper: [v[4], v[5]],
              mode: l.manual ? "you" : "demo",
              stopped: v[14] > 0.5,
            });
          }
        };
        raf = requestAnimationFrame(tick);
        cleanup = () => {
          document.removeEventListener("visibilitychange", onVisibility);
          s.free();
        };
      })
      .catch((e: unknown) => alive && setError(e instanceof Error ? e.message : String(e)));
    let cleanup = () => {};
    return () => {
      alive = false;
      cancelAnimationFrame(raf);
      cleanup();
      sim.current = null;
      loop.current = null;
    };
  }, [seed, crowd, reducedMotion, hard]);

  useEffect(() => {
    sim.current?.setDriver(options.driver);
  }, [options.driver]);

  return { ready: !!store, error, store, status, loop, sim, onFrame };
}
