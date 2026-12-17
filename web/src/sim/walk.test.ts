import { describe, expect, it } from "vitest";
import { STEP_MS, WalkLoop, type Steppable } from "./walk";

/** Counts what the loop asks of the simulator. */
function fakeSim() {
  const calls = { auto: 0, manual: 0, lastVelocity: [0, 0] as [number, number] };
  const sim: Steppable = {
    advance: (n) => void (calls.auto += n),
    step: (vx, vy) => {
      calls.manual += 1;
      calls.lastVelocity = [vx, vy];
    },
  };
  return { sim, calls };
}

/** Plays animation frames every 16 ms from `from` for `ms`. */
function play(loop: WalkLoop, from: number, ms: number) {
  for (let t = from; t <= from + ms; t += 16) loop.frame(t);
  return from + ms;
}

describe("the walk loop", () => {
  it("the store moves within two seconds without any input", () => {
    const { sim, calls } = fakeSim();
    const loop = new WalkLoop(sim, { reducedMotion: false });
    play(loop, 0, 2000);
    expect(calls.auto).toBeGreaterThan(0);
    expect(calls.manual).toBe(0);
  });

  it("a key press takes over from the demo walk", () => {
    const { sim, calls } = fakeSim();
    const loop = new WalkLoop(sim, { reducedMotion: false });
    let t = play(loop, 0, 500);
    loop.move(1, 0);
    const auto = calls.auto;
    t = play(loop, t + 16, 500);
    expect(calls.auto).toBe(auto);
    expect(calls.manual).toBeGreaterThan(20);
    expect(loop.manual).toBe(true);
  });

  it("a hidden tab pauses the walk", () => {
    const { sim, calls } = fakeSim();
    const loop = new WalkLoop(sim, { reducedMotion: false });
    let t = play(loop, 0, 1000);
    const before = calls.auto;
    loop.setHidden(true);
    // Browsers still fire the odd frame in a hidden tab.
    for (let i = 0; i < 60; i++) loop.frame((t += 1000));
    loop.setHidden(false);
    loop.frame((t += 16));
    loop.frame((t += 16));
    expect((calls.auto - before) * STEP_MS).toBeLessThan(100);
  });

  it("a long stall does not fast-forward the walk", () => {
    const { sim, calls } = fakeSim();
    const loop = new WalkLoop(sim, { reducedMotion: false });
    loop.frame(0);
    loop.frame(5000);
    expect(calls.auto * STEP_MS).toBeLessThanOrEqual(250);
  });

  it("pause stops the walk and resume carries on", () => {
    const { sim, calls } = fakeSim();
    const loop = new WalkLoop(sim, { reducedMotion: false });
    let t = play(loop, 0, 300);
    loop.paused = true;
    const before = calls.auto;
    t = play(loop, t + 16, 1000);
    expect(calls.auto).toBe(before);
    loop.paused = false;
    play(loop, t + 16, 300);
    expect(calls.auto).toBeGreaterThan(before);
  });

  it("reduced motion waits before moving", () => {
    const { sim, calls } = fakeSim();
    const loop = new WalkLoop(sim, { reducedMotion: true });
    const t = play(loop, 0, 3000);
    expect(calls.auto + calls.manual).toBe(0);
    loop.start();
    play(loop, t + 16, 300);
    expect(calls.auto).toBeGreaterThan(0);
  });

  it("gives a blend between steps for smooth drawing", () => {
    const { sim } = fakeSim();
    const loop = new WalkLoop(sim, { reducedMotion: false });
    loop.frame(0);
    const { alpha } = loop.frame(30);
    expect(alpha).toBeGreaterThanOrEqual(0);
    expect(alpha).toBeLessThan(1);
    expect(alpha).toBeCloseTo(0.5, 5);
  });
});
