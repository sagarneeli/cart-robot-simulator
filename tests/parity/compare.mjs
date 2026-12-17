// Native code and WebAssembly must give the same run: 30 walks with each
// classic driver, comparing the world's fingerprint after every second.
//
//   node tests/parity/compare.mjs     (after scripts/build-wasm.sh)

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const pkg = `${root}web/src/sim/pkg`;
const { initSync, Sim } = await import(`${pkg}/sim_wasm.js`);
initSync({ module: readFileSync(`${pkg}/sim_wasm_bg.wasm`) });

const native = JSON.parse(
  execFileSync("cargo", ["run", "-q", "--release", "-p", "bench", "--", "hashes"], { cwd: root, maxBuffer: 1 << 26 }),
);

let failures = 0;
for (const [driver, runs] of Object.entries(native.hashes)) {
  native.walks.forEach((walk, w) => {
    const sim = Sim.fromWalk(JSON.stringify(walk), driver);
    runs[w].forEach((expected, second) => {
      sim.advance(50);
      const got = sim.hash();
      if (got !== expected && failures++ < 5) {
        console.error(`${driver}, walk ${walk.seed}, second ${second + 1}: native ${expected}, wasm ${got}`);
      }
    });
    sim.free();
  });
}
const total = Object.values(native.hashes).flat().flat().length;
console.log(failures ? `FAIL: ${failures} of ${total} fingerprints differ` : `PASS: ${total} fingerprints match`);
process.exit(failures ? 1 : 0);
