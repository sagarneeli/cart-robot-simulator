export interface Box { x: number; y: number; w: number; h: number }
/** colors: mean RGB (0-1) of the torso, then of the legs. No face features. */
export interface Person { box: Box; colors: number[]; heightRatio: number }
export interface Seen { people: Person[]; gesture?: "up" | "palm" }
/** index: who in the latest frame is the target, -1 while unseen. */
export interface Lock { colors: number[]; box: Box; index: number; misses: number }

const MATCH = 0.35;
const GIVE_UP = 30; // frames, about 2 s at 15 a second
const STEP = 0.25; // how far across the picture someone can move between pictures
const ANYWHERE = 15; // after about 1 s unseen, they may come back anywhere

const centre = (b: Box) => [b.x + b.w / 2, b.y + b.h / 2];
const gap = (a: number[], b: number[]) => Math.hypot(...a.map((v, i) => v - b[i]));

/** Locks onto the largest person, then keeps the lock by clothing colour. */
export function choose(people: Person[], lock?: Lock): Lock | undefined {
  if (!lock) {
    if (!people.length) return undefined;
    const index = people.reduce((best, p, i) => (p.box.w * p.box.h > people[best].box.w * people[best].box.h ? i : best), 0);
    return { colors: people[index].colors, box: people[index].box, index, misses: 0 };
  }
  let index = -1;
  let score = Infinity;
  people.forEach((p, i) => {
    const look = gap(p.colors, lock.colors);
    const s = look + 0.5 * gap(centre(p.box), centre(lock.box));
    const near = lock.misses >= ANYWHERE || gap(centre(p.box), centre(lock.box)) < STEP;
    if (look < MATCH && near && s < score) [index, score] = [i, s];
  });
  if (index < 0) return lock.misses + 1 >= GIVE_UP ? undefined : { ...lock, index: -1, misses: lock.misses + 1 };
  const p = people[index];
  return { colors: lock.colors.map((c, i) => 0.9 * c + 0.1 * p.colors[i]), box: p.box, index, misses: 0 };
}
