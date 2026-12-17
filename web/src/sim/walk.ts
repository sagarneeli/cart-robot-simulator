/** One simulator step, as the Rust side defines it (50 steps a second). */
export const STEP_MS = 20;
/** The most walk a single frame may play; longer stalls are dropped. */
const MAX_CATCH_UP_MS = 250;

/** The part of the simulator the loop drives. */
export interface Steppable {
  /** Plays the demo walk forward. */
  advance(steps: number): void;
  /** Moves the visitor's shopper at (vx, vy) metres a second for one step. */
  step(vx: number, vy: number): void;
}

/**
 * Turns animation frames into fixed simulator steps. Starts on a demo walk,
 * hands control to the visitor on their first move, and never fast-forwards
 * after a hidden tab or a stall.
 */
export class WalkLoop {
  paused = false;
  manual = false;
  private started: boolean;
  private hidden = false;
  private last: number | null = null;
  private owed = 0;
  private velocity: [number, number] = [0, 0];

  constructor(
    private sim: Steppable,
    options: { reducedMotion: boolean },
  ) {
    this.started = !options.reducedMotion;
  }

  get waiting() {
    return !this.started;
  }

  /** Starts the demo walk when reduced motion held it back. */
  start() {
    this.started = true;
  }

  /** The visitor's wish, in metres a second on the floor. Takes over the walk. */
  move(vx: number, vy: number) {
    this.manual = true;
    this.started = true;
    this.velocity = [vx, vy];
  }

  setHidden(hidden: boolean) {
    this.hidden = hidden;
    this.last = null;
  }

  /** Call once per animation frame. Returns the steps played and the blend toward the next one. */
  frame(now: number): { steps: number; alpha: number } {
    const since = this.last === null ? 0 : now - this.last;
    this.last = now;
    if (this.hidden || this.paused || !this.started) {
      this.owed = 0;
      return { steps: 0, alpha: 0 };
    }
    this.owed += Math.min(since, MAX_CATCH_UP_MS);
    let steps = 0;
    while (this.owed >= STEP_MS) {
      this.owed -= STEP_MS;
      steps += 1;
    }
    if (steps) {
      if (this.manual) for (let i = 0; i < steps; i++) this.sim.step(this.velocity[0], this.velocity[1]);
      else this.sim.advance(steps);
    }
    return { steps, alpha: this.owed / STEP_MS };
  }
}
