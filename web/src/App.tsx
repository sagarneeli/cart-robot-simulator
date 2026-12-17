import { Moon, Sun } from "lucide-react";
import { lazy, Suspense, useState } from "react";
import { StoreScreen } from "./store/StoreScreen";
import { useMedia, useRoute } from "./ui/media";

// The camera screen and its vision code load only when that screen opens.
const Camera = lazy(() => import("./ui/Camera"));
const Results = lazy(() => import("./ui/Results"));

export type ThemeName = "light" | "dark";

export function App() {
  const prefersDark = useMedia("(prefers-color-scheme: dark)");
  const [chosen, setChosen] = useState<ThemeName | null>(null);
  const theme: ThemeName = chosen ?? (prefersDark ? "dark" : "light");
  const route = useRoute();
  const next = theme === "dark" ? "light" : "dark";

  return (
    <div className="app" data-theme={theme}>
      <header className="top">
        <a className="wordmark" href="#/store" aria-label="Cart Robot Simulator, home">
          <img src="/icon.svg" alt="" width="28" height="28" />
          <span>
            Cart Robot <span className="wide">Simulator</span>
          </span>
        </a>
        <nav aria-label="Screens">
          {(["store", "camera", "results"] as const).map((r) => (
            <a key={r} href={`#/${r}`} aria-current={route === r ? "page" : undefined}>
              {r[0].toUpperCase() + r.slice(1)}
            </a>
          ))}
        </nav>
        <button className="icon-button" onClick={() => setChosen(next)} aria-label={`Switch to the ${next} theme`}>
          {theme === "dark" ? <Sun aria-hidden size={18} /> : <Moon aria-hidden size={18} />}
        </button>
      </header>
      {route === "store" ? (
        <StoreScreen theme={theme} />
      ) : route === "camera" ? (
        <Suspense>
          <Camera />
        </Suspense>
      ) : (
        <Suspense>
          <Results />
        </Suspense>
      )}
    </div>
  );
}
