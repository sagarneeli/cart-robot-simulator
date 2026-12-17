# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

React, TypeScript and Vite; the 3D view is Three.js on WebGL; the simulator is Rust compiled to WebAssembly (`crates/sim-wasm`). Hosted on Vercel (site) and Render (assistant API), $0 a month. Decided in the approved design (docs/superpowers/specs/2026-12-16-cart-robot-simulator-design.md).

## Users

Two viewers arrive from a LinkedIn profile, often within the same minute:

- **Hiring managers and recruiters** for Senior+ and Staff roles. They give the page about 30 seconds and need to see, without instructions, that a cart follows a person through a store.
- **Staff-level engineers** judging the robotics. They want what the cart senses, how sure it is, the path it plans, and how each driver scores.

Confirmed by the owner (2026-12-17): the screen serves both, layered. It opens calm and alive for the first viewer; the sensing layers and numbers are one key or tap away for the second.

## Product Purpose

A browser simulator of a shopping cart that follows its shopper hands-free through a crowded store. Visitors walk a shopper and watch four drivers (Bug2, Dijkstra, A*, and a learned network) follow, then compare them on the same walk. A camera mode follows the visitor in person, and an assistant turns a recipe into a route through the aisles. Success: a visitor understands the idea within seconds and can check the claims behind it.

## Positioning

The cart knows only what its own sensors give it (scan, camera, wheel odometry); it never reads the shopper's true position. The same Rust simulator runs in the browser and in training, bit for bit, and results are published even where the learned driver loses.

## Operating Context

Opened on a laptop, tablet or phone, usually from a link, with no account. The first visit must move on its own within two seconds. Keyboard, touch and gamepad-free play; reduced motion respected.

## Capabilities and Constraints

- Screens: Store (this surface), Camera, Results. The Store screen is approved by screenshots before the others are built.
- Views: behind the shopper, from above, from the cart. Sensing layers (scan, person boxes, path) switch on and off.
- Drivers: Bug2, Dijkstra, A*, learned. The learned driver is still in training (deferred by the owner on 2026-12-17); the UI must say so rather than imply results.
- States with messages: no WebGL, model loading, camera refused, no person found, shopper lost, server waking, AI busy, offline.
- Budgets: 3D frame p95 at most 16.7 ms in a busy store on an M1; first download under 3 MB before optional models.
- Store, people and products are built in code; no third-party models.

## Brand Commitments

Sibling portfolio projects (Swarm Route Engine, Hybrid Search Engine) set the control style: modern styled menus, never browser-default selects. The owner is credited with links to github.com/sagarneeli and linkedin.com/in/sagarneeli.

## Evidence on Hand

Benchmark numbers from `crates/bench` (fixed tuning walks, bootstrap ranges) and the native-versus-WebAssembly parity test (8100 matching fingerprints). No user testimonials or deployment metrics exist; do not invent any.

## Product Principles

1. Show, then explain: the store moves before any text asks for attention.
2. Honest numbers: every score links to the run it came from, failures included.
3. The cart's view is the product: color is spent on what the cart senses and plans.
4. Nothing blocks the shopper or the cart.

## Accessibility & Inclusion

WCAG AA in both themes; everything works from the keyboard; status is also given in words for screen readers; reduced motion skips the opening glide and waits before moving.
