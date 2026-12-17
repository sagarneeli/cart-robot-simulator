/** Shown when the browser cannot draw 3D. */
export function NoWebGL() {
  return (
    <main className="later">
      <div className="tag">
        <h1>This browser can't show the 3D view</h1>
        <p>
          The store is drawn with WebGL, which is turned off or missing here. You can still read how each driver did, and
          try the simulator on another browser or device.
        </p>
        <a href="#/results">See the results</a>
      </div>
    </main>
  );
}
