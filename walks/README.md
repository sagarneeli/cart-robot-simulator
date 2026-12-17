# Walk sets

Every driver is scored on the same fixed walks. A walk file keeps seeds, not
positions: `sim::walk::scripted_walk(seed, crowd, hard)` rebuilds the store and
the shopper's walk exactly, so the files stay small and cannot drift.

| File | Walks | Use |
|---|---|---|
| `tuning.json` | 150: 50 per crowd, a fifth of them hard | Tuning. The only set looked at while changing a driver. |
| `final.json` | 300: 100 per crowd, a fifth of them hard | Published results. Run once per release, never tuned on. |
| `commands.json` | 100: 20 each for wait, closer, back, left, right | The learned driver's commands, in a normal crowd. |

Each walk lasts 90 seconds. Ordinary shoppers walk at 0.6 to 1.3 m/s; hard ones
at 1.0 to 1.5 m/s with shorter stops and more changes of mind. They never wait
for the cart.

## Kept apart by floor plan

Seeds can give the same floor plan, so the sets are split by a hash of the
floor plan rather than by seed: classes 0 to 7 are for training, 8 for tuning
and 9 for the final and command walks (`sim::walk::set_of`). No store seen in
training appears in a test. `cargo test -p bench` checks this, and the shape
of every file.

## Scores

| Measure | Meaning |
|---|---|
| Near | Share of the time within 3 m of the shopper. |
| Lost | Walks where the cart was out of touch for over 5 seconds: not following, or its idea of the shopper more than 1 m off. |
| Wrong person | Seconds spent following a spot over 0.7 m from the shopper and closer to somebody else. |
| Contacts | Times the moving cart touched a person or a shelf. Someone walking into a stopped cart is counted separately. |
| Safety stops | Times the safety stop overruled the driver. |

Ranges are 95% bootstrap intervals over walks (2,000 resamples).

## Commands

```sh
cargo run --release -p bench -- walks                     # rewrite the files (do not, once tuning starts)
cargo run --release -p bench -- run --set tuning          # all classic drivers
cargo run --release -p bench -- run --set final --driver astar --out runs/{driver}.json
```
