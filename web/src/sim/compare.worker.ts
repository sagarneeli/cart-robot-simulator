import { COMPARED, type DriverRun } from "./compare";
import { loadEngine, Sim } from "./engine";

const post = (m: unknown, transfer: Transferable[] = []) =>
  (self as unknown as { postMessage(m: unknown, t: Transferable[]): void }).postMessage(m, transfer);

self.onmessage = async (e: MessageEvent<Uint8Array>) => {
  try {
    await loadEngine();
    const runs: DriverRun[] = [];
    for (const [i, driver] of COMPARED.entries()) {
      const sim = Sim.replay(e.data, driver);
      const steps = sim.remaining();
      const cart: number[] = [];
      const shopper: number[] = [];
      while (sim.remaining() > 0) {
        sim.playRecorded(5);
        const v = sim.view();
        cart.push(v[0], v[1]);
        shopper.push(v[4], v[5]);
        if (cart.length % 400 === 0) post({ progress: (i + 1 - sim.remaining() / Math.max(1, steps)) / COMPARED.length });
      }
      const s = JSON.parse(sim.score()) as { near: number; contacts: number; safety_stops: number; lost: boolean };
      sim.free();
      runs.push({ driver, steps, cart: new Float32Array(cart), shopper: new Float32Array(shopper), near: s.near, contacts: s.contacts, stops: s.safety_stops, lost: s.lost });
      post({ progress: (i + 1) / COMPARED.length });
    }
    post({ runs }, runs.flatMap((r) => [r.cart.buffer, r.shopper.buffer]));
  } catch (err) {
    post({ error: err instanceof Error ? err.message : String(err) });
  }
};
