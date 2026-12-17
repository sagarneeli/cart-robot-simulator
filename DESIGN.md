---
name: Cart Robot Simulator
description: A daylight scale model of a store where only the robot cart's senses carry colour.
colors:
  stockroom-concrete: "#e6e2da"
  price-ink: "#1c2329"
  faded-ink: "#4b545d"
  tag-card: "#f8f6f1"
  tag-hairline: "#d3ccbf"
  scan-teal: "#148c89"
  lock-marigold: "#d29412"
  path-cobalt: "#2f5bd3"
  stop-brick: "#c24a2f"
  after-hours-floor: "#12161c"
  after-hours-ink: "#f2eee6"
  after-hours-faded-ink: "#b9b4aa"
  graphite-tag: "#1b2027"
  graphite-hairline: "#3b444e"
  scan-teal-night: "#38c2bf"
  lock-marigold-night: "#f0b43a"
  path-cobalt-night: "#7f9cff"
  stop-brick-night: "#ff8a6b"
  focus-cobalt-night: "#9db2ff"
  scene-scan: "#1aa6a3"
  scene-lock: "#e2a11b"
  scene-stop: "#d0583e"
  model-grey: "#b9b3a8"
typography:
  display:
    fontFamily: "Barlow Condensed, Barlow Semi Condensed, system-ui, sans-serif"
    fontSize: "46px"
    fontWeight: 600
    lineHeight: 0.95
    letterSpacing: "-0.01em"
    fontFeature: "tnum"
  headline:
    fontFamily: "Barlow Condensed, Barlow Semi Condensed, system-ui, sans-serif"
    fontSize: "30px"
    fontWeight: 600
    lineHeight: 1.05
  title:
    fontFamily: "Barlow Semi Condensed, system-ui, sans-serif"
    fontSize: "19px"
    fontWeight: 600
    lineHeight: 1
    letterSpacing: "0.01em"
  body:
    fontFamily: "Barlow Semi Condensed, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 500
    lineHeight: 1.35
  figure-small:
    fontFamily: "Barlow Condensed, Barlow Semi Condensed, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 600
    lineHeight: 1
    letterSpacing: "0.02em"
    fontFeature: "tnum"
  label-state:
    fontFamily: "Barlow Semi Condensed, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 600
    lineHeight: 1
    letterSpacing: "0.08em"
  label:
    fontFamily: "Barlow Semi Condensed, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 600
    lineHeight: 1
    letterSpacing: "0.09em"
rounded:
  inner: "2px"
  tag: "3px"
  round: "50%"
spacing:
  xxs: "6px"
  xs: "8px"
  sm: "10px"
  md: "12px"
  lg: "14px"
  edge: "16px"
components:
  shelf-tag:
    backgroundColor: "{colors.tag-card}"
    textColor: "{colors.price-ink}"
    rounded: "{rounded.tag}"
    padding: "10px 14px 12px 30px"
  button:
    backgroundColor: "transparent"
    textColor: "{colors.price-ink}"
    typography: "{typography.body}"
    rounded: "{rounded.tag}"
    padding: "0 13px"
    height: "38px"
  button-pressed:
    textColor: "{colors.price-ink}"
    rounded: "{rounded.tag}"
    height: "38px"
  button-primary:
    textColor: "{colors.price-ink}"
    rounded: "{rounded.tag}"
    padding: "0 13px"
    height: "38px"
  select:
    backgroundColor: "transparent"
    textColor: "{colors.price-ink}"
    typography: "{typography.body}"
    rounded: "{rounded.tag}"
    padding: "0 30px 0 10px"
    height: "38px"
  icon-button:
    backgroundColor: "{colors.tag-card}"
    textColor: "{colors.price-ink}"
    rounded: "{rounded.tag}"
    size: "38px"
  nav-tab:
    textColor: "{colors.faded-ink}"
    rounded: "{rounded.inner}"
    padding: "6px 12px"
  nav-tab-active:
    textColor: "{colors.price-ink}"
    rounded: "{rounded.inner}"
    padding: "6px 12px"
  thumb-stick:
    backgroundColor: "{colors.tag-card}"
    rounded: "{rounded.round}"
    size: "116px"
---

# Design System: Cart Robot Simulator

## Overview

**Creative North Star: "The Scale Model Under the Skylight"**

The store is a clean architectural scale model you look into, lit by a high skylight sun: pale warm concrete floor with faint painted grid and dashed aisle lines, white matte shelf uprights on birch boards, products as small matte blocks in printed-packaging colours, people as painted model figures. Everything in the drawing is matte and desaturated. Against that, the cart's senses are the only saturated colour on screen: a teal scanner fan that sweeps, a marigold box and ring locked onto the shopper, a cobalt path that draws itself ahead of the cart. You read what the robot knows by colour alone.

The interface is a handful of shelf-edge price tags pinned to the glass: solid off-white strips with a hairline edge and a punched hole at the left end, set in Barlow Semi Condensed, with distances and percentages in big tabular Barlow Condensed figures like a price. Tags float over a full-bleed 3D canvas and never cover the shopper or the cart. The dark theme is not a different product: it is the same store after closing, with the sun off, cool ceiling strips glowing, graphite tags and warm white type.

It refuses the robotics-dashboard default: no dark neon HUD, no glowing stat cards over a game scene.

**Key Characteristics:**
- Full-bleed 3D model; UI is sparse floating tags at the four corners and bottom centre.
- Saturation is reserved for sensing: teal scan, marigold lock, cobalt path (brick for stop/lost).
- People and products are muted in the drawing only; the simulator's data colours stay true for the cart's camera.
- Shelf-edge tag form: 3px corners, 1px hairline, punched hole, soft drop shadow.
- Tabular condensed numerals carry every measurement.
- Light = daylight store; dark = the same store after closing. Theme change crossfades scene and UI over 0.9s.

## Colors

A warm-neutral daylight palette (concrete, paper, ink) with three saturated sensing hues that belong to the cart alone.

### Primary
- **Scan Teal** (`scan-teal`; 3D `scene-scan`): the cart's scanner. In 3D, the 180-ray fan, hit points and the cart's band light while following. In the UI only where it reports the scanner: the following-state dot, the pressed Sensing button (border plus 14% tint, teal icon) and the select checkmark.

### Secondary
- **Lock Marigold** (`lock-marigold`; 3D `scene-lock`): the shopper the cart is tracking. In 3D, the edges-only lock box and ground ring, their opacity scaled by tracker confidence (box 0.35 to 1, ring 0.25 to 0.8). In the UI, the blinking looking-state dot.

### Tertiary
- **Path Cobalt** (`path-cobalt`): the planned path ribbon and goal ring (0.92 opacity), the same value in UI and 3D. Also the focus ring and the 30% selection tint.
- **Stop Brick** (`stop-brick`; 3D `scene-stop`): the lost-state dot and the cart band during a safety stop. A state colour, never decoration.

### Neutral
- **Stockroom Concrete** (`stockroom-concrete`): page and scene background, also the fog colour so the model fades into the page at distance.
- **Price Ink** / **Faded Ink**: primary and secondary text on tags.
- **Tag Card** / **Tag Hairline**: tag stock (at 96% alpha) and its 1px edge, hole rim and dashed rules.
- **After-Hours Floor**, **Warm White Ink**, **Warm Grey Ink**, **Graphite Tag**, **Graphite Hairline**: the same roles after closing. The sensing hues lift (`*-night` tokens) to hold contrast on graphite.
- **Model Grey** (`model-grey`): the grey every person's clothing and hair is pulled 62% toward. Products are muted by -0.36 saturation and +0.08 lightness from their department colour.

3D scene materials that are not tokens (one-off values in `scene.ts`): floor `#ddd7cc` day / `#8f8a82` night, shelf `#f1eee8` / `#b9b6b0`, birch board `#c9a77a` / `#8a7458`, low walls `#e9e5dd`, plinth `#8c8478`, cart chassis `#2c3238`, ceiling strips `#dfe8ff`.

### Named Rules
**The Senses Own The Saturation Rule.** Only what the cart senses or plans may be saturated. Anything in the drawing (people, products, fixtures) is matte and pulled toward grey; anything new in the UI is ink, paper or hairline unless it reports a sensing state.

**The Muted In The Drawing Only Rule.** Desaturation happens at render time. The simulator's own colours, which the cart's camera and tracker read, are never changed to make the picture calmer; the cart camera tag shows them as the cart sees them.

**The Same Store After Closing Rule.** Dark theme is a lighting change, not a re-skin: sun off, hemisphere light down to 0.32, a cool overhead light on, ceiling strips glowing, shelf-tag meshes faintly emissive. Same layout, same tag shapes, same sensing roles.

## Typography

**Display Font:** Barlow Condensed 600 (with Barlow Semi Condensed, system-ui)
**Body Font:** Barlow Semi Condensed 400/500/600 (with system-ui, sans-serif)

Both are self-hosted through `@fontsource`. **Character:** a retail signage pair; the semi-condensed face reads like printed shelf labels, the condensed face sets numbers like a price.

### Hierarchy
- **Display** (600, 46px, 0.95; 34px on phones): the distance to the shopper, tabular figures, min-width 2.1ch so it does not jitter.
- **Headline** (600, 30px, 1.05, condensed): titles of notice tags (placeholder screens, no-WebGL).
- **Title** (600, 19px, 1; 16px on phones): the wordmark.
- **Body** (500, 15px, 1.35): tag text, menu values, buttons. Hints at 14px in Faded Ink.
- **Figure small** (600, 15px, condensed, tabular): the confidence percentage.
- **Label state** (600, 13px, 0.08em, uppercase): the one-word cart state beside its dot.
- **Label** (600, 12px, 0.09em, uppercase, Faded Ink; 11px on phone rail): field names above menus and the camera tag's name.

### Named Rules
**The Price Figure Rule.** Every live measurement uses Barlow Condensed with `font-variant-numeric: tabular-nums`, so numbers update in place without shifting.

## Layout

A full-bleed WebGL canvas fills the viewport; the page never scrolls. UI tags sit in absolutely positioned HUD groups with safe-area insets on every edge:

- **Top row** (16px from edges, 12px from top): wordmark tag left; screen tabs and the theme switch right.
- **Top left HUD** (70px from top): the status tag, 268px wide.
- **Bottom HUD** (16px from edges): camera tag bottom left, control rail centred.

The spacing rhythm is small and steady: 6, 8, 10, 12, 14, 16px. Controls are 38px tall.

Responsive behaviour (breakpoint 640px, plus pointer type):
- **Desktop:** everything above; keyboard walks (arrows/WASD), 1/2/3 switch views, L toggles sensing, P pauses.
- **Tablet (`pointer: coarse`, wider than 640px):** the 116px thumb stick appears bottom left and sits above the camera tag (232px from the bottom).
- **Phone (640px and below):** edges tighten to 10px; the wordmark drops "Simulator"; the status tag narrows to 218px and the take-over hint goes; the camera tag is hidden; the rail wraps to two rows with icon-only Sensing and Pause (their names kept for screen readers); the stick sits 168px from the bottom.

The 3D camera has three views: behind the shopper (framing shopper and cart, 6.6 units back, 8.4 on portrait), from above (whole-store overview), and from the cart. Field of view is 42 degrees, widening to 58 on portrait screens.

## Elevation & Depth

Depth comes from the 3D world: one shadow-casting skylight sun (soft PCF shadows, radius 4) by day, a weaker overhead light after closing, and distance fog matched to the page colour. The UI floats above it as flat paper: tags themselves carry no box-shadow; the HUD group carries a soft two-layer drop shadow so the tags read as pinned a little off the glass.

### Shadow Vocabulary
- **Tag lift** (`filter: drop-shadow(0 8px 18px var(--shadow)) drop-shadow(0 1px 2px var(--shadow))`): on HUD groups, so the punched-hole mask casts a true silhouette.
- **Stick lift** (`box-shadow: 0 8px 18px var(--shadow)`): the thumb-stick base.
- **Open menu** (`box-shadow: 0 14px 30px var(--shadow)`): the customizable select picker.

### Named Rules
**The Paper Over Model Rule.** Shadows are soft and diffuse, sized like paper held just above a model. The 3D world owns all hard, directional shadow.

## Shapes

Corners are nearly square: 3px on tags and controls, 2px on inner pieces (tabs, options, the camera picture). Circles are reserved for state dots, the hole and the thumb stick. Every tag has a 1px hairline edge. The signature cut is the punched hole: a 4.5px-radius mask at (14px, 19px) on the tag's left end with an 11px hairline rim drawn over it; content is padded 30px on the left to clear it. Dashed 1px hairlines divide sections inside a tag.

## Components

### Shelf-Edge Tag (signature)
The container for every piece of UI on the store screen.
- **Shape:** 3px corners, 1px Tag Hairline edge, punched hole at left.
- **Background:** Tag Card at 96% alpha (Graphite Tag at 95% after closing); colours crossfade over 0.9s with the theme.
- **Padding:** 10px 14px 12px 30px; 8px 12px 10px 28px on phones.
- **Variants:** status tag (state row, display figure, dashed meta rule, hint or Start button), camera tag (label over a 192x128 canvas drawn pixelated from the cart's 96x64 picture), rail (menus and buttons), notice tag (headline and body, max 46ch).

### Status Dot
A 9px circle with a 3px tinted halo. Teal while following, marigold and blinking (1.2s) while looking, brick when lost, Faded Ink with no halo when paused. The words are always shown beside it and a live region speaks a full sentence.

### Buttons
- **Shape:** 3px corners, 38px tall, 13px side padding, 1px Tag Hairline border, transparent fill, 17px Lucide stroke icon plus text.
- **Hover:** Tag Hover tint (ink at 6%, warm white at 8% after closing), 0.18s.
- **Pressed toggle** (`aria-pressed`): Scan Teal border, 14% teal fill, teal icon; used only for the Sensing toggle.
- **Primary:** Price Ink border, 600 weight ("Start the walk", shown when motion is reduced).
- **Icon button:** 38px square on Tag Card, for the theme switch.
- **Focus:** 2px cobalt outline, 2px offset, everywhere.

### Inputs / Fields (native selects)
- **Style:** native `<select>` styled like the buttons, with a 12px uppercase label above. The chevron is a 16px two-stroke SVG in Faded Ink, set as a background image, 9px from the right.
- **Open list:** with `appearance: base-select`, the picker is a Tag Card panel with 3px corners, 4px padding, hairline edge and the open-menu shadow, fading and rising 6px in over 0.18s; options are 8px 10px with 2px corners, the chosen one at 600 weight with a teal checkmark.
- **Fallback:** browsers without customizable select show the styled closed control and the native list.
- **Disabled option:** Faded Ink ("Learned (training)").

### Navigation
A tag-strip of three text tabs (Store, Camera, Results) with 3px inner padding. Idle tabs are Faded Ink; hover and the current page take the Tag Hover tint; the current page adds Price Ink text and a 2px ink underline drawn as an inset shadow.

### Thumb Stick
Touch only. A 116px circle of Tag Card at 72% with a hairline edge and stick lift; a 48px Price Ink knob at 85% opacity follows the thumb within a 46px radius.

### Motion
One easing for everything: `cubic-bezier(0.16, 1, 0.3, 1)` in CSS and exponential ease-out in the scene. The opening glide drops from above the store to behind the shopper over 2.1s and is skipped by any key or tap. The camera follows with exponential smoothing and turns slowly with the shopper so it never swings hard. The scan fan sweeps at 1.6 cycles per second; a new path draws itself out ahead of the cart.

**Reduced motion:** CSS transitions drop to 0.01ms and animations stop (the looking dot holds still). In the scene: no glide, the behind view holds a fixed heading, camera moves and theme changes snap, the scan fan glows evenly with no sweep, paths appear whole, and the walk waits for the Start button.

## Do's and Don'ts

### Do:
- **Do** keep saturated colour for the cart's senses: teal scan, marigold lock, cobalt path, brick stop.
- **Do** mute anything new in the 3D drawing at render time (pull toward Model Grey or drop saturation), never in the simulator's data.
- **Do** put UI on shelf-edge tags: 3px corners, 1px hairline, punched hole at the left, soft drop shadow from the HUD group.
- **Do** set every live number in Barlow Condensed with tabular figures.
- **Do** build dark theme as the same store after closing: change the light, keep the layout and roles.
- **Do** use native selects with the stroke chevron and `appearance: base-select` progressive enhancement.
- **Do** keep tags clear of the shopper and the cart at every breakpoint, and keep names for screen readers when a control goes icon-only.
- **Do** honour reduced motion in both CSS and the scene.

### Don't:
- **Don't** build a dark neon HUD with glowing stat cards over the scene.
- **Don't** use the sensing hues for decoration, brand accents or chrome that does not report what the cart senses.
- **Don't** add hard offset shadows, heavy radii or glassy blurred panels to tags.
- **Don't** recolour the simulator's clothing or product data to calm the picture.
- **Don't** shake the camera or cut between views; camera moves ease out.
