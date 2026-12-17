/// <reference lib="webworker" />
// Finds people in each picture, off the main thread. Pictures never leave this worker.
import { ObjectDetector, PoseLandmarker } from "@mediapipe/tasks-vision";
import wasmLoaderPath from "@mediapipe/tasks-vision/vision_wasm_module_internal.js?url";
import wasmBinaryPath from "@mediapipe/tasks-vision/vision_wasm_module_internal.wasm?url";
import { signal } from "./follow";
import type { Box, Person, Seen } from "./identity";

export type Ask = { frame: ImageBitmap; at: number; target?: Box };
export type Answer = { ready: true; gpu: boolean } | { seen: Seen; ms: number } | { failed: string };

const BASE = "/vision";
let detector: ObjectDetector;
let pose: PoseLandmarker;
const small = new OffscreenCanvas(96, 96);
const pen = small.getContext("2d", { willReadFrequently: true })!;
const crop = new OffscreenCanvas(256, 256);
const cropPen = crop.getContext("2d")!;

async function load(delegate: "GPU" | "CPU") {
  // The runtime is bundled by Vite, so it is served by this site at the pinned npm version.
  const files = { wasmLoaderPath, wasmBinaryPath };
  // The loader runs once per URL in a module worker, so the second task gets its own query.
  const again = { wasmLoaderPath: `${wasmLoaderPath}?pose`, wasmBinaryPath };
  detector = await ObjectDetector.createFromOptions(files, {
    baseOptions: { modelAssetPath: `${BASE}/detector.tflite`, delegate },
    runningMode: "VIDEO",
    categoryAllowlist: ["person"],
    scoreThreshold: 0.35,
    maxResults: 5,
  });
  // The pose model reads one person at a time, so it only ever sees the locked person's crop.
  pose = await PoseLandmarker.createFromOptions(again, {
    baseOptions: { modelAssetPath: `${BASE}/pose.task`, delegate },
    runningMode: "IMAGE",
    numPoses: 1,
  });
}

/** Mean colour of part of a box, from a small copy of the picture. */
function mean(b: Box, top: number, bottom: number) {
  const x = Math.round((b.x + b.w * 0.3) * small.width);
  const y = Math.round((b.y + b.h * top) * small.height);
  const w = Math.max(1, Math.round(b.w * 0.4 * small.width));
  const h = Math.max(1, Math.round(b.h * (bottom - top) * small.height));
  const px = pen.getImageData(x, y, w, h).data;
  const sum = [0, 0, 0];
  for (let i = 0; i < px.length; i += 4) for (let c = 0; c < 3; c++) sum[c] += px[i + c];
  return sum.map((s) => s / (px.length / 4) / 255);
}

function armSignal(frame: ImageBitmap, b: Box) {
  const pad = 0.15;
  const [x, y] = [Math.max(0, b.x - b.w * pad), Math.max(0, b.y - b.h * pad)];
  const [w, h] = [Math.min(1 - x, b.w * (1 + 2 * pad)), Math.min(1 - y, b.h * (1 + 2 * pad))];
  cropPen.clearRect(0, 0, 256, 256);
  cropPen.drawImage(frame, x * frame.width, y * frame.height, w * frame.width, h * frame.height, 0, 0, 256, 256);
  const lm = pose.detect(crop).landmarks[0];
  if (!lm) return undefined;
  const seen = (i: number) => ((lm[i].visibility ?? 1) > 0.5 ? lm[i].y : 1);
  return signal({ nose: lm[0].y, leftWrist: seen(15), rightWrist: seen(16) });
}

function look({ frame, at, target }: Ask): Seen {
  const found = detector.detectForVideo(frame, at).detections;
  pen.drawImage(frame, 0, 0, small.width, small.height);
  const people: Person[] = found.map((d) => {
    const bb = d.boundingBox!;
    const box = { x: bb.originX / frame.width, y: bb.originY / frame.height, w: bb.width / frame.width, h: bb.height / frame.height };
    return { box, colors: [...mean(box, 0.2, 0.5), ...mean(box, 0.6, 0.9)], heightRatio: box.h };
  });
  return { people, gesture: target ? armSignal(frame, target) : undefined };
}

let loading: Promise<boolean> | undefined;
self.onmessage = async (e: MessageEvent<Ask | "load">) => {
  if (e.data === "load") {
    loading ??= load("GPU").then(
      () => true,
      (err) => {
        console.warn("GPU failed, using the CPU", err);
        return load("CPU").then(() => false);
      },
    );
    try {
      postMessage({ ready: true, gpu: await loading } satisfies Answer);
    } catch (err) {
      postMessage({ failed: String(err) } satisfies Answer);
    }
    return;
  }
  const t0 = performance.now();
  try {
    const seen = look(e.data);
    postMessage({ seen, ms: performance.now() - t0 } satisfies Answer);
  } finally {
    e.data.frame.close();
  }
};
