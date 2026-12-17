import { Camera as CameraIcon, Crosshair, Film, Pause, Play } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { Answer, Ask } from "../camera/vision.worker";
import { distance } from "../camera/distance";
import { drive, move, type Pose } from "../camera/follow";
import { choose, type Lock, type Person, type Seen } from "../camera/identity";

type State = "intro" | "loading" | "running" | "blocked" | "lost" | "failed";
type Source = "camera" | "sample";

const HFOV = (60 * Math.PI) / 180;
const GUESS = { camera: 0.7, sample: 0.22 }; // how tall someone 2 m away looks before calibrating
const HOLD = 8; // pictures an arm signal must last
const SAMPLE = "/samples/walk.webm";

interface Reading {
  people: number;
  target?: Person;
  metres?: ReturnType<typeof distance>;
  searching: boolean;
  fps: number;
}

/** Camera mode: the cart follows the person in front of the camera. Video stays in this tab. */
export default function Camera() {
  const main = useRef<HTMLElement>(null);
  const video = useRef<HTMLVideoElement>(null);
  const boxes = useRef<HTMLCanvasElement>(null);
  const floor = useRef<HTMLCanvasElement>(null);
  const stop = useRef<() => void>(() => {});
  const live = useRef({ following: false, cal: GUESS.camera, lock: undefined as Lock | undefined, pose: { x: 0, y: 0, heading: 0 } as Pose });
  const [state, setState] = useState<State>("intro");
  const [source, setSource] = useState<Source>();
  const [problem, setProblem] = useState("");
  const [following, setFollowingState] = useState(false);
  const [reading, setReading] = useState<Reading>({ people: 0, searching: false, fps: 0 });
  const [turned, setTurned] = useState(false);

  const setFollowing = (on: boolean) => {
    live.current.following = on;
    setFollowingState(on);
    if (on) setTurned(false);
  };

  useEffect(() => () => stop.current(), []);

  async function begin(kind: Source) {
    stop.current();
    setSource(kind);
    setProblem("");
    setFollowing(false);
    setTurned(false);
    live.current = { ...live.current, cal: GUESS[kind], lock: undefined, pose: { x: 0, y: 0, heading: 0 } };
    setState("loading");
    const v = video.current!;
    let stream: MediaStream | undefined;
    let stopped = false;
    let worker: Worker | undefined;
    let handle = 0;
    stop.current = () => {
      stopped = true;
      stream?.getTracks().forEach((t) => t.stop());
      worker?.terminate();
      if ("cancelVideoFrameCallback" in v) v.cancelVideoFrameCallback(handle);
      v.srcObject = null;
      v.removeAttribute("src");
    };

    try {
      if (kind === "camera") {
        stream = await navigator.mediaDevices.getUserMedia({ video: { facingMode: "user", width: { ideal: 640 }, height: { ideal: 480 } }, audio: false });
        stream.getVideoTracks()[0].addEventListener("ended", () => {
          if (stopped) return;
          setFollowing(false);
          setState("lost");
        });
        v.srcObject = stream;
      } else {
        v.src = SAMPLE;
      }
      await v.play();
      worker = new Worker(new URL("../camera/vision.worker.ts", import.meta.url), { type: "module" });
      await new Promise<void>((ok, fail) => {
        worker!.onmessage = (e: MessageEvent<Answer>) => ("ready" in e.data ? ok() : "failed" in e.data && fail(new Error(e.data.failed)));
        worker!.onerror = (e) => fail(new Error(e.message));
        worker!.postMessage("load");
      });
    } catch (err) {
      if (stopped) return; // the visitor left or started again
      console.warn("camera mode could not start", err);
      stop.current();
      const name = err instanceof DOMException ? err.name : "";
      if (name === "NotAllowedError" || name === "SecurityError") setState("blocked");
      else {
        setProblem(name === "NotFoundError" ? "No camera was found on this device." : "The camera or the vision models could not start here.");
        setState("failed");
      }
      return;
    }
    if (stopped) return;
    setState("running");

    // A turned phone swaps the picture's width and height, so the distance tuning and the angles no longer hold.
    let wide = v.videoWidth >= v.videoHeight;
    v.addEventListener("resize", () => {
      if (stopped || !v.videoWidth || v.videoWidth >= v.videoHeight === wide) return;
      wide = !wide;
      setFollowing(false);
      live.current.cal = GUESS[kind];
      setTurned(true);
    });

    let busy = false;
    let frames = 0;
    let fps = 0;
    let second = performance.now();
    let last = performance.now();
    let run = { g: undefined as Seen["gesture"], n: 0 };

    worker.onmessage = (e: MessageEvent<Answer>) => {
      if (!("seen" in e.data) || stopped) return;
      busy = false;
      const now = performance.now();
      frames++;
      if (now - second >= 1000) [fps, frames, second] = [Math.round((frames * 1000) / (now - second)), 0, now];
      const { seen } = e.data;
      const l = live.current;
      l.lock = choose(seen.people, l.lock);
      const target = l.lock && l.lock.index >= 0 ? seen.people[l.lock.index] : undefined;
      run = seen.gesture === run.g ? { g: run.g, n: run.n + 1 } : { g: seen.gesture, n: 1 };
      if (run.n === HOLD && run.g) setFollowing(run.g === "up");
      const metres = target && distance(target.heightRatio, l.cal);
      const bearing = target ? (target.box.x + target.box.w / 2 - 0.5) * HFOV : 0;
      l.pose = move(l.pose, drive(target && metres && { bearing, metres: metres.metres }, l.following), Math.min(0.2, (now - last) / 1000));
      last = now;
      drawBoxes(boxes.current, seen.people, l.lock?.index ?? -1, v);
      drawFloor(floor.current, l.pose, target && metres ? { bearing, metres: metres.metres } : undefined);
      setReading({ people: seen.people.length, target, metres, searching: !!l.lock && l.lock.index < 0, fps });
    };

    const tick = () => {
      if (stopped) return;
      handle = "requestVideoFrameCallback" in v ? v.requestVideoFrameCallback(tick) : requestAnimationFrame(tick);
      if (busy || v.readyState < 2 || !v.videoWidth) return;
      busy = true;
      const target = live.current.lock && live.current.lock.index >= 0 ? live.current.lock.box : undefined;
      createImageBitmap(v).then(
        (frame) => (stopped ? frame.close() : worker!.postMessage({ frame, at: performance.now(), target } satisfies Ask, [frame])),
        () => (busy = false),
      );
    };
    tick();
  }

  const calibrate = () => {
    if (!reading.target) return;
    live.current.cal = reading.target.heightRatio;
    setTurned(false);
  };

  const status = !reading.target ? (reading.searching ? "Looking for you again" : "No one in view") : following ? "Following" : "Paused";
  const shown = state === "loading" || state === "running" || state === "lost";

  return (
    <main
      ref={main}
      className="camera-screen"
      data-state={state}
      data-source={source}
      data-people={reading.people}
      data-target-x={reading.target ? (reading.target.box.x + reading.target.box.w / 2).toFixed(3) : ""}
      data-following={following}
      data-fps={reading.fps}
    >
      <div className={`stage${source === "camera" ? " mirror" : ""}`} hidden={!shown}>
        <video ref={video} muted playsInline loop aria-label={source === "sample" ? "Sample clip of a person walking" : "Your camera"} />
        <canvas ref={boxes} className="boxes" aria-hidden />
        {state === "loading" && <p className="tag notice">Loading the vision models…</p>}
      </div>

      {(state === "intro" || state === "blocked" || state === "failed") && (
        <section className="tag camera-intro" aria-labelledby="camera-title">
          <h1 id="camera-title">Follow me, with your camera</h1>
          {state === "blocked" ? (
            <p role="alert">The camera is blocked. You can allow it in this site's settings, or watch the sample clip instead.</p>
          ) : state === "failed" ? (
            <p role="alert">{problem} You can still watch the sample clip.</p>
          ) : (
            <>
              <p>The cart follows the person in front of the camera. Video stays on this device: nothing is uploaded or saved, and no face features are used.</p>
              <p>One camera gives no scan or floor plan, so this mode uses a single rule instead of the four drivers: turn toward the person and keep 1.2 m away.</p>
              <p className="fine">The vision models, about 27 MB, load only when you start.</p>
            </>
          )}
          <div className="buttons">
            <button className="button primary" onClick={() => begin("camera")}>
              <CameraIcon aria-hidden size={17} />
              {state === "intro" ? "Use my camera" : "Try the camera again"}
            </button>
            <button className="button" onClick={() => begin("sample")}>
              <Film aria-hidden size={17} />
              Use the sample clip
            </button>
          </div>
        </section>
      )}

      {shown && (
        <aside className="tag camera-panel" aria-label="Following">
          <p className="status-row" aria-live="polite" data-on={state === "running" && !!reading.target && following}>
            <span className="dot" aria-hidden />
            {state === "lost" ? "Camera stopped" : state === "loading" ? "Starting" : status}
            <span className="rate">{state === "running" && `${reading.fps} pictures a second`}</span>
          </p>
          {state === "lost" ? (
            <p role="alert">The camera stopped, so the cart is paused.</p>
          ) : (
            <div>
              <p className="measure">
                <strong>{reading.metres ? reading.metres.metres.toFixed(1) : "–"}</strong> m away
              </p>
              <p className="fine">{reading.metres ? `Estimate: about ${reading.metres.low.toFixed(1)} to ${reading.metres.high.toFixed(1)} m` : "Distance shows once someone is in view"}</p>
            </div>
          )}
          <div className="buttons">
            {state === "lost" ? (
              <button className="button primary" onClick={() => begin("camera")}>
                <CameraIcon aria-hidden size={17} />
                Try again
              </button>
            ) : (
              <>
                <button className="button" aria-pressed={following} disabled={state !== "running"} onClick={() => setFollowing(true)}>
                  <Play aria-hidden size={17} />
                  Follow
                </button>
                <button className="button" aria-pressed={!following} disabled={state !== "running"} onClick={() => setFollowing(false)}>
                  <Pause aria-hidden size={17} />
                  Pause
                </button>
                <button className="button" disabled={!reading.target} onClick={calibrate} title="Stand about 2 m from the camera, then press">
                  <Crosshair aria-hidden size={17} />
                  I'm 2 m away
                </button>
              </>
            )}
          </div>
          {turned && <p role="status">The phone turned, so the cart paused. Stand about 2 m away, press "I'm 2 m away", then Follow.</p>}
          <p className="hint">Raise one arm to follow, both arms to pause. Distance is an estimate; stand about 2 m away and press "I'm 2 m away" to tune it.</p>
          <canvas ref={floor} className="floor" role="img" aria-label="Top-down view of the cart and the person it follows" />
          {source === "sample" && (
            <p className="fine">
              Sample clip:{" "}
              <a href="https://commons.wikimedia.org/wiki/File:Kobuleti2025ispani-walking.webm" target="_blank" rel="noreferrer">
                Vitaly Zdanevich
              </a>
              , CC BY 4.0, cut and scaled.
            </p>
          )}
        </aside>
      )}
    </main>
  );
}

const ink = (el: Element, name: string) => getComputedStyle(el).getPropertyValue(name).trim();

function drawBoxes(c: HTMLCanvasElement | null, people: Person[], target: number, v: HTMLVideoElement) {
  if (!c) return;
  if (c.width !== v.videoWidth || c.height !== v.videoHeight) [c.width, c.height] = [v.videoWidth, v.videoHeight];
  const g = c.getContext("2d")!;
  g.clearRect(0, 0, c.width, c.height);
  const scale = c.width / 320;
  people.forEach((p, i) => {
    const mine = i === target;
    g.strokeStyle = mine ? ink(c, "--lock") : "rgb(255 255 255 / 0.85)";
    g.lineWidth = (mine ? 3 : 1.5) * scale;
    g.setLineDash(mine ? [] : [5 * scale, 4 * scale]);
    g.strokeRect(p.box.x * c.width, p.box.y * c.height, p.box.w * c.width, p.box.h * c.height);
  });
}

/** Cart at the bottom centre, facing up; the floor grid moves under it. */
function drawFloor(c: HTMLCanvasElement | null, pose: Pose, target?: { bearing: number; metres: number }) {
  if (!c) return;
  const dpr = devicePixelRatio || 1;
  const [w, h] = [c.clientWidth * dpr, c.clientHeight * dpr];
  if (c.width !== w || c.height !== h) [c.width, c.height] = [w, h];
  const g = c.getContext("2d")!;
  const m = 34 * dpr; // pixels per metre
  const [cx, cy] = [w / 2, h * 0.78];
  g.clearRect(0, 0, w, h);
  g.save();
  g.translate(cx, cy);
  g.rotate(-pose.heading);
  g.strokeStyle = ink(c, "--tag-line");
  g.lineWidth = dpr;
  const step = 0.5 * m;
  const [ox, oy] = [(-pose.x * m) % step, (pose.y * m) % step];
  for (let i = -12; i <= 12; i++) {
    g.beginPath();
    g.moveTo(ox + i * step, -h * 1.5);
    g.lineTo(ox + i * step, h * 1.5);
    g.moveTo(-w * 1.5, oy + i * step);
    g.lineTo(w * 1.5, oy + i * step);
    g.stroke();
  }
  g.restore();
  if (target) {
    const [px, py] = [cx + Math.sin(target.bearing) * target.metres * m, cy - Math.cos(target.bearing) * target.metres * m];
    g.setLineDash([4 * dpr, 4 * dpr]);
    g.strokeStyle = ink(c, "--ink-2");
    g.beginPath();
    g.arc(px, py, 1.2 * m, 0, Math.PI * 2);
    g.stroke();
    g.setLineDash([]);
    g.fillStyle = ink(c, "--lock");
    g.beginPath();
    g.arc(px, py, 7 * dpr, 0, Math.PI * 2);
    g.fill();
  }
  g.fillStyle = ink(c, "--ink");
  g.beginPath();
  g.moveTo(cx, cy - 12 * dpr);
  g.lineTo(cx + 9 * dpr, cy + 9 * dpr);
  g.lineTo(cx - 9 * dpr, cy + 9 * dpr);
  g.closePath();
  g.fill();
}
