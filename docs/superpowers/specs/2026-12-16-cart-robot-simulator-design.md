# Cart Robot Simulator: design

Status: draft, waiting for the owner's approval. **[call]** marks a choice made here rather than by the owner.

## Why

A shopping cart that follows its shopper sounds simple. It is hard once shelves hide the shopper, other people cross the aisle and someone in a similar jacket walks by. This app lets a visitor try it: walk through a 3D grocery store, watch a robot cart follow, and see what the cart senses and why it turns. A visitor should understand the problem within one minute, without signing up.

For the owner it shows robotics software end to end: simulation, sensing, tracking, planning, training a model, measuring it honestly and shipping it to a browser.

## Goals

- One simulator, used both in the browser and for training.
- Four ways to drive the cart, compared on the same walks, with results published even where the learned one loses.
- A camera mode that follows a real person without sending video anywhere.
- Live at $0 a month. The full app also starts with `docker compose up`.

## Not included

- A real robot, ROS or a physics engine for wheels and cargo.
- App store versions. The website covers computers, tablets and phones.
- Face recognition, or storing any picture of a visitor.
- Accounts, payments or several carts at once.

**It fails if** it calls the small learned driver a full VLA model, if the cart uses information a real cart could not have, if camera video leaves the device, or if the published results cannot be reproduced.

## Approaches considered

| Approach | Trade-off |
|---|---|
| **A. Robot in the browser, with our own small learned driver (chosen by the owner)** | Smooth, and works while the server sleeps. The model is far smaller than a real VLA, and the app says so. |
| B. Robot on a server, streamed to the page | Closer to a real robot, but the free server is slow and sleeps. |
| C. Like A, with recorded runs of a real VLA | A real VLA, but visitors could not interact with it. |

## How it works

```mermaid
flowchart LR
  subgraph Browser
    E[Simulator<br/>Rust in WebAssembly] --> D[Drivers<br/>Bug2, Dijkstra, A*]
    E --> L[Learned driver<br/>ONNX]
    D --> E
    L --> E
    E --> V[3D store<br/>Three.js]
    C[Camera mode<br/>MediaPipe]
  end
  E -. same simulator, native .-> T[Training and tests<br/>Rust and Python]
  T -. model file .-> L
  Browser <--> A[Python API on Render<br/>shopping assistant]
  A --> M[OpenRouter]
```

### Simulator

- A Rust library compiled to WebAssembly for the website and to native code for training and measurement. The same seed and inputs give the same run in both, checked by a test. **[call]**
- It advances 50 times a second. Drivers decide 10 times a second.
- **Cart:** two driven wheels, 0.7 m wide and 0.9 m long, up to 1.6 m/s, with limited acceleration and turning. It aims to stay 1.2 m behind the shopper.
- **Store:** generated from a seed, 24 m by 18 m by default, with shelves, end displays, checkouts and an entrance. There are three styles of store, and every seed gives a different floor plan. Three crowd levels: empty, normal and busy.
- **Other shoppers:** walk between shelves, stop, and avoid each other and the cart, as people would. Some wear colors close to the visitor's. Their plans come from the seed, but they step aside for the cart, so the crowd differs slightly between drivers. The app says so. **[call]**
- **Contacts:** any touch while the cart is moving counts against the driver. Someone walking into a stopped cart is counted separately. **[call]**

### What the cart may know

The cart has a floor plan with the shelves, as a real store robot would. It is never told where the shopper or anyone else is. It gets only:

- **Distance scanner:** 180 rays across 240 degrees, up to 8 m, 10 times a second, with noise and a few missing rays.
- **Camera:** a 96 by 64 color picture, drawn by the simulator itself, so training and the browser see the same pixels. **[call]**
- **Person detector:** simulated. It reports people in the camera's view who are not hidden, with position noise, missed detections and a clothing color signature. The app says that it is simulated. Camera mode uses a real one.
- **Wheel odometry** with drift, corrected against the shelves.

### Following one person

Detections feed a Kalman filter for each person. Position and clothing colors together decide who is who. When the shopper is hidden, the cart goes to where they were last heading. When they return, it needs a color match before it locks on again. The screen shows **Following**, **Searching** or **Lost**, with a confidence value.

Every driver, including the learned one, gets the same tracked position of the shopper from this step. No driver chooses its own target, so the comparison is about driving. **[call]**

### Drivers

| Driver | How it works |
|---|---|
| **Bug2** | Heads straight for the shopper and walks around whatever blocks the line. No map. |
| **Dijkstra** | Plans the shortest path on a 10 cm grid, twice a second. |
| **A\*** | The same path with a better search order. The screen shows how many cells each one checked. |
| **Learned** | A small neural network that turns the last camera pictures, the scan, the tracked shopper position and a short command directly into speed and turn. It gets no floor plan. |

- **Commands** for the learned driver: "follow me", "wait", "stay closer", "stay back", "keep left" and "keep right". Typed sentences are matched to the nearest command, and the match is shown. The other three drivers obey all six commands too, using the floor plan to pick where to stand; the learned driver must do it from camera pictures alone, and the results compare all four on each command. **[call, revised by the owner 2026-12-17]**
- **Training:** the learned driver copies an expert that sees the true positions. While the shopper is hidden, the expert also uses only the tracked position, so it never teaches something the learned driver could not know. It then practices, and the expert corrects its mistakes (DAgger). Training runs on the owner's Mac for free.
- **Size:** at most 3 million numbers and 5 MB. A real VLA such as SmolVLA has about 450 million. The app calls ours "a small learned driver" and explains what it shares with a VLA: pictures and a command in, movement out.
- **Safety stop:** shared by every driver. If the scanner sees something inside the stopping distance, the cart brakes. Stops are counted and published, so they cannot hide a bad driver.

### Compare on your walk

The simulator records the visitor's walk. **Try the others on this walk** replays it with all four drivers and draws their paths together, with time near the shopper, contacts and stops for each. A link holds the store, crowd, seed and driver, but not the walk. **[call]**

### Camera mode

1. The visitor presses **Use my camera**. The page first says that video stays on the device.
2. MediaPipe finds people and hand gestures in a background thread. The largest person becomes the target.
3. Buttons start and pause following. Hand signs do the same when the hand is close enough to read: **thumbs up** to follow, **open palm** to pause. If an early test shows they fail at 2 m, a raised arm replaces them. **[call]**
4. Distance comes from body height in the picture, after a short "stand about 2 m away" step. It is shown as an estimate with a range.
5. A top-down view of an empty floor shows how the cart would move, using a simple rule: turn toward the person and keep 1.2 m away. The four drivers are not used here, because a single camera gives no scan or floor plan. The app says so. **[call]** If someone else appears, clothing colors keep the lock. No face features are used and nothing is saved.

Without a camera, a sample clip with a free license runs through the same steps. The models load only when this mode opens.

### Shopping assistant

- The store has about 150 products and 25 recipes, written for this project.
- "What do I need for a vegetable curry?" gives a list with aisles. The shopper sees a route through the store. Each item has a marked spot on its shelf. Within 1.5 m of it, a button (or the E key) picks it, and it goes into the cart and is ticked off. Items can also be ticked by hand. **[call]**
- **Known recipes and products are matched without AI.** The AI model is called only when nothing matches. This keeps the assistant quick, and useful when free models are busy. **[call]**
- AI replies must be a list of product IDs with short reasons. Products that the store does not have are removed, and the app says what is missing.
- **Voice:** a microphone button where the browser supports speech recognition. Many browsers send speech to their maker, so the app says this before first use. Typing always works.
- The visitor approves a list before the route changes, and can undo it.

**AI limits:** one free key allows 50 requests a day for all projects. The Swarm Route Engine uses up to 25 and the Hybrid Search Engine 20. New split: 15 each, leaving 5 spare. The two small limit changes ship with this project. **[call]** Each visitor gets 5 AI replies an hour. Requests go only to providers that say they do not collect prompts.

## API

| Endpoint | Behavior |
|---|---|
| `GET /healthz` | Status and version |
| `GET /metrics` | Prometheus counts and latency; never questions |
| `GET /v1/catalog` | Products, aisles and recipes |
| `POST /v1/assistant` | Streams `step`, `item`, `note`, `done` events |

Python with FastAPI. **[call]** Questions are limited to 200 characters. The website carries its own copy of the catalog, so recipes also work while the server sleeps.

## Interface

**Direction [call]:** a clean scale model of a store in daylight, with matte shelves and soft shadows. Labels look like shelf-edge tags. Color is kept for what the cart senses and plans: the scanner, the shopper it follows and the path. The dark theme is the same store after closing. Controls follow the new style of the other two sites, including styled menus.

```text
Desktop: the store fills the window, and the controls float over it
+------------------------------------------------------------------+
| Cart Robot Simulator                [Store] [Camera] [Results] ☾ |
|                                                                  |
| +-----------------+                         +------------------+ |
| | FOLLOWING   94% |                         | Shopping list    | |
| | 1.3 m behind    |      3D store,          | [x] Rice     3   | |
| +-----------------+      shopper and cart,  | [ ] Lentils  4   | |
|                          scan rays, path,   | Ask for a recipe | |
| +-----------------+      person boxes       +------------------+ |
| | cart's camera   |                                              |
| +-----------------+                                              |
|      ( Driver: A* v )  ( Crowd: Normal v )  ( Pause )  ( Compare )|
+------------------------------------------------------------------+
```

On tablets the list folds to the right edge. On phones the store still fills the screen, with a thumb stick, and the list becomes a sheet at the bottom. Controls never cover the shopper or the cart, and any panel can be hidden.

**Immersion [call]:**

- The page opens inside the store. The camera glides down from above to behind the shopper in about 2 seconds, and any key or tap skips it.
- Changing the view, the driver or the time of day moves smoothly instead of cutting. The store lights dim when the dark theme is chosen.
- The scanner sweeps across shelves and people, and the planned path draws itself ahead of the cart.
- Picking an item, losing the shopper and finding them again each have a short, distinct movement. There is no screen shake.
- Panels are solid enough to read over any part of the store. Contrast is tested against the brightest and darkest views.
- Extra effects lower themselves when frames run slow, so the frame budget comes first.

- **First visit:** a shopper walks by itself within two seconds, so the page is never still. Any key or tap takes over.
- **Views:** behind the shopper, from above, and from the cart. What the cart senses can be switched on and off.
- **Results page:** how each driver did, including where the learned one fails, with links to those runs. These links replay the recorded movements, so a failure always shows as it happened. **[call]**
- **States:** no WebGL, model loading, camera refused, no person found, shopper lost, server waking, AI busy and offline each have a message.
- WCAG AA in both themes. Everything works from the keyboard, and the status is also given in words. With reduced motion, the demo waits, the opening glide is skipped and the view does not swing.

The website is React, TypeScript and Vite. The 3D view uses Three.js with WebGL, which works on more devices than WebGPU. Three.js users also report WebGPU as slower in scenes with many objects. **[call]** The store and people are built in code, so there are no third-party models to license.

The owner approves screenshots of the Store screen before the other screens are built.

## How well it follows

- 300 test walks, fixed before tuning: 100 for each crowd level, with floor plans never used for training or tuning. Each lasts 90 seconds. Another 150 are used for tuning.
- In these walks the shopper moves like someone shopping: 0.6 to 1.3 m/s, with stops at shelves, sharp turns and some turning back. They never wait for the cart. A fifth of the walks are hard, at up to 1.5 m/s. Results are shown for both groups. **[call]**
- These walks use "follow me". The learned driver's other five commands get their own test of 20 walks each, scored on whether the cart did what was asked. Commands that fail are removed from the app and reported.
- Reported for all four drivers, with 95% ranges:
  - time within 3 m of the shopper
  - walks where the shopper was lost for over 5 seconds
  - following the wrong person
  - contacts with people or shelves
  - safety stops
- Camera mode is checked separately on clips with free licenses: person found, gesture recognized and distance error where the true distance is known. If no clip has a known distance, the app calls distance a rough guess.

**First task and gate:** build the simulator, the scanner, the camera picture and a first learned driver before any interface. On tuning walks in an empty store, using "follow me", it must finish at least 80% of the ordinary ones without losing the shopper for over 5 seconds. If it does not, return to the owner with the numbers. Final results are published whichever driver wins.

## Budgets

| Measure | Target | Where checked |
|---|---|---|
| Simulator step | p95 < 1 ms | Browser test |
| New path, Dijkstra or A* | p95 < 10 ms | Rust benchmark and browser |
| Learned driver, one decision | p95 < 30 ms | Browser on the M1; phones reported |
| 3D frame, busy store | p95 <= 16.7 ms | Recorded on the M1; phones reported |
| Camera mode | at least 15 pictures a second | Recorded on the M1; phones reported |
| Assistant without AI | p95 < 100 ms server time | k6 in CI and live |
| First AI text | 400 ms goal, reported, not a gate | Live |
| First download, before optional models | under 3 MB | CI |
| Lighthouse mobile | Performance >= 90, accessibility >= 95 | Live; CI uses a lower alarm |

## Containers and hosting

- `api`: Python in a small, non-root image with locked dependencies. `web`: static files on an unprivileged server.
- `docker compose up` runs both, with health checks, read-only file systems and no key needed. The store data is built in.
- A separate `train` image repeats the training and the measurements. It is not deployed.
- The trained model is attached to a GitHub release and fetched with a pinned hash.
- Website on Vercel's free plan, API on Render's free plan. The owner connects both. All four Render services share 750 free hours a month, and nothing may keep this one awake.

## Tests and CI

- **Rust:** unit tests, planners against hand-worked maps, equal path length for Dijkstra and A*, and the same run in native code and WebAssembly.
- **Honesty test:** drivers receive a type that contains only sensor data, so the true positions cannot reach them.
- **Python:** the exported model must match the trained one. CI repeats a fixed set of walks. The three classic drivers must match exactly. The learned one may differ by a small set margin, because neural networks give slightly different numbers on different processors.
- **Containers:** Testcontainers runs the real API with a stand-in AI provider that invents products, stalls and fails.
- **Browser:** Playwright at desktop, tablet and phone sizes in both themes: walking, each driver, comparison, shopping list, camera mode with a recorded clip, refused camera, server asleep, keyboard and axe checks.
- **CI:** format, lint, tests, result check, k6, Lighthouse, Trivy and SBOM.

## Privacy and security

No accounts, cookies or visitor analytics. Video is handled on the device, and a browser test checks that camera mode sends no network requests after its models load. Questions and addresses are not logged. AI output is checked data and plain text, and the model has no tools. The OpenRouter key exists only in Render and the owner's ignored `.env`.

## Tools by stage

- **Plan:** `superpowers:writing-plans`. **Build:** `test-driven-development`, with `dataviz` for charts.
- **Interface:** `impeccable` leads and settles any conflict. These skills, found with `find-skills`, support it:

| Skill | Source | License | Used for |
|---|---|---|---|
| `threejs-aaa-graphics-builder` | majidmanzarpour/threejs-game-skills | MIT | Shelf, product and cart models, materials, and scoring screenshots |
| `threejs-game-ui-designer` | majidmanzarpour/threejs-game-skills | MIT | Controls over the 3D view, and touch controls |
| `threejs-debug-profiler` | majidmanzarpour/threejs-game-skills | MIT | Finding rendering faults and slow frames |
| `threejs-lighting` | CloudAI-X/threejs-skills | MIT | Daylight and after-closing light, and shadows |
| `threejs-performance` | CloudAI-X/threejs-skills | MIT | Keeping a busy store within the frame budget |
| `motion-design` | LottieFiles/motion-design-skill | MIT | Timing of camera moves and control feedback |

- These are installed on the owner's machine for this project only, at a fixed version, and stay out of the public repo. Their image and 3D generators are not used, because those need paid keys.
- **Verify:** Playwright, `code-review`, `security-review`, and one fresh final reviewer.

## Done when

- The live site and `docker compose up` both complete a walk with each driver, a comparison and a shopping list. Camera mode works on the owner's phone or computer.
- Every gated budget passes or its miss is published.
- CI is green and live checks pass.
- The README has a live link, GIF, screenshots, diagrams, results, benchmarks, limitations and the owner's GitHub and LinkedIn links. LinkedIn text is delivered to the owner.

## Left to the builder

Package layout, network shape within the size limit, training length, store and product details, marker style and interface copy, within the limits above.
