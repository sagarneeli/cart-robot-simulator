import { Pause, Play, Radar } from "lucide-react";
import type { Crowd, DriverName } from "../sim/engine";
import type { View } from "../store/scene";

interface Props {
  driver: DriverName;
  crowd: Crowd;
  view: View;
  sensing: boolean;
  paused: boolean;
  onDriver: (d: DriverName) => void;
  onCrowd: (c: Crowd) => void;
  onView: (v: View) => void;
  onSensing: () => void;
  onPause: () => void;
}

/** The control strip along the bottom: driver, crowd, view, sensing layers and pause. */
export function Rail(p: Props) {
  return (
    <section className="tag rail" aria-label="Controls">
      <label className="field">
        <span>Driver</span>
        <select value={p.driver} onChange={(e) => p.onDriver(e.target.value as DriverName)}>
          <option value="bug2">Bug2</option>
          <option value="dijkstra">Dijkstra</option>
          <option value="astar">A*</option>
          <option value="learned" disabled>
            Learned (training)
          </option>
        </select>
      </label>
      <label className="field">
        <span>Crowd</span>
        <select value={p.crowd} onChange={(e) => p.onCrowd(e.target.value as Crowd)}>
          <option value="empty">Empty</option>
          <option value="normal">Normal</option>
          <option value="busy">Busy</option>
        </select>
      </label>
      <label className="field">
        <span>View</span>
        <select value={p.view} onChange={(e) => p.onView(e.target.value as View)}>
          <option value="behind">Behind shopper</option>
          <option value="above">From above</option>
          <option value="cart">From the cart</option>
        </select>
      </label>
      <div className="buttons">
        <button className="button" aria-pressed={p.sensing} onClick={p.onSensing} title="Scan, tracked shopper and planned path (L)">
          <Radar aria-hidden size={17} /> <span className="button-text">Sensing</span>
        </button>
        <button className="button" onClick={p.onPause} title="Pause or resume (P)">
          {p.paused ? <Play aria-hidden size={17} /> : <Pause aria-hidden size={17} />}{" "}
          <span className="button-text">{p.paused ? "Resume" : "Pause"}</span>
        </button>
      </div>
    </section>
  );
}
