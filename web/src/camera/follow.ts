/** The camera-mode rule: turn toward the person and keep 1.2 m away.
 *  bearing in radians, positive to the right; turn positive is clockwise. */
export interface Target { bearing: number; metres: number }
export interface Pose { x: number; y: number; heading: number }
export interface Drive { turn: number; speed: number }

const KEEP = 1.2;
const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

export function drive(target: Target | undefined, following: boolean): Drive {
  if (!target || !following) return { turn: 0, speed: 0 };
  return { turn: clamp(1.5 * target.bearing, -1.2, 1.2), speed: clamp(0.8 * (target.metres - KEEP), 0, 1.2) };
}

/** Heading 0 faces +y on the floor plan. */
export function move(p: Pose, d: Drive, dt: number): Pose {
  const heading = p.heading + d.turn * dt;
  return { x: p.x + Math.sin(heading) * d.speed * dt, y: p.y + Math.cos(heading) * d.speed * dt, heading };
}

/** Image y grows downward. One wrist above the nose means follow, both mean pause. */
export function signal(p: { nose: number; leftWrist: number; rightWrist: number }): "up" | "palm" | undefined {
  const up = Number(p.leftWrist < p.nose) + Number(p.rightWrist < p.nose);
  return up === 2 ? "palm" : up === 1 ? "up" : undefined;
}
