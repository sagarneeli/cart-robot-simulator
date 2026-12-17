import { useRef, useState } from "react";

const RADIUS = 46;

/** A thumb stick for touch screens. Up walks away from the camera. */
export function Stick({ onMove, onStart }: { onMove: (forward: number, right: number) => void; onStart: () => void }) {
  const base = useRef<HTMLDivElement>(null);
  const [knob, setKnob] = useState<[number, number]>([0, 0]);
  const pointer = useRef<number | null>(null);

  const update = (e: React.PointerEvent) => {
    const r = base.current!.getBoundingClientRect();
    let dx = e.clientX - (r.left + r.width / 2);
    let dy = e.clientY - (r.top + r.height / 2);
    const len = Math.hypot(dx, dy);
    if (len > RADIUS) [dx, dy] = [(dx / len) * RADIUS, (dy / len) * RADIUS];
    setKnob([dx, dy]);
    onMove(-dy / RADIUS, dx / RADIUS);
  };
  const end = () => {
    pointer.current = null;
    setKnob([0, 0]);
    onMove(0, 0);
  };

  return (
    <div
      ref={base}
      className="stick"
      role="group"
      aria-label="Walk: drag to move the shopper"
      onPointerDown={(e) => {
        pointer.current = e.pointerId;
        e.currentTarget.setPointerCapture(e.pointerId);
        onStart();
        update(e);
      }}
      onPointerMove={(e) => pointer.current === e.pointerId && update(e)}
      onPointerUp={end}
      onPointerCancel={end}
      onLostPointerCapture={end}
    >
      <div className="knob" style={{ transform: `translate(${knob[0]}px, ${knob[1]}px)` }} />
    </div>
  );
}
