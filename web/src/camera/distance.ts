/** Distance from how tall someone looks, after a calibration taken at about 2 m.
 *  ponytail: pinhole model, a fixed ±15 % range covers stance and height error. */
export function distance(heightRatio: number, calibration: number) {
  const metres = (2 * calibration) / Math.max(heightRatio, 0.01);
  return { metres, low: metres * 0.85, high: metres * 1.15 };
}
