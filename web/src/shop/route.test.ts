import { describe, expect, it } from "vitest";
import { nearby, plan, walkway } from "./route";

const slots = [
  { x: 1, y: 5, product: "a", aisle: 1 },
  { x: 9, y: 5, product: "b", aisle: 3 },
  { x: 5, y: 5, product: "c", aisle: 2 },
  { x: 5, y: 8, product: "c", aisle: 2 },
];

describe("route", () => {
  it("visits the nearest next spot, and skips products with no spot", () => {
    expect(plan(["b", "a", "c", "zzz"], slots, [0, 0]).map((s) => s.id)).toEqual(["a", "c", "b"]);
  });

  it("offers a pick only within 1.5 m of an unpicked spot", () => {
    const stops = plan(["a", "b"], slots, [0, 0]);
    expect(nearby(stops, new Set(), [1.9, 5.9])?.id).toBe("a");
    expect(nearby(stops, new Set(["a"]), [1.9, 5.9])).toBeNull();
    expect(nearby(stops, new Set(), [3, 5])).toBeNull();
  });

  it("walks round shelves instead of through them", () => {
    const shelf = { x0: 2, y0: 2, x1: 3, y1: 8 };
    const line = walkway([[1, 5], [4, 5]], [shelf]);
    expect(line.length).toBeGreaterThan(2);
    for (let i = 1; i < line.length; i++) {
      const [[ax, ay], [bx, by]] = [line[i - 1], line[i]];
      for (let t = 0; t <= 1; t += 0.05) {
        const [x, y] = [ax + (bx - ax) * t, ay + (by - ay) * t];
        expect(x > shelf.x0 && x < shelf.x1 && y > shelf.y0 && y < shelf.y1).toBe(false);
      }
    }
  });
});
