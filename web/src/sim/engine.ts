import catalog from "../../../catalog/store.json";
import type { Rect, StoreData } from "../store/scene";
import init, { Sim } from "./pkg/sim_wasm.js";

export { Sim };
export type Crowd = "empty" | "normal" | "busy";
export type DriverName = "bug2" | "dijkstra" | "astar" | "learned";

let ready: Promise<unknown> | null = null;
/** Loads the WebAssembly simulator once. */
export function loadEngine() {
  return (ready ??= init());
}

const departmentColor = new Map(catalog.departments.map((d) => [d.id, d.color]));
const productColor = catalog.products.map((p) => departmentColor.get(p.department) ?? "#9a948a");
const productId = catalog.products.map((p) => p.id);

/** A walk through store `seed`: the demo shopper walks by itself until the visitor moves. */
export function openWalk(seed: number, crowd: Crowd, driver: DriverName, hard = false) {
  return Sim.fromWalk(JSON.stringify({ seed, crowd, hard, command: "follow" }), driver);
}

/** The floor plan and products, for building the 3D store once. */
export function storeData(sim: Sim): StoreData {
  const f = sim.floor();
  const [width, depth, shelfCount] = [f[0], f[1], f[2]];
  const rects: Rect[] = [];
  for (let i = 3; i + 3 < f.length; i += 4) rects.push({ x0: f[i], y0: f[i + 1], x1: f[i + 2], y1: f[i + 3] });
  const s = sim.slots();
  const slots = [];
  for (let i = 0; i < s.length; i += 4) slots.push({ x: s[i], y: s[i + 1], color: productColor[s[i + 2]] ?? "#9a948a", product: productId[s[i + 2]] ?? "", aisle: s[i + 3] });
  return { width, depth, shelves: rects.slice(0, shelfCount), checkouts: rects.slice(shelfCount), slots, shopper: sim.shopperLooks() };
}
