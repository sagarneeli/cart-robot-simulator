import { X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { compareWalk, type DriverRun } from "../sim/compare";
import type { StoreData } from "../store/scene";
import { DRIVER_NAMES } from "./StatusTag";

/** How each driver's path is drawn: a colour and a line style, so the paths differ without colour too. */
const STYLE: Record<string, { color: string; dash: number[]; line: string }> = {
  astar: { color: "--path", dash: [], line: "solid" },
  dijkstra: { color: "--scan", dash: [7, 5], line: "dashed" },
  bug2: { color: "--lock", dash: [1, 5], line: "dotted" },
};

function draw(canvas: HTMLCanvasElement, store: StoreData, runs: DriverRun[]) {
  const css = getComputedStyle(canvas);
  const g = canvas.getContext("2d");
  if (!g) return;
  const ratio = devicePixelRatio || 1;
  const w = canvas.clientWidth;
  const h = canvas.clientHeight;
  canvas.width = w * ratio;
  canvas.height = h * ratio;
  const k = Math.min(w / store.width, h / store.depth);
  const [ox, oy] = [(w - store.width * k) / 2, (h - store.depth * k) / 2];
  g.setTransform(ratio * k, 0, 0, -ratio * k, ratio * ox, ratio * (h - oy));
  g.fillStyle = css.getPropertyValue("--shelf-plan").trim();
  for (const r of [...store.shelves, ...store.checkouts]) g.fillRect(r.x0, r.y0, r.x1 - r.x0, r.y1 - r.y0);
  const line = (p: Float32Array, color: string, width: number, dash: number[]) => {
    g.beginPath();
    for (let i = 0; i + 1 < p.length; i += 2) (i ? g.lineTo : g.moveTo).call(g, p[i], p[i + 1]);
    g.strokeStyle = color;
    g.lineWidth = width / k;
    g.setLineDash(dash.map((d) => d / k));
    g.lineCap = "round";
    g.lineJoin = "round";
    g.stroke();
  };
  if (runs[0]) line(runs[0].shopper, css.getPropertyValue("--ink-2").trim(), 5, []);
  for (const r of runs) line(r.cart, css.getPropertyValue(STYLE[r.driver].color).trim(), 2.5, STYLE[r.driver].dash);
}

/** Replays the visitor's walk with every driver and draws their paths together. */
export function Compare({ walk, store, onClose }: { walk: Uint8Array; store: StoreData; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [runs, setRuns] = useState<DriverRun[] | null>(null);
  const [progress, setProgress] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const seconds = Math.round((walk.length - 14) / 8 / 50);

  useEffect(() => {
    dialog.current?.showModal();
    let alive = true;
    compareWalk(walk, (p) => alive && setProgress(p))
      .then((r) => alive && setRuns(r))
      .catch((e: Error) => alive && setError(e.message));
    return () => {
      alive = false;
    };
  }, [walk]);

  useEffect(() => {
    if (runs && canvas.current) draw(canvas.current, store, runs);
  }, [runs, store]);

  return (
    <dialog ref={dialog} className="tag compare" aria-labelledby="compare-title" onClose={onClose}>
      <header>
        <h2 id="compare-title">Your walk, every driver</h2>
        <button className="icon-button" onClick={() => dialog.current?.close()} aria-label="Close">
          <X aria-hidden size={18} />
        </button>
      </header>
      <p className="hint">The same {seconds} seconds of walking, played again with each driver.</p>
      {error ? (
        <p role="alert">The comparison stopped: {error}</p>
      ) : !runs ? (
        <p role="status" className="hint">
          Replaying… {Math.round(progress * 100)}%
        </p>
      ) : (
        <>
          <canvas ref={canvas} className="plan" role="img" aria-label="Floor plan showing the paths of the shopper and each driver" />
          <table>
            <thead>
              <tr>
                <th scope="col">Driver</th>
                <th scope="col">Near the shopper</th>
                <th scope="col">Contacts</th>
                <th scope="col">Safety stops</th>
                <th scope="col">Lost over 5 s</th>
              </tr>
            </thead>
            <tbody>
              {runs.map((r) => (
                <tr key={r.driver}>
                  <th scope="row">
                    <span className={"swatch " + STYLE[r.driver].line} style={{ borderColor: `var(${STYLE[r.driver].color})` }} aria-hidden />
                    {DRIVER_NAMES[r.driver]} <span className="sr-only">({STYLE[r.driver].line} line)</span>
                  </th>
                  <td>{Math.round(r.near * 100)}%</td>
                  <td>{r.contacts}</td>
                  <td>{r.stops}</td>
                  <td>{r.lost ? "Yes" : "No"}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="hint">
            <span className="swatch shopper" aria-hidden /> Thick grey line: the shopper. The learned driver is still training and joins this comparison once
            it is trained.
          </p>
        </>
      )}
    </dialog>
  );
}
