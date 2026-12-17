# Cart Robot Simulator

A shopping cart that follows its shopper hands-free through a crowded store, in your browser. Walk the shopper, watch the cart sense, plan and follow, and compare how well each driver does.

**[Open the live app](https://cart-robot-simulator.vercel.app)** · No sign-up · Light and dark, desktop, tablet and phone

![The cart follows a shopper through a busy store, with its scan and planned path shown](docs/images/demo.gif)

[![CI](https://github.com/sagarneeli/cart-robot-simulator/actions/workflows/ci.yml/badge.svg)](https://github.com/sagarneeli/cart-robot-simulator/actions/workflows/ci.yml)

## What it does

- **A store that moves.** Aisles, shelves and other shoppers, built from a seed. A link keeps the store, crowd and driver, and the results page replays its test walks exactly.
- **A cart that only knows what it senses.** A 2D scan, a camera that finds people, and wheel odometry. It never reads the shopper's true position, so it can lose them, and the screen says when it does.
- **Three drivers on the same walk.** Bug2, Dijkstra and A* follow the same shopper side by side. Tell the cart to wait, come closer, back off or keep left or right, and every driver obeys.
- **Camera mode.** Your own camera, or a sample clip if you'd rather not. The cart locks onto one person by clothing colour, estimates distance, and follows on a raised arm or pauses on two. Video stays on the device.
- **Shopping lists.** Type a recipe or some products. Known recipes and product names are answered without AI; anything else goes to a free AI model, and every product it suggests is checked against the store's catalog before it is shown. The cart then plans a route to each item.
- **Honest results.** 300 fixed walks the drivers were never tuned on, with 95% ranges, and links that replay the walks where each driver lost the shopper.

One Rust simulator runs in the browser as WebAssembly and natively for testing and training. CI requires both to produce identical runs (8,100 fingerprints).

| Shopping list and route | Camera mode |
|---|---|
| ![Recipe list with the route through the aisles, light theme](docs/images/shopping.png) | ![Camera mode following a person, dark theme](docs/images/camera.png) |

| Drivers compared | Results |
|---|---|
| ![Three drivers on the same walk](docs/images/compare.png) | ![Results page with ranges for each driver](docs/images/results.png) |

<img src="docs/images/phone.png" width="260" alt="The store on a phone-sized screen">

## Run it

You need Docker.

```bash
git clone https://github.com/sagarneeli/cart-robot-simulator.git
cd cart-robot-simulator
docker compose up --build --wait
```

Open http://localhost:3000. Without an AI key, recipes and product names still work.

The [demo guide](docs/demo-guide.md) has a two-minute tour.

## How it fits together

```mermaid
flowchart LR
  subgraph Browser
    UI[React interface&lt;br/&gt;Three.js store] <--> SIM[Rust simulator&lt;br/&gt;as WebAssembly]
    UI <--> VW[Vision worker&lt;br/&gt;MediaPipe person detector and pose]
    CAM[Camera] --> VW
  end
  V[Vercel&lt;br/&gt;website, models, sample clip] --> UI
  UI -->|shopping list| API
  subgraph Render
    API[Python FastAPI&lt;br/&gt;recipes and catalog]
  end
  API -->|only when no recipe matches| AI[OpenRouter&lt;br/&gt;free model]
```

The simulator, the drivers and camera tracking all run in the browser, so the store keeps working while the free server sleeps. Only shopping lists use the API.

## How well do the drivers follow?

300 walks of 90 seconds each: 100 per crowd (empty, normal, busy), a fifth of them with a fast, unpredictable shopper. Numbers in brackets are 95% ranges. From [`walks/results.json`](walks/results.json).

| Driver | Time within 3 m | Walks where the shopper was lost for over 5 s | Contacts per walk | Safety stops per walk | Following the wrong person |
|---|---|---|---|---|---|
| A* | 73.2% (70.0–76.1) | 58.7% (53.3–64.3) | 0.67 | 6.3 | 1.02 s |
| Dijkstra | 73.2% (70.2–76.0) | 59.0% (53.3–64.7) | 0.60 | 6.6 | 0.95 s |
| Bug2 | 69.3% (66.3–72.3) | 72.7% (67.3–77.7) | 0.75 | 6.7 | 1.03 s |

- **A* and Dijkstra are level.** Bug2 loses the shopper more often, and the gap is widest in an empty store (38.8% of ordinary walks, against 8.8% for A*).
- **Crowds beat every driver.** In a busy store all three lose the shopper in 90% or more of walks. This is the problem the learned driver is meant to address.
- **The learned driver is still in training** and is not in these results. It will be scored on the same 300 walks.

The [walk sets](walks/README.md) explain how stores are kept apart between training, tuning and the final results.

## Speed

**Live site**, measured on 2026-12-17 from a home connection:

| Measure | Result | Target |
|---|---|---|
| Shopping list without AI (k6, 4 users, 10 s, over the internet) | p50 36 ms, p95 64 ms, p99 75 ms | p95 under 100 ms |
| First download | 0.44 MB | under 3 MB |
| Lighthouse, mobile | performance 95 (median of 5, from 88 to 97), accessibility 100 | 90 and 95 |
| AI shopping list | first line after 0.12 s, whole list after 5.4 s, in the one live run timed | |

The browser suite passed against the live site in both themes (93 tests each).

**Local**, measured on an Apple M1: frame times in the browser, the decision bench natively, and the rest against the Compose containers on 2026-12-17.

| Measure | Result | Target |
|---|---|---|
| 3D frame time, busy store, 1440×900 at 2× | p50 16.70 ms, p95 16.70 ms, p99 16.80 ms (901 frames) | p95 at most 16.7 ms |
| One driver decision (plan bench) | p95 0.26 to 0.72 ms | under 10 ms |
| Shopping list without AI (k6, 4 users, 10 s) | p50 1.91 ms, p95 3.1 ms, p99 4.53 ms | p95 under 100 ms |
| First download | 0.49 MB | under 3 MB |
| Camera mode | 15 to 17 pictures a second | 15 |
| Lighthouse, mobile | performance 90 (median of 3), accessibility 100 | 90 and 95 |

The camera models (about 13 MB, plus a 3.9 MB sample clip) load only when camera mode starts.

## Tests

| What | How |
|---|---|
| Simulator and drivers | Rust unit tests, including every driver rounding a shelf and obeying each command |
| Browser and native | The same walks must give identical fingerprints |
| Published results | CI regenerates `walks/results.json` and fails if it changes |
| API | pytest, plus Testcontainers running the real image against a stand-in AI that invents products, stalls and fails |
| Whole app | Playwright on desktop, tablet and phone, in both themes, against the built containers: camera refusal and loss, look-alike shoppers, no WebGL, offline, keyboard use |
| Speed | k6, first-download size and Lighthouse in CI |
| Supply chain | Trivy scans, a software bill of materials, images pinned by digest and actions pinned by commit |

```bash
cargo test --workspace --release
node tests/parity/compare.mjs
(cd api && uv run pytest)
scripts/build-wasm.sh && (cd web && npm ci && npm test)
docker compose up --build --wait && (cd web && BASE_URL=http://localhost:3000 npx playwright test)
```

## Settings

All are optional environment variables for the API.

| Name | Default | Purpose |
|---|---|---|
| `OPENROUTER_API_KEY` | none | Turns on AI lists. Compose reads it from a `.env` file, which Git ignores. |
| `OPENROUTER_MODEL` | three free models | Comma-separated, tried in order |
| `AI_DAILY_LIMIT` | 10 | AI lists a day for everyone together |
| `AI_HOURLY_LIMIT` | 5 | AI lists an hour for each visitor |
| `AI_TIMEOUT` | 25 | Seconds to wait for the model |
| `ALLOWED_ORIGINS` | localhost | Websites that may call the API |
| `VISITOR_HEADER` | none | Header holding the visitor's address. It must be one your proxy sets and visitors cannot forge. |
| `PORT` | 8000 | Port to listen on |

The API also serves `/healthz` and `/metrics`.

## Limitations

- It is a simulation. Shoppers, sensors and wheels are simplified, and nothing here has driven a real cart.
- The camera's distance is an estimate from body height, shown as a range, and needs a calibration step for accuracy.
- The camera lock uses clothing colour, so two people dressed alike can still confuse it when they cross.
- Arm signals stand in for hand signs, which have not been tested at 1 to 3 m.
- Frame rate has been measured on an Apple M1, not yet on a physical phone.
- AI limits are kept in memory, so the API must run as a single instance, and a restart clears them.

## Privacy

No accounts, cookies or visitor analytics. Camera video never leaves the device, and no face features are used. The API does not log lists or addresses. Text that needs AI goes to a provider that says it does not collect prompts.

## Credits

Built by Sagar Neeli: [GitHub](https://github.com/sagarneeli) · [LinkedIn](https://www.linkedin.com/in/sagarneeli/)

Code is under the [MIT License](LICENSE). Models, the sample clip and their licences are listed in [NOTICE](NOTICE).
