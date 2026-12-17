import { describe, expect, it } from "vitest";
import { DEFAULTS, fromLink, toLink } from "./share";

const BASE = "https://example.test/";

describe("links", () => {
  it("restore the store, crowd and driver", () => {
    const state = { seed: 42, crowd: "busy", driver: "bug2" } as const;
    expect(fromLink(toLink(state, BASE))).toEqual(state);
  });

  it("open the default store when broken", () => {
    expect(fromLink(BASE + "?seed=banana&crowd=packed&driver=robot")).toEqual(DEFAULTS);
    expect(fromLink(BASE + "?seed=-3")).toEqual(DEFAULTS);
    expect(fromLink(BASE + "?seed=99999999999")).toEqual(DEFAULTS);
    expect(fromLink(BASE)).toEqual(DEFAULTS);
  });

  it("keep good parts of a half-broken link", () => {
    expect(fromLink(BASE + "?seed=12&crowd=nope")).toEqual({ ...DEFAULTS, seed: 12 });
  });

  it("fall back to A* while the learned driver is training", () => {
    expect(fromLink(BASE + "?driver=learned").driver).toBe("astar");
  });
});
