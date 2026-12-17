import { useEffect, useRef } from "react";

const W = 96;
const H = 64;

/** The cart's own camera picture, drawn crisp at four times its size. */
export function CameraTag({ onPicture }: { onPicture: React.RefObject<((p: Uint8Array) => void) | null> }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const g = canvas.current?.getContext("2d");
    if (!g) return;
    const image = g.createImageData(W, H);
    onPicture.current = (p) => {
      for (let i = 0, j = 0; i < W * H * 3; i += 3, j += 4) {
        image.data[j] = p[i];
        image.data[j + 1] = p[i + 1];
        image.data[j + 2] = p[i + 2];
        image.data[j + 3] = 255;
      }
      g.putImageData(image, 0, 0);
    };
    return () => {
      onPicture.current = null;
    };
  }, [onPicture]);
  return (
    <section className="tag camera-tag" aria-label="Cart camera">
      <p className="label">Cart camera</p>
      <canvas ref={canvas} width={W} height={H} role="img" aria-label="Picture from the cart's camera, 96 by 64 pixels" />
    </section>
  );
}
