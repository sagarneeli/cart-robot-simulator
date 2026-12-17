import { useState } from "react";
import results from "../../../walks/results.json";
import { DRIVER_NAMES } from "./StatusTag";

interface Range {
  mean: number;
  low: number;
  high: number;
}
type Measure = "near" | "lost" | "wrong_person_seconds" | "contacts" | "safety_stops";
type Summary = { group: string; walks: number } & Record<Measure, Range>;
interface Run {
  driver: "astar" | "dijkstra" | "bug2";
  summary: Summary[];
  walks: { seed: number; crowd: string; hard: boolean; lost: boolean }[];
}

const runs = results.drivers as Run[];
const name = (r: Run) => DRIVER_NAMES[r.driver];
const pct = (v: number) => (v * 100).toFixed(1);
const overlap = (a: Range, b: Range) => a.low <= b.high && b.low <= a.high;
const group = (r: Run, g: string) => r.summary.find((s) => s.group === g)!;

const MEASURES: { key: Measure; title: string; better: string; cell: (r: Range) => string; percent: boolean }[] = [
  { key: "near", title: "Time within 3 m of the shopper", better: "higher is better", percent: true, cell: (r) => `${pct(r.mean)}% (${pct(r.low)}–${pct(r.high)})` },
  { key: "lost", title: "Walks where the shopper was lost for over 5 s", better: "lower is better", percent: true, cell: (r) => `${pct(r.mean)}% (${pct(r.low)}–${pct(r.high)})` },
  { key: "wrong_person_seconds", title: "Seconds following the wrong person", better: "lower is better", percent: false, cell: (r) => `${r.mean.toFixed(2)} (${r.low.toFixed(2)}–${r.high.toFixed(2)})` },
  { key: "contacts", title: "Contacts with people or shelves", better: "lower is better", percent: false, cell: (r) => `${r.mean.toFixed(2)} (${r.low.toFixed(2)}–${r.high.toFixed(2)})` },
  { key: "safety_stops", title: "Safety stops per walk", better: "lower is better", percent: false, cell: (r) => `${r.mean.toFixed(1)} (${r.low.toFixed(1)}–${r.high.toFixed(1)})` },
];

const GROUPS: [string, string][] = [
  ["all", "All 300 walks"],
  ["empty ordinary", "Empty store, ordinary"],
  ["empty hard", "Empty store, hard"],
  ["normal ordinary", "Normal crowd, ordinary"],
  ["normal hard", "Normal crowd, hard"],
  ["busy ordinary", "Busy crowd, ordinary"],
  ["busy hard", "Busy crowd, hard"],
];

const join = (names: string[]) => (names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} and ${names.at(-1)}`);

/** Who won and who lost, written from the numbers; ranges that overlap count as level. */
export function verdict(all: Run[]) {
  const near = (r: Run) => group(r, "all").near;
  const sorted = [...all].sort((a, b) => near(b).mean - near(a).mean);
  const lead = sorted[0];
  const level = sorted.filter((r) => r === lead || overlap(near(r), near(lead)));
  const out = [
    level.length > 1
      ? `${join(level.map(name))} are level: each stays within 3 m of the shopper about ${join(level.map((r) => pct(near(r).mean) + "%"))} of the time.`
      : `${name(lead)} follows best, within 3 m of the shopper ${pct(near(lead).mean)}% of the time.`,
  ];
  const last = sorted.at(-1)!;
  if (!level.includes(last)) {
    const close = overlap(near(last), near(sorted.at(-2)!));
    out.push(`${name(last)} ${close ? "is lowest, though close to " + name(sorted.at(-2)!) : "does worst"}, at ${pct(near(last).mean)}%, and loses the shopper in ${pct(group(last, "all").lost.mean)}% of walks.`);
  }
  const lost = (r: Run) => group(r, "all").lost;
  const byLost = [...all].sort((a, b) => lost(a).mean - lost(b).mean);
  const [safest, worst] = [byLost[0], byLost.at(-1)!];
  if (!overlap(lost(worst), lost(safest)))
    out.push(`${name(worst)} loses the shopper more often, in ${pct(lost(worst).mean)}% of walks against ${pct(lost(safest).mean)}% for ${name(safest)}.`);
  if (all.every((r) => group(r, "all").lost.mean > 0.5)) out.push("Every driver loses the shopper for over 5 seconds in more than half of these 90-second walks.");
  return out.join(" ");
}

function Chart({ measure, rows }: { measure: (typeof MEASURES)[number]; rows: { run: Run; r: Range }[] }) {
  const top = measure.percent ? 1 : Math.max(...rows.map((x) => x.r.high)) * 1.15 || 1;
  const [left, right, rowH] = [74, 300, 30];
  const x = (v: number) => left + (v / top) * (right - left);
  const h = rows.length * rowH + 26;
  const tick = (v: number) => (measure.percent ? `${Math.round(v * 100)}%` : v.toFixed(top < 3 ? 1 : 0));
  return (
    <figure className="tag chart">
      <figcaption>
        {measure.title} <span>({measure.better})</span>
      </figcaption>
      <svg viewBox={`0 0 340 ${h}`} aria-hidden>
        {[0, top / 2, top].map((v) => (
          <g key={v} className="axis">
            <line x1={x(v)} x2={x(v)} y1={4} y2={h - 18} />
            <text x={x(v)} y={h - 4} textAnchor="middle">
              {tick(v)}
            </text>
          </g>
        ))}
        {rows.map(({ run, r }, i) => {
          const y = 18 + i * rowH;
          return (
            <g key={run.driver} className="row">
              <title>{`${name(run)}: ${measure.cell(r)}`}</title>
              <rect x={0} y={y - rowH / 2} width={340} height={rowH} className="hit" />
              <text x={0} y={y + 5} className="name">
                {name(run)}
              </text>
              <line x1={x(r.low)} x2={x(r.high)} y1={y} y2={y} className="range" />
              <circle cx={x(r.mean)} cy={y} r={5} className="mean" />
            </g>
          );
        })}
      </svg>
    </figure>
  );
}

/** How well each classic driver follows on the 300 test walks, with replays of where they lost the shopper. */
export default function Results() {
  const [chosen, setChosen] = useState("all");
  const label = GROUPS.find(([g]) => g === chosen)![1];
  return (
    <main className="results-screen">
      <div className="column">
        <section className="tag intro">
          <h1>How well each driver follows</h1>
          <p data-testid="verdict" className="verdict">
            {verdict(runs)}
          </p>
          <p className="fine">
            300 test walks of 90 seconds, never used for tuning: 100 in each crowd, a fifth of them hard. Ranges are 95%. The learned driver is still
            training; its results, and replays of where it fails, join this page once it is trained.
          </p>
        </section>

        <label className="field group-pick">
          <span>Walks</span>
          <select value={chosen} onChange={(e) => setChosen(e.target.value)}>
            {GROUPS.map(([g, l]) => (
              <option key={g} value={g}>
                {l}
              </option>
            ))}
          </select>
        </label>

        <div className="charts">
          {MEASURES.map((m) => (
            <Chart key={m.key} measure={m} rows={runs.map((run) => ({ run, r: group(run, chosen)[m.key] }))} />
          ))}
        </div>

        <section className="tag">
          <div className="table-wrap">
            <table>
              <caption>Every measure, with 95% ranges: {label}</caption>
              <thead>
                <tr>
                  <th scope="col">Driver</th>
                  {MEASURES.map((m) => (
                    <th key={m.key} scope="col">
                      {m.title}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {runs.map((run) => (
                  <tr key={run.driver}>
                    <th scope="row">{name(run)}</th>
                    {MEASURES.map((m) => (
                      <td key={m.key}>{m.cell(group(run, chosen)[m.key])}</td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>

        <section className="tag replays" aria-labelledby="replays-title">
          <h2 id="replays-title">Watch it lose the shopper</h2>
          <p className="fine">Each link replays that test walk in the store exactly as it ran.</p>
          {runs.map((run) => (
            <ul key={run.driver}>
              {run.walks
                .filter((w) => w.lost)
                .slice(0, 4)
                .map((w) => (
                  <li key={w.seed}>
                    <a href={`?seed=${w.seed}&crowd=${w.crowd}&driver=${run.driver}${w.hard ? "&hard=1" : ""}#/store`}>
                      {name(run)}: store {w.seed}, {w.crowd} crowd{w.hard ? ", hard walk" : ""}
                    </a>
                  </li>
                ))}
            </ul>
          ))}
        </section>
      </div>
    </main>
  );
}
