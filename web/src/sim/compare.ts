import type { DriverName } from "./engine";

/** One driver's run on the visitor's walk. Paths hold x, y pairs, one every 5 steps (0.1 s). */
export interface DriverRun {
  driver: DriverName;
  steps: number;
  cart: Float32Array;
  shopper: Float32Array;
  /** Share of the time within 3 m of the shopper. */
  near: number;
  contacts: number;
  stops: number;
  lost: boolean;
}

/** The drivers a comparison runs. The learned one joins once it is trained. */
export const COMPARED: DriverName[] = ["astar", "dijkstra", "bug2"];

let worker: Worker | null = null;

/** Replays a recorded walk with every driver, off the main thread. `onProgress` gets 0 to 1. */
export function compareWalk(walk: Uint8Array, onProgress: (done: number) => void): Promise<DriverRun[]> {
  worker ??= new Worker(new URL("./compare.worker.ts", import.meta.url), { type: "module" });
  const w = worker;
  // ponytail: one comparison at a time; the Compare panel disables its button while one runs.
  return new Promise((resolve, reject) => {
    w.onmessage = (e: MessageEvent) => {
      const m = e.data as { progress?: number; runs?: DriverRun[]; error?: string };
      if (m.error) reject(new Error(m.error));
      else if (m.runs) resolve(m.runs);
      else if (m.progress !== undefined) onProgress(m.progress);
    };
    w.onerror = (e) => reject(new Error(e.message || "The comparison stopped."));
    w.postMessage(walk);
  });
}
