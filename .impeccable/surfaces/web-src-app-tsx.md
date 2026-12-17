---
version: 1
slug: "web-src-app-tsx"
primary_target: "web/src/App.tsx"
related_targets: ["web/src/store","web/src/ui"]
---

# Store screen

Scope: the Store screen of the Cart Robot Simulator (web/src/App.tsx, web/src/store, web/src/ui). Mode: Experience; the store leads, the controls recede.

Audience and job: hiring managers see a cart follow a shopper within seconds; engineers open the sensing layers and numbers one key away (owner, 2026-12-17: "Both, layered"). Constraints: Three.js on WebGL, store built in code, frame p95 at most 16.7 ms busy, WCAG AA both themes, reduced motion respected, controls never cover the shopper or cart.

Unresolved: the shopping list panel arrives with Task 10, and Compare arrives with Task 9. The learned driver is listed as still training.

## Direction contract

THESIS: The store is a scale model you look into, and the cart's senses are the only saturated color in it. It refuses the robotics-dashboard default: a dark, neon, glowing HUD of stat cards over a game scene.

OWN-WORLD: The model is lit by a daylight store: a pale warm-concrete floor with painted aisle lines, birch-and-white matte shelf units, products as small matte blocks in muted department colors, and soft long shadows from a high skylight sun. The sensing palette has three colors: the scanner is teal, the shopper the cart locks onto is marigold, and the planned path is cobalt. The UI is a set of shelf-edge tags: solid off-white strips with a hairline border, a punched hole at one end, Barlow Semi Condensed labels and big tabular Barlow Condensed numerals, like a price. Dark theme: the same store after closing. The sun is off, the ceiling strip lights glow cool, and the tags turn graphite with warm white type.

STORY: The visitor sees a shopper walking and a cart following before reading anything. One tag says FOLLOWING · 1.3 m behind. An arrow key or the thumb stick makes them the shopper. They switch on the scan, the tracked box and the path to see what the cart knows, and change the driver or the crowd to watch it cope.

FIRST VIEWPORT: The 3D store is full bleed, with the camera behind and above the shopper at about 35°. Top left: a status tag with the state word, confidence and distance, plus a one-line hint for taking over. Top right: the wordmark row with Store, Camera, Results and the theme switch. Bottom left: the cart's camera tag, a 96x64 picture scaled up crisp. Bottom center: a control rail with Driver, Crowd and View menus, Layers and Pause. On phones the thumb stick takes the bottom left, the camera tag folds into Layers, and the rail scrolls.

FORM: Pinned whole by the approved spec. seed: none (pinned) "a clean scale model of a store in daylight, with matte shelves and soft shadows. Labels look like shelf-edge tags. Color is kept for what the cart senses and plans... The dark theme is the same store after closing." Signature moments: the opening glide down from above to behind the shopper (skipped by any key or tap, and by reduced motion); a scanner fan that sweeps; a path that draws itself ahead of the cart. Motion grammar: exponential ease-out, 600 to 900 ms camera moves, no shake.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

## Cited deviations (owner-approved captures, 2026-12-17)

- Sensing layers are on at first load. The owner approved the screenshots and clip with them on; the scan, lock and path are what makes the opening read as a robot following someone.
- The wordmark sits top left with the status tag below it; the screen tabs and theme switch stay top right. Approved in the captures.
- On phones the rail wraps to two rows with icon-only Sensing and Pause (names kept for screen readers) instead of scrolling, so no control is hidden off-screen; the take-over hint is dropped because the thumb stick explains itself; the cart camera tag is hidden for space.
- Browsers without customizable select (Safari, Firefox today) show the closed menu styled and the open list native, which keeps their keyboard and screen-reader behavior.
- People and products are muted in the drawing only; the simulator's clothing colors (which the cart's camera and tracker use) are unchanged, and the cart camera tag shows them as the cart sees them.
- On phones the shopping list sits under the status tag, folded until opened, instead of a bottom sheet: the rail and thumb stick already hold the bottom of the screen. Opened, it is at most a third of the screen and folds with one tap.
- Shopping pins are plain dark poles with blank shelf tags, and the route is a grey dashed line on the floor, so the senses keep the only saturated colour.
