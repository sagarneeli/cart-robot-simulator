import { useEffect, useMemo, useRef, useState } from "react";
import { matchCommand, type CommandName } from "../sim/commands";
import type { Crowd, DriverName } from "../sim/engine";
import { fromLink, toLink } from "../sim/share";
import { useWalk } from "../sim/useWalk";
import { CameraTag } from "../ui/CameraTag";
import { Compare } from "../ui/Compare";
import { useMedia } from "../ui/media";
import { NoWebGL } from "../ui/NoWebGL";
import { Rail } from "../ui/Rail";
import { Shopping } from "../ui/Shopping";
import { StatusTag } from "../ui/StatusTag";
import { Stick } from "../ui/Stick";
import { createScene, type Scene, type Theme, type View } from "./scene";

const WALKING = 1.4;

function webglWorks() {
  try {
    const c = document.createElement("canvas");
    return !!(c.getContext("webgl2") ?? c.getContext("webgl"));
  } catch {
    return false;
  }
}

const ARROWS: Record<string, [number, number]> = {
  ArrowUp: [1, 0],
  KeyW: [1, 0],
  ArrowDown: [-1, 0],
  KeyS: [-1, 0],
  ArrowLeft: [0, -1],
  KeyA: [0, -1],
  ArrowRight: [0, 1],
  KeyD: [0, 1],
};

export function StoreScreen({ theme }: { theme: Theme }) {
  const reducedMotion = useMedia("(prefers-reduced-motion: reduce)");
  const touch = useMedia("(pointer: coarse)");
  const [webgl] = useState(webglWorks);
  const [link] = useState(() => fromLink(location.href));
  const seed = link.seed;
  const [driver, setDriver] = useState<DriverName>(link.driver);
  const [crowd, setCrowd] = useState<Crowd>(link.crowd);
  const [command, setCommand] = useState<CommandName>("follow");
  const [heard, setHeard] = useState<string | null>(null);
  const [comparing, setComparing] = useState<Uint8Array | null>(null);
  const [marks, setMarks] = useState<{ marks: { x: number; y: number }[]; route: [number, number][] }>({ marks: [], route: [] });
  const [view, setView] = useState<View>("behind");
  const [sensing, setSensing] = useState(true);
  const [paused, setPaused] = useState(false);
  const [context, setContext] = useState<"ok" | "lost" | "gone">("ok");
  // A new number gives a fresh canvas, and so a fresh 3D context, when the old one never came back.
  const [canvasKey, setCanvasKey] = useState(0);
  const [glide, setGlide] = useState<"playing" | "done" | "skipped">(reducedMotion ? "skipped" : "playing");
  const [waiting, setWaiting] = useState(reducedMotion);
  const walk = useWalk({ seed, crowd, driver, reducedMotion, hard: link.hard });
  const canvas = useRef<HTMLCanvasElement>(null);
  const scene = useRef<Scene | null>(null);
  const picture = useRef<(p: Uint8Array) => void>(null);
  const glided = useRef(false);
  const held = useRef(new Set<string>());

  // Build the 3D store when the simulator is ready, and again for a new crowd.
  useEffect(() => {
    if (!walk.store || !canvas.current || !webgl) return;
    const s = createScene(canvas.current, walk.store, { reducedMotion });
    scene.current = s;
    if (!glided.current) {
      glided.current = true;
      s.glide();
      if (!reducedMotion) setTimeout(() => setGlide((g) => (g === "playing" ? "done" : g)), 2200);
    }
    let lastPicture = -1;
    walk.onFrame.current = (frame, alpha, dt) => {
      s.draw(frame, alpha, dt);
      const tick = frame.view[15];
      if (picture.current && tick !== lastPicture && tick % 5 === 0) {
        lastPicture = tick;
        const p = walk.sim.current?.picture();
        if (p?.length) picture.current(p);
      }
    };
    return () => {
      walk.onFrame.current = null;
      scene.current = null;
      s.dispose();
    };
  }, [walk.store, webgl, reducedMotion, walk.onFrame, walk.sim, canvasKey]);

  // The address bar is the link: it holds the store, crowd and driver, but not the walk.
  useEffect(() => history.replaceState(history.state, "", toLink({ seed, crowd, driver, hard: link.hard })), [seed, crowd, driver, link.hard]);
  useEffect(() => walk.sim.current?.command(command), [command, walk.store, walk.sim]);

  const say = (text: string) => {
    const m = matchCommand(text);
    if (m) {
      setCommand(m.name);
      setHeard(`Heard: ${m.label}`);
    } else {
      setHeard(`Can't do "${text.trim()}". Try follow me, wait, stay closer, stay back, keep left or keep right.`);
    }
    return !!m;
  };

  useEffect(() => scene.current?.shopping(marks.marks, marks.route), [marks, walk.store]);
  useEffect(() => scene.current?.theme(theme), [theme, walk.store]);
  useEffect(() => scene.current?.look(view), [view, walk.store]);
  useEffect(() => scene.current?.layers({ scan: sensing, tracking: sensing, path: sensing }), [sensing, walk.store]);
  useEffect(() => {
    if (walk.loop.current) walk.loop.current.paused = paused;
  }, [paused, walk.status]);

  const skipGlide = () => {
    scene.current?.skipGlide();
    setGlide((g) => (g === "playing" ? "skipped" : g));
  };

  const startWalk = () => {
    walk.loop.current?.start();
    setWaiting(false);
  };

  /** Walks the visitor's shopper; (forward, right) are relative to the view. */
  const walkToward = (forward: number, right: number) => {
    const loop = walk.loop.current;
    const s = scene.current;
    if (!loop || !s) return;
    const a = s.forward();
    const len = Math.hypot(forward, right);
    const k = len > 1 ? WALKING / len : WALKING;
    loop.move((Math.cos(a) * forward - Math.sin(a) * right) * k, (Math.sin(a) * forward + Math.cos(a) * right) * k);
    setWaiting(false);
  };

  useEffect(() => {
    const keys = held.current;
    // Inside a menu the arrow and letter keys belong to the menu; shortcuts still work.
    const typing = (e: KeyboardEvent) =>
      (e.target instanceof HTMLInputElement && e.target.type !== "checkbox") || (e.target instanceof HTMLSelectElement && (ARROWS[e.code] || e.key === " " || e.key === "Enter"));
    const apply = () => {
      let [f, r] = [0, 0];
      for (const k of keys) {
        f += ARROWS[k][0];
        r += ARROWS[k][1];
      }
      walkToward(f, r);
    };
    const down = (e: KeyboardEvent) => {
      // Escape leaves a menu, handing the arrow keys back to walking.
      if (e.key === "Escape" && e.target instanceof HTMLSelectElement) e.target.blur();
      if (typing(e) || e.metaKey || e.ctrlKey || e.altKey) return;
      skipGlide();
      if (ARROWS[e.code]) {
        e.preventDefault();
        keys.add(e.code);
        apply();
      } else if (e.key === "p" || e.key === "P") {
        setPaused((p) => !p);
      } else if (e.key === "1" || e.key === "2" || e.key === "3") {
        setView((["behind", "above", "cart"] as const)[Number(e.key) - 1]);
      } else if (e.key === "l" || e.key === "L") {
        setSensing((v) => !v);
      }
    };
    const up = (e: KeyboardEvent) => {
      if (keys.delete(e.code)) apply();
    };
    const release = () => {
      if (keys.size) {
        keys.clear();
        apply();
      }
    };
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    window.addEventListener("blur", release);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      window.removeEventListener("blur", release);
    };
    // walkToward reads refs only.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const c = canvas.current;
    if (!c) return;
    const lost = (e: Event) => {
      e.preventDefault();
      setContext("lost");
    };
    const back = () => setContext("ok");
    c.addEventListener("webglcontextlost", lost);
    c.addEventListener("webglcontextrestored", back);
    return () => {
      c.removeEventListener("webglcontextlost", lost);
      c.removeEventListener("webglcontextrestored", back);
    };
  }, [webgl, canvasKey]);

  // Phones may drop the 3D view and never give it back. Pause the walk rather than run it unseen.
  useEffect(() => {
    if (context !== "lost") return;
    const wait = setTimeout(() => {
      setContext("gone");
      setPaused(true);
    }, 2000);
    return () => clearTimeout(wait);
  }, [context]);

  const restart3D = () => {
    setCanvasKey((k) => k + 1);
    setContext("ok");
    setPaused(false);
  };

  const status = walk.status;
  const data = useMemo(
    () => ({
      "data-tick": status?.tick ?? 0,
      "data-cart": status ? status.cart.map((v) => v.toFixed(3)).join(",") : "",
      "data-shopper": status ? status.shopper.map((v) => v.toFixed(2)).join(",") : "",
      "data-driver-mode": status?.mode ?? "demo",
      "data-frames": scene.current?.frames ?? 0,
    }),
    [status],
  );

  if (!webgl) return <NoWebGL />;

  return (
    <main
      className="store"
      data-testid="store"
      data-view={view}
      data-seed={seed}
      data-crowd={crowd}
      data-hard={!!link.hard}
      data-command={command}
      data-marks={marks.marks.length}
      data-glide={glide}
      data-context={context}
      {...data}
    >
      <canvas
        key={canvasKey}
        ref={canvas}
        className="world"
        role="img"
        aria-label="3D store: a shopper walks through the aisles and the robot cart follows"
        onPointerDown={skipGlide}
      />
      {context === "gone" && (
        <div className="tag notice" role="alert">
          <p>The 3D view stopped, which phones sometimes do to save memory. The walk is paused.</p>
          <button type="button" className="button primary" onClick={restart3D}>
            Restart the 3D view
          </button>
        </div>
      )}
      {walk.error && (
        <div className="tag notice" role="alert">
          <p>The simulator could not start: {walk.error}</p>
        </div>
      )}
      <div className="hud hud-top">
        <StatusTag
          status={status}
          driver={driver}
          paused={paused}
          waiting={waiting}
          touch={touch}
          onStart={startWalk}
          loading={!walk.ready && !walk.error}
          heard={heard}
        />
      </div>
      <div className="hud hud-right">
        <Shopping store={walk.store} shopper={status?.shopper ?? null} onRoute={(m, route) => setMarks({ marks: m, route })} />
      </div>
      <div className="hud hud-bottom">
        <CameraTag onPicture={picture} />
        <Rail
          driver={driver}
          crowd={crowd}
          view={view}
          sensing={sensing}
          paused={paused}
          onDriver={setDriver}
          onCrowd={setCrowd}
          onView={setView}
          onSensing={() => setSensing((v) => !v)}
          onPause={() => setPaused((p) => !p)}
          onSay={say}
          onCompare={() => {
            const s = walk.sim.current;
            if (s) setComparing(s.record());
          }}
        />
      </div>
      {comparing && walk.store && <Compare walk={comparing} store={walk.store} onClose={() => setComparing(null)} />}
      {touch && <Stick onMove={walkToward} onStart={skipGlide} />}
    </main>
  );
}
