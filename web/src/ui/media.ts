import { useSyncExternalStore } from "react";

/** True while a media query matches. */
export function useMedia(query: string) {
  return useSyncExternalStore(
    (change) => {
      const m = window.matchMedia(query);
      m.addEventListener("change", change);
      return () => m.removeEventListener("change", change);
    },
    () => window.matchMedia(query).matches,
    () => false,
  );
}

/** The page's route, from the hash: store, camera or results. */
export function useRoute() {
  return useSyncExternalStore(
    (change) => {
      window.addEventListener("hashchange", change);
      return () => window.removeEventListener("hashchange", change);
    },
    () => (window.location.hash.replace(/^#\/?/, "") || "store") as "store" | "camera" | "results",
    () => "store" as const,
  );
}
