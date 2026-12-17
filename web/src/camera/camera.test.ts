import { describe, expect, it } from "vitest";
import { distance } from "./distance";
import { choose, type Person } from "./identity";
import { drive, move, signal } from "./follow";

const person = (x: number, w: number, colors: number[]): Person => ({
  box: { x, y: 0.1, w, h: 0.8 },
  colors,
  heightRatio: 0.8,
});
const RED = [0.8, 0.1, 0.1, 0.2, 0.2, 0.3];
const BLUE = [0.1, 0.2, 0.8, 0.6, 0.6, 0.5];

describe("distance", () => {
  it("is 2 m at the height seen while calibrating, and grows as people shrink", () => {
    const at2 = distance(0.5, 0.5);
    expect(at2.metres).toBeCloseTo(2);
    expect(at2.low).toBeLessThan(2);
    expect(at2.high).toBeGreaterThan(2);
    expect(distance(0.25, 0.5).metres).toBeCloseTo(4);
  });
  it("never divides by zero", () => {
    expect(Number.isFinite(distance(0, 0.5).metres)).toBe(true);
  });
});

describe("choose", () => {
  it("locks onto the largest person first", () => {
    const lock = choose([person(0.1, 0.1, BLUE), person(0.5, 0.3, RED)]);
    expect(lock?.index).toBe(1);
  });
  it("keeps the lock by clothing when a larger person walks through", () => {
    let lock = choose([person(0.4, 0.2, RED)]);
    lock = choose([person(0.3, 0.4, BLUE), person(0.45, 0.2, RED)], lock);
    expect(lock?.index).toBe(1);
    lock = choose([person(0.5, 0.2, RED), person(0.1, 0.4, BLUE)], lock);
    expect(lock?.index).toBe(0);
  });
  it("does not jump across the picture to someone dressed alike", () => {
    const ALIKE = RED.map((c) => c + 0.05);
    let lock = choose([person(0.4, 0.2, RED)]);
    lock = choose([person(0.8, 0.2, ALIKE)], lock);
    expect(lock?.index).toBe(-1);
    for (let i = 0; i < 15; i++) lock = choose([], lock);
    lock = choose([person(0.8, 0.2, ALIKE)], lock);
    expect(lock?.index).toBe(0);
  });
  it("waits for the person, then lets go after two seconds unseen", () => {
    let lock = choose([person(0.4, 0.2, RED)]);
    lock = choose([person(0.3, 0.4, BLUE)], lock);
    expect(lock?.index).toBe(-1);
    for (let i = 0; i < 40 && lock; i++) lock = choose([], lock);
    expect(lock).toBeUndefined();
  });
});

describe("follow", () => {
  it("drives toward a person ahead and stops at 1.2 m", () => {
    expect(drive({ bearing: 0, metres: 3 }, true).speed).toBeGreaterThan(0);
    expect(drive({ bearing: 0, metres: 1.2 }, true).speed).toBe(0);
    expect(drive({ bearing: 0, metres: 3 }, false)).toEqual({ turn: 0, speed: 0 });
    expect(drive(undefined, true)).toEqual({ turn: 0, speed: 0 });
  });
  it("turns toward a person on the right", () => {
    expect(drive({ bearing: 0.3, metres: 2 }, true).turn).toBeGreaterThan(0);
  });
  it("moves the cart forward along its heading", () => {
    const p = move({ x: 0, y: 0, heading: 0 }, { turn: 0, speed: 1 }, 0.5);
    expect(p.x).toBeCloseTo(0);
    expect(p.y).toBeCloseTo(0.5);
  });
  it("reads one raised arm as follow and two as pause", () => {
    const pose = (l: number, r: number) => ({ nose: 0.3, leftWrist: l, rightWrist: r });
    expect(signal(pose(0.2, 0.6))).toBe("up");
    expect(signal(pose(0.2, 0.25))).toBe("palm");
    expect(signal(pose(0.6, 0.6))).toBeUndefined();
  });
});
