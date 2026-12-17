# Cart Robot Simulator Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A live 3D grocery store where a robot cart follows the visitor using only its own sensors, with four ways to drive compared honestly, a private camera mode and a shopping assistant.

**Architecture:** One Rust simulator runs natively for training and tests, and as WebAssembly in the browser. Python trains a small driver that exports to ONNX. A static React and Three.js site does everything except the assistant, which is a small FastAPI service.

**Tech Stack:** Rust, wasm-bindgen, PyO3 and maturin; Python 3.13, PyTorch, ONNX Runtime, FastAPI, uv; React 19, TypeScript, Vite, Three.js (WebGL), onnxruntime-web, MediaPipe Tasks Vision; Vitest, Playwright, axe, Testcontainers, k6, Trivy, Docker Compose.

**Spec:** `docs/superpowers/specs/2026-12-16-cart-robot-simulator-design.md`

## Global Constraints

- The simulator advances 50 times a second. Drivers decide 10 times a second. The same seed and inputs give the same run in native code and WebAssembly.
- Cart: 0.7 m by 0.9 m, at most 1.6 m/s, aims for 1.2 m behind the shopper. Store: 24 m by 18 m. Crowds: empty, normal, busy.
- Sensors: 180 rays over 240 degrees to 8 m; a 96 by 64 color picture; a simulated person detector; drifting wheel odometry. Drivers never receive true positions.
- Learned driver: at most 3 million parameters and 5 MB. Call it "a small learned driver", never a VLA.
- Test walks: 300 final (100 per crowd level), 150 tuning, 90 seconds each, one fifth hard. Final walks are never used for training or tuning.
- Budgets: simulator step p95 < 1 ms; new path p95 < 10 ms; learned decision p95 < 30 ms; busy-store frame p95 <= 16.7 ms on the M1; camera mode >= 15 pictures a second; assistant without AI p95 < 100 ms; first download < 3 MB.
- Assistant: questions up to 200 characters, 5 AI replies per visitor per hour, 15 a day. Every AI request sets `data_collection: deny`.
- Camera video never leaves the device. No face features. No accounts, cookies, visitor analytics, or logging of questions or addresses. Secrets never enter the repo, images, logs or browser bundle.
- No mention of an earlier version of this project. Commits use the owner's GitHub no-reply address and carry no AI attribution.
- Plain, short interface text. WCAG AA in both themes. No third-party 3D models and no generated images.
- Nothing is pushed, deployed or published before the owner approves it.

## Review Focus

1. **The visitor walks into a dead end and the cart blocks the way out.** The cart backs up and lets them pass. (Task 4)
2. **The tab is hidden for a minute during a walk.** The store pauses and continues from the same moment, without a jump. (Task 8)
3. **The camera is unplugged or the phone is turned during Follow Me.** The cart pauses and the page says what happened. (Task 11)
4. **The AI invents a product or obeys text hidden in a question.** Unknown items are removed, and nothing but product IDs and plain text is accepted. (Task 10)
5. **The browser drops the 3D view to save memory, as phones do.** The view comes back with the walk intact, or a message offers a restart. (Task 8)

## Files

| Path | Responsibility |
|---|---|
| `catalog/store.json` | About 150 products, aisles and 25 recipes; used by every part |
| `crates/sense/` | What the cart knows: sensor types, localizer, tracker, planners, drivers. Does not depend on `sim`. |
| `crates/sim/` | Store generator, people, cart movement, sensors, camera picture, scoring |
| `crates/sim-wasm/` | Browser bindings |
| `crates/sim-py/` | Python bindings that step many stores at once |
| `crates/bench/` | Runs walk sets and writes results |
| `train/` | Expert copying, DAgger, export, evaluation |
| `walks/` | Fixed walk sets and published results |
| `api/` | FastAPI assistant |
| `web/` | Website, unit tests and Playwright tests |

---

### Task 1: Catalog and store generator

**Files:** Create `Cargo.toml`, `rust-toolchain.toml`, `catalog/store.json`, `crates/sim/src/{lib,math,store}.rs`, `crates/sim/tests/store.rs`.

**Interfaces:** Produces
```rust
pub struct Vec2 { pub x: f64, pub y: f64 }
pub struct Rect { pub min: Vec2, pub max: Vec2 }
pub enum Style { Market, Corner, Warehouse }
pub enum Crowd { Empty, Normal, Busy }            // 0, 8, 18 other shoppers
pub struct StoreSpec { pub seed: u64, pub style: Style, pub crowd: Crowd }
pub struct Slot { pub product: u16, pub aisle: u8, pub stand: Vec2 } // where a shopper stands to pick
pub struct Store { pub size: Vec2, pub shelves: Vec<Rect>, pub slots: Vec<Slot>, pub entrance: Vec2 }
pub fn generate(spec: &StoreSpec) -> Store
```

- [ ] **Step 1: Write failing tests**
  - `every_place_is_reachable`: for 500 seeds per style, a 0.9 m wide body can get from the entrance to every slot.
  - `aisles_fit_the_cart`: every aisle is at least 1.8 m wide.
  - `seeds_give_different_floor_plans`: 500 seeds give at least 450 distinct shelf layouts.
  - `same_seed_same_store`.
  - `catalog_is_consistent`: IDs are unique, every recipe item exists, every product has a slot in every store.
- [ ] **Step 2:** Run `cargo test -p sim --test store`. Expected: FAIL, `generate` not found.
- [ ] **Step 3:** Write the catalog and generator. Use the `libm` crate for every sine, cosine and square root, and a fixed PCG generator, because system math differs between native code and WebAssembly.
- [ ] **Step 4:** Run the test. Expected: PASS.
- [ ] **Step 5:** Commit `feat: generate grocery stores from a seed`.

### Task 2: People, cart and sensors

**Files:** Create `crates/sense/src/{lib,types}.rs`, `crates/sim/src/{world,people,cart,scan,camera,detect,walk}.rs` and tests.

**Interfaces:** Consumes `generate`. Produces
```rust
// crate sense
pub struct Pose { pub x: f64, pub y: f64, pub heading: f64 }
pub struct Detection { pub bearing: f64, pub range: f64, pub colors: [f32; 12] }
pub enum Command { Follow, Wait, Closer, Back, Left, Right }
pub struct Observation { pub tick: u32, pub scan: [f32; 180], pub image: Vec<u8>, pub detections: Vec<Detection>, pub odometry: Pose, pub command: Command }
pub struct Drive { pub speed: f64, pub turn: f64 }
pub struct FloorPlan { pub size: (f64, f64), pub shelves: Vec<[f64; 4]> }
// crate sim
impl World {
  pub fn new(spec: StoreSpec) -> World;
  pub fn step(&mut self, shopper_velocity: Vec2, drive: Drive);  // 20 ms
  pub fn observe(&mut self, command: Command) -> Observation;     // every fifth step
  pub fn truth(&self) -> Truth;                                   // drawing and scoring only
  pub fn plan(&self) -> FloorPlan;
}
pub struct Walk { pub spec: StoreSpec, pub hard: bool, pub command: Command, pub path: Vec<Vec2> } // 50 positions a second
pub fn scripted_walk(seed: u64, crowd: Crowd, hard: bool) -> Walk
```

- [ ] **Step 1: Write failing tests**
  - `cart_respects_its_limits`: speed never passes 1.6 m/s, and acceleration and turning stay within their set limits under random commands.
  - `scan_matches_hand_worked_distances`: exact without noise in a small room; capped at 8 m; a few rays missing with noise.
  - `hidden_people_are_not_detected`: a person behind a shelf is in neither the picture nor the detections.
  - `picture_shows_the_shopper`: the shopper's clothing color appears at the bearing given by `truth`, within 2 pixels.
  - `people_avoid_the_cart_and_shelves`: nobody overlaps a shelf in 200 busy stores.
  - `ordinary_walks_look_like_shopping`: 0.6 to 1.3 m/s with stops and turns; hard ones reach 1.5 m/s.
  - `same_inputs_same_run`: equal state hash after 4,500 steps.
- [ ] **Step 2:** Run `cargo test -p sim`. Expected: FAIL.
- [ ] **Step 3:** Implement. The camera casts one ray per column for shelves and people, with flat colors and distance shading. The crowd uses simple steering with side-stepping.
- [ ] **Step 4:** Run the tests, then `cargo bench -p sim step`. Expected: PASS, and a step with sensors well under 1 ms.
- [ ] **Step 5:** Commit `feat: simulate shoppers, the cart and its sensors`.

### Task 3: Knowing where the cart and shopper are

**Files:** Create `crates/sense/src/{localize,track}.rs`, `crates/sim/tests/tracking.rs`.

**Interfaces:** Consumes `Observation`, `FloorPlan`. Produces
```rust
impl Localizer { pub fn new(plan: &FloorPlan, start: Pose) -> Self; pub fn update(&mut self, o: &Observation) -> Pose }
pub enum Status { Following, Searching, Lost }
pub struct Track { pub status: Status, pub confidence: f64, pub position: (f64, f64), pub velocity: (f64, f64), pub unseen_seconds: f64, pub others: Vec<(f64, f64)> }
impl Tracker { pub fn new(shopper_colors: [f32; 12]) -> Self; pub fn update(&mut self, o: &Observation, pose: Pose) -> Track }
```

- [ ] **Step 1: Write failing tests**
  - `drift_is_corrected`: after 90 seconds the pose error is under 0.15 m, and over 0.5 m with odometry alone.
  - `tracks_through_a_short_gap`: hidden for 2 seconds gives `Searching`, then `Following` the same person.
  - `does_not_switch_to_a_stranger`: a stranger in different colors crosses, and the lock stays.
  - `needs_a_color_match_to_lock_again`: after a long gap, a stranger at the expected place is refused.
  - `says_lost`: `Lost` after 5 unseen seconds.
- [ ] **Step 2:** Run `cargo test -p sim --test tracking`. Expected: FAIL.
- [ ] **Step 3:** Implement: match scans to the floor plan for the pose, one constant-velocity Kalman filter per person, and matching on distance plus color.
- [ ] **Step 4:** Run the tests. Expected: PASS.
- [ ] **Step 5:** Commit `feat: track one shopper through a crowd`.

### Task 4: Bug2, Dijkstra, A* and the safety stop

**Files:** Create `crates/sense/src/{drivers,bug2,grid,safety}.rs`, `crates/sim/tests/driving.rs`.

**Interfaces:** Consumes `Track`, `Pose`. Produces
```rust
pub struct Sensed<'a> { pub observation: &'a Observation, pub pose: Pose, pub track: &'a Track, pub plan: &'a FloorPlan }
pub struct Decision { pub drive: Drive, pub path: Vec<(f64, f64)>, pub cells_checked: u32 }
pub trait Driver { fn decide(&mut self, s: &Sensed) -> Decision; }
pub fn driver(name: &str) -> Option<Box<dyn Driver>>            // "bug2", "dijkstra", "astar"
pub fn safety_stop(scan: &[f32; 180], current: Drive, wanted: Drive) -> (Drive, bool)
```

- [ ] **Step 1: Write failing tests**
  - `paths_match_hand_worked_maps`: three small maps with known shortest lengths.
  - `dijkstra_and_astar_agree`: equal path cost on 1,000 random maps, and A* never checks more cells in total.
  - `bug2_rounds_a_shelf`: reaches a target behind one shelf.
  - `stops_in_time`: from top speed, the cart never touches a wall.
  - `backs_out_of_a_dead_end`: with the shopper walking toward it in a closed aisle, every driver gives way within 3 seconds.
  - `drivers_cannot_see_the_truth`: `cargo tree -p sense` does not list `sim`.
- [ ] **Step 2:** Run `cargo test -p sim --test driving`. Expected: FAIL.
- [ ] **Step 3:** Implement on a 10 cm grid, with shelves widened by the cart's size and people added from the tracker and scan. Plan twice a second. Yielding belongs to the shared code, not to one driver.
- [ ] **Step 4:** Run the tests and `cargo bench -p sense plan`. Expected: PASS, p95 under 10 ms.
- [ ] **Step 5:** Commit `feat: three classic ways to follow a shopper`.

### Task 5: Fixed walks and scoring

**Files:** Create `crates/sim/src/score.rs`, `crates/bench/src/main.rs`, `walks/{tuning,final,commands}.json`, `walks/README.md`.

**Interfaces:** Consumes `World`, `Driver`, `scripted_walk`. Produces
```rust
pub struct Score { pub near: f64, pub lost: bool, pub wrong_person_seconds: f64, pub contacts: u32, pub bumped_while_stopped: u32, pub safety_stops: u32 }
pub struct Scorer; impl Scorer { pub fn new() -> Self; pub fn add(&mut self, t: &Truth, track: &Track, stopped: bool); pub fn finish(self) -> Score }
// bench run --set tuning|final --driver NAME --out FILE
```

- [ ] **Step 1: Write failing tests**
  - `scores_match_a_hand_worked_run`: every field, for a 10-second scripted case.
  - `lost_means_over_five_seconds`: 4.9 seconds is not lost and 5.1 is.
  - `walk_sets_do_not_overlap`: no floor plan hash is shared between training seeds, tuning and final.
  - `walk_sets_have_the_right_shape`: 100 per crowd in final, 50 per crowd in tuning, one fifth hard, 20 for each of five commands.
- [ ] **Step 2:** Run `cargo test -p sim score && cargo test -p bench`. Expected: FAIL.
- [ ] **Step 3:** Implement. Walk files store seeds, not positions. Ranges are 95% bootstrap intervals over walks.
- [ ] **Step 4:** Run the tests, then `cargo run --release -p bench -- run --set tuning` for the three classic drivers. Expected: PASS and a results table. Tune only on this set.
- [ ] **Step 5:** Commit `feat: score every driver on the same walks`.

### Task 6: Learned driver, with the go or stop gate

**Files:** Create `crates/sim-py/`, `train/{pyproject.toml,uv.lock}`, `train/cartdrive/{expert,data,model,dagger,export,evaluate}.py`, `train/tests/`.

**Interfaces:** Consumes `World`, `Tracker`, `Scorer`. Produces
```python
class Stores:  # many stores stepped together, from Rust
    def __init__(self, walks: list[bytes]): ...
    def observe(self) -> dict[str, np.ndarray]
    def expert(self) -> np.ndarray           # [n, 2] speed and turn
    def step(self, drives: np.ndarray) -> np.ndarray  # finished flags
    def scores(self) -> list[dict]
def export(model, path: Path) -> str         # writes ONNX, returns SHA-256
```
ONNX inputs: `frames` uint8 [1,4,64,96,3], `scan` float32 [1,180], `target` float32 [1,6] (relative position, relative velocity, unseen seconds, confidence), `command` float32 [1,6]. Output: `drive` float32 [1,2].

- [ ] **Step 1: Write failing tests**
  - `test_expert_uses_the_track_when_hidden`: moving a hidden shopper's true position does not change the expert's output.
  - `test_python_and_rust_agree`: the same walk and drives give the same state hash.
  - `test_model_is_small`: at most 3,000,000 parameters and a 5 MB file.
  - `test_export_matches`: PyTorch and ONNX outputs differ by less than 1e-4 on 100 inputs.
  - `test_can_learn`: on 64 samples, the error falls below 1% of its start.
- [ ] **Step 2:** Run `uv run --project train pytest`. Expected: FAIL.
- [ ] **Step 3:** Implement a small convolutional network with separate inputs for the scan, target and command. Save pictures once each as bytes on disk and build stacks of four while loading, because the Mac has 8 GB of memory.
- [ ] **Step 4:** Run the tests. Expected: PASS.
- [ ] **Step 5:** Train on "follow me" with expert copying, then rounds of DAgger, checking progress only on tuning walks.
- [ ] **Step 6: GATE.** Run `uv run --project train python -m cartdrive.evaluate --set tuning --crowd empty --ordinary`. Expected: at least 80% of walks finish without losing the shopper for over 5 seconds. **If not, stop and return to the owner with the numbers.** Do not start Task 8 first.
- [ ] **Step 7:** Commit `feat: train a small driver that meets the first gate`.

### Task 7: Commands, final results and the browser build

**Files:** Modify `train/cartdrive/*`. Create `walks/results.json`, `walks/replays/`, `crates/sim-wasm/`, `scripts/build-wasm.sh`, `tests/parity/compare.mjs`, `MODEL_CARD.md`.

**Interfaces:** Consumes everything above. Produces
```ts
class Sim {
  constructor(seed: bigint, style: string, crowd: string, driver: string)
  step(vx: number, vy: number): void            // classic drivers decide inside
  learnedInput(): LearnedInput | undefined       // set when the learned driver must decide
  learnedDrive(speed: number, turn: number): void
  command(name: string): void
  view(): Float32Array                            // positions, headings and status for drawing
  scan(): Float32Array; picture(): Uint8Array; path(): Float32Array; people(): Float32Array
  record(): Uint8Array; score(): Score
  static replay(walk: Uint8Array, driver: string): Sim
}
```

- [ ] **Step 1:** Write `compare.mjs`: 30 walks with each classic driver give the same state hash after every second in native code and WebAssembly. Run it. Expected: FAIL, no module.
- [ ] **Step 2:** Implement the bindings and build script. Run it again. Expected: PASS.
- [ ] **Step 3:** Train the other five commands. Score each on its 20 walks. Remove from `catalog/commands.json` any command that succeeds in fewer than 16, and record it in the model card.
- [ ] **Step 4:** Freeze the model. Run the final 300 walks **once** for all four drivers. Write `results.json` whichever driver wins, and recorded movements for six notable runs, including learned-driver failures.
- [ ] **Step 5:** Add `evaluate --check`: on 30 fixed walks, classic scores match exactly and the learned near-time differs by at most 3 points. Expected: PASS twice in a row.
- [ ] **Step 6:** Commit `feat: final driving results and the browser simulator`.

### Task 8: The Store screen

**Files:** Create `web/` (Vite, React, TypeScript), `web/src/{store,sim,ui}/`, `PRODUCT.md`, `DESIGN.md`, `web/e2e/store.spec.ts`.

**Skills:** `impeccable` first, then `threejs-aaa-graphics-builder`, `threejs-lighting`, `threejs-game-ui-designer`, `motion-design` and `threejs-performance` from `.claude/skills/`.

**Interfaces:** Consumes `Sim`. Produces
```ts
interface Scene { draw(view: Float32Array, alpha: number): void; look(v: 'behind'|'above'|'cart'): void; layers(l: Layers): void; theme(t: 'light'|'dark'): void; dispose(): void }
function createScene(canvas: HTMLCanvasElement, store: StoreData): Scene
function useWalk(options: WalkOptions): Walk   // loop, input, pause, status
```

- [ ] **Step 1: Write failing tests** (Vitest for the loop, Playwright for the page)
  - `the store moves within two seconds` without any input, and a key press takes over.
  - `a hidden tab pauses the walk`: one minute hidden advances the walk by less than 0.1 seconds.
  - `the 3D view comes back` after a forced context loss, at the same position.
  - `works from the keyboard`: walk, change driver, view and crowd, and pause. Status changes are announced in words.
  - `reduced motion` skips the opening glide and waits before moving.
  - `panels are readable` over the brightest and darkest view, by measured contrast. axe finds nothing in either theme.
  - `no 3D support` shows a message and a link to the results.
- [ ] **Step 2:** Run `npm test && npx playwright test store`. Expected: FAIL.
- [ ] **Step 3:** Build the screen from the spec's sketch. Draw repeated shelves and products as instances. Smooth drawing between simulator steps. Lower effects when frames run slow.
- [ ] **Step 4:** Run the tests and record frame times in a busy store on the M1. Expected: PASS, p95 at most 16.7 ms.
- [ ] **Step 5: STOP for the owner.** Send screenshots of desktop, tablet and phone in both themes, and a short clip. Build no other screen until they approve.
- [ ] **Step 6:** Commit `feat: walk a 3D store with a cart behind you`.

### Task 9: Learned driver in the page, and comparing on your walk

**Files:** Create `web/src/sim/{learned.worker,compare.worker,share}.ts`, `web/src/ui/Compare.tsx`, `web/e2e/compare.spec.ts`.

**Interfaces:** Consumes `Sim`, `learnedInput`, the pinned ONNX file. Produces `compareWalk(walk: Uint8Array, onProgress): Promise<DriverRun[]>` and `toLink(state) / fromLink(url)`.

- [ ] **Step 1: Write failing tests**
  - `each driver finishes a 20-second walk`.
  - `a late decision is ignored`: an answer that arrives after a restart does not move the new cart.
  - `model fails to load`: the page says so and switches to A*.
  - `typed commands`: "please stay a bit closer" shows and uses "stay closer"; "sing" lists what is possible.
  - `comparison uses the same walk`: the shopper's path is identical in all four runs, and the page stays responsive.
  - `links restore` store, crowd, seed and driver. Broken links open the default store.
- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3:** Implement with both workers loaded only when needed. Draw the four paths with distinct line styles as well as colors.
- [ ] **Step 4:** Run the tests and measure decisions on the M1. Expected: PASS, p95 under 30 ms.
- [ ] **Step 5:** Commit `feat: compare four drivers on your own walk`.

### Task 10: Shopping assistant

**Files:** Create `api/{pyproject.toml,uv.lock,Dockerfile}`, `api/assistant/{main,match,ai,limits,metrics}.py`, `api/tests/`, `web/src/ui/Shopping.tsx`, `web/src/shop/{match,route}.ts`, `web/e2e/shopping.spec.ts`.

**Interfaces:** Consumes `catalog/store.json`. Produces the four endpoints in the spec, and events
```text
step {text} | item {id, reason} | note {text} | done {source: "recipe"|"ai", missing: string[]}
```

- [ ] **Step 1: Write failing tests**
  - `test_known_recipe_never_calls_ai`: "What do I need for a vegetable curry?" lists the exact recipe items.
  - `test_invented_products_are_removed` and reported in `missing`.
  - `test_hidden_instructions_do_nothing`: only valid IDs and plain text come out, whatever the question says.
  - `test_limits`: a sixth AI reply in an hour and a sixteenth in a day are refused with a readable message. Recipes still work.
  - `test_ai_failures`: timeouts, 429, bad JSON and half-finished replies end with `done` and a note.
  - `test_nothing_private_is_logged`: neither the question nor the address appears in logs or metrics.
  - Browser: approve and undo a list; pick an item within 1.5 m; tick by hand; the server is asleep and recipes still work; the voice notice appears before first use; unsupported browsers show no microphone.
- [ ] **Step 2:** Run `uv run --project api pytest` and the browser tests. Expected: FAIL.
- [ ] **Step 3:** Implement. The browser matches recipes itself first and calls the server only when nothing matches. The server repeats the check. Choose the free model by testing which allowed ones return valid lists.
- [ ] **Step 4:** Run the tests, with Testcontainers running the real image against a stand-in AI provider. Expected: PASS.
- [ ] **Step 5:** Commit `feat: shopping lists by recipe, with AI only when needed`.

### Task 11: Camera mode

**Files:** Create `web/src/camera/{vision.worker,follow,distance,identity}.ts`, `web/src/ui/Camera.tsx`, `scripts/fetch-models.sh`, `web/e2e/camera.spec.ts`, `NOTICE`.

**Interfaces:** Produces
```ts
interface Person { box: Box; colors: number[]; heightRatio: number }
interface Seen { people: Person[]; gesture?: 'up' | 'palm' }
function distance(heightRatio: number, calibration: number): { metres: number; low: number; high: number }
function choose(people: Person[], lock?: Lock): Lock | undefined
```

- [ ] **Step 1:** Check the licenses of MediaPipe, its models and the sample clips. Test hand signs at 1, 2 and 3 m on free clips or a short recording by the owner. If they fail at 2 m, use a raised arm. Record the decision.
- [ ] **Step 2: Write failing tests**
  - `nothing leaves the device`: after the models load, 10 seconds of camera mode make no network requests.
  - `asks only after explaining`: no permission prompt before the button is pressed.
  - `keeps the lock` when a second person walks through the recorded clip.
  - `camera lost`: ending the video track pauses the cart and shows a message. Turning the phone keeps the picture upright.
  - `refused camera` offers the sample clip. `no person` says so.
  - `leaving the screen turns the camera off`.
- [ ] **Step 3:** Run them. Expected: FAIL.
- [ ] **Step 4:** Implement in a worker, with models served from our own site at pinned hashes and loaded only here. Run the tests. Expected: PASS, at least 15 pictures a second on the M1.
- [ ] **Step 5:** Commit `feat: follow a real person, privately`.

### Task 12: Results page

**Files:** Create `web/src/ui/Results.tsx`, `web/e2e/results.spec.ts`. **Skill:** `dataviz`.

- [ ] **Step 1: Write failing tests**
  - `numbers match walks/results.json` for every driver and measure.
  - `says who won and who lost` in a sentence generated from the numbers.
  - `replays show the recorded movements`, including a learned-driver failure.
  - `charts have tables`, and the page works at 320 pixels wide.
- [ ] **Step 2:** Run them. Expected: FAIL. Implement, then run again. Expected: PASS.
- [ ] **Step 3:** Commit `feat: show how well each driver follows`.

### Task 13: Containers, CI and speed

**Files:** Create `web/Dockerfile`, `train/Dockerfile`, `docker-compose.yml`, `.github/workflows/ci.yml`, `bench/{assistant.js,lighthouse.mjs,size.mjs}`, `render.yaml`, `vercel.json`, `scripts/vercel-build.sh`.

- [ ] **Step 1:** Write `bench/size.mjs`, which fails if the first download reaches 3 MB, and the k6 and Lighthouse scripts. Run them against the development build and note failures.
- [ ] **Step 2:** Build non-root images with pinned bases, health checks and read-only file systems. Run `docker compose up --wait` without a key. Expected: both healthy, and a walk and a recipe work.
- [ ] **Step 3:** Write CI, using the Swarm Route Engine's workflow as the model: Rust, Python, web, parity, `evaluate --check`, images, Testcontainers, Trivy, SBOM, Playwright by size and theme, k6 and Lighthouse. Actions are pinned by commit.
- [ ] **Step 4:** Set a content security policy that allows only our own site and API. Run the browser tests against the containers. Expected: PASS.
- [ ] **Step 5:** Commit `build: containers, checks and speed tests`.

### Task 14: README, review and release

**Files:** Create `README.md`, `LICENSE`, `docs/images/`. In the other two repos, change only the daily AI limit and text that states it.

- [ ] **Step 1:** Write the README with screenshots, a GIF, diagrams, results, speed, limits of the simulation and the owner's GitHub and LinkedIn links. Every number must come from a file in the repo or a recorded run.
- [ ] **Step 2:** Run every test, `security-review`, and one fresh final reviewer. Fix Critical and Important findings test-first.
- [ ] **Step 3: STOP for the owner.** Ask before creating the public repo, pushing, attaching the model to a release and merging.
- [ ] **Step 4:** After approval, publish and wait for green CI. Give the owner the Render and Vercel steps.
- [ ] **Step 5:** Open pull requests that lower the daily AI limits to 15 in the Swarm Route Engine and the Hybrid Search Engine, and merge them when the owner agrees.
- [ ] **Step 6:** Run the browser, speed and Lighthouse checks against the live site, confirm one real AI reply, and publish any missed budget.
- [ ] **Step 7:** Hand over the live link, repo, results, demo guide and LinkedIn text.
