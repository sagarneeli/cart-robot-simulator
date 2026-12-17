import { Check, ChevronDown, ChevronUp, Mic, Undo2 } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { matchList, PRODUCTS, type ListItem } from "../shop/match";
import { nearby, plan, walkway, type Stop } from "../shop/route";
import type { StoreData } from "../store/scene";

const API = (import.meta.env.VITE_API_URL as string | undefined) ?? "http://localhost:8000";

interface Proposal {
  items: ListItem[];
  missing: string[];
  notes: string[];
  source: "recipe" | "ai";
}

interface List {
  items: ListItem[];
  picked: Set<string>;
}

type Recognition = { lang: string; start(): void; stop(): void; onresult: ((e: { results: ArrayLike<ArrayLike<{ transcript: string }>> }) => void) | null; onend: (() => void) | null; onerror: (() => void) | null };
type RecognitionClass = new () => Recognition;

function recognitionClass(): RecognitionClass | undefined {
  const w = window as unknown as { SpeechRecognition?: RecognitionClass; webkitSpeechRecognition?: RecognitionClass };
  return w.SpeechRecognition ?? w.webkitSpeechRecognition;
}

const name = (id: string) => PRODUCTS.get(id)?.name ?? id;

/** Asks the assistant API, reading its lines as they arrive. */
async function askServer(question: string, onStep: (text: string) => void): Promise<Proposal> {
  const proposal: Proposal = { items: [], missing: [], notes: [], source: "ai" };
  let r: Response;
  // The free server can take about a minute to wake; past that, give up rather than wait forever.
  const signal = AbortSignal.timeout(90_000);
  try {
    r = await fetch(`${API}/v1/assistant`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ question }), signal });
  } catch {
    proposal.notes.push("The assistant server is asleep or offline. Recipes and product names still work; try again in a minute for anything else.");
    return proposal;
  }
  if (!r.ok || !r.body) {
    const message = await r.json().then((j: { error?: string }) => j.error, () => undefined);
    proposal.notes.push(message ?? "The assistant could not answer. Recipes and product names still work.");
    return proposal;
  }
  const reader = r.body.pipeThrough(new TextDecoderStream()).getReader();
  let buffer = "";
  try {
    await readLines();
  } catch {
    proposal.notes.push("The connection dropped before the answer finished. Try again, or name a recipe.");
  }
  return proposal;

  async function readLines() {
  for (;;) {
    const { value, done } = await reader.read();
    buffer += value ?? "";
    const lines = buffer.split("\n");
    buffer = done ? "" : (lines.pop() ?? "");
    for (const line of lines) {
      if (!line.trim()) continue;
      const e = JSON.parse(line) as { type: string; text?: string; id?: string; reason?: string; source?: "recipe" | "ai"; missing?: string[] };
      if (e.type === "step" && e.text) onStep(e.text);
      if (e.type === "item" && e.id && PRODUCTS.has(e.id)) proposal.items.push({ id: e.id, reason: e.reason ?? "" });
      if (e.type === "note" && e.text) proposal.notes.push(e.text);
      if (e.type === "done") Object.assign(proposal, { source: e.source ?? "ai", missing: e.missing ?? [] });
    }
    if (done) return;
  }
  }
}

interface Props {
  store: StoreData | null;
  shopper: [number, number] | null;
  onRoute: (marks: Stop[], route: [number, number][]) => void;
}

/** The shopping list tag: ask for a recipe, approve the list, follow the route and pick items. */
export function Shopping({ store, shopper, onRoute }: Props) {
  // On phones the list starts folded so the store stays in view.
  const [open, setOpen] = useState(() => !matchMedia("(max-width: 640px)").matches);
  const [busy, setBusy] = useState(false);
  const [step, setStep] = useState<string | null>(null);
  const [proposal, setProposal] = useState<Proposal | null>(null);
  const [list, setList] = useState<List | null>(null);
  const [previous, setPrevious] = useState<List | null | undefined>(undefined);
  const [voice, setVoice] = useState<"off" | "notice" | "allowed" | "listening">("off");
  const box = useRef<HTMLInputElement>(null);
  const Recognition = useMemo(recognitionClass, []);

  const stops = useMemo(() => (list && store ? plan(list.items.map((i) => i.id), store.slots, shopper ?? [0, 0]) : []), [list, store]); // eslint-disable-line react-hooks/exhaustive-deps
  const next = list && shopper ? nearby(stops, list.picked, shopper) : null;

  useEffect(() => {
    if (!store || !list) return onRoute([], []);
    const left = stops.filter((s) => !list.picked.has(s.id));
    onRoute(left, shopper && left.length ? walkway([shopper, ...left.map((s): [number, number] => [s.x, s.y])], store.shelves) : []);
    // The route is redrawn when the list changes, not as the shopper moves.
  }, [stops, list, store]); // eslint-disable-line react-hooks/exhaustive-deps

  const pick = (id: string, on = true) =>
    setList((l) => {
      if (!l) return l;
      const picked = new Set(l.picked);
      if (on) picked.add(id);
      else picked.delete(id);
      return { ...l, picked };
    });

  useEffect(() => {
    if (!next) return;
    const key = (e: KeyboardEvent) => {
      if ((e.key === "e" || e.key === "E") && !((e.target instanceof HTMLInputElement && e.target.type !== "checkbox") || e.target instanceof HTMLSelectElement)) pick(next.id);
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [next]);

  const ask = async (question: string) => {
    const q = question.trim().slice(0, 200);
    if (!q || busy) return;
    const local = matchList(q);
    if (local) {
      setStep(local.found);
      setProposal({ items: local.items, missing: [], notes: [], source: "recipe" });
      return;
    }
    setBusy(true);
    setStep("Asking the assistant…");
    setProposal(null);
    let answered = false;
    const waking = setTimeout(() => !answered && setStep("Waking the assistant server. This can take up to a minute…"), 4000);
    const p = await askServer(q, (text) => {
      answered = true;
      setStep(text);
    });
    clearTimeout(waking);
    setBusy(false);
    setStep(null);
    setProposal(p);
  };

  const listen = () => {
    if (!Recognition) return;
    const r = new Recognition();
    r.lang = navigator.language || "en-GB";
    r.onresult = (e) => {
      const text = e.results[0]?.[0]?.transcript ?? "";
      if (box.current) box.current.value = text;
      void ask(text);
    };
    r.onend = r.onerror = () => setVoice("allowed");
    setVoice("listening");
    r.start();
  };

  const count = list ? list.items.length : 0;
  const done = list ? list.items.filter((i) => list.picked.has(i.id)).length : 0;

  return (
    <section className="tag shopping" aria-label="Shopping list" data-open={open}>
      <header>
        <h2 className="label">Shopping list</h2>
        <button className="icon-button small" onClick={() => setOpen((o) => !o)} aria-expanded={open} aria-label={open ? "Hide the shopping list" : "Show the shopping list"}>
          {open ? <ChevronUp aria-hidden size={16} /> : <ChevronDown aria-hidden size={16} />}
        </button>
      </header>
      {open && (
        <>
          <form
            className="ask"
            onSubmit={(e) => {
              e.preventDefault();
              void ask(box.current?.value ?? "");
            }}
          >
            <input ref={box} aria-label="Ask for a recipe" placeholder="Ask for a recipe" maxLength={200} autoComplete="off" enterKeyHint="search" />
            {Recognition && (
              <button type="button" className="icon-button" aria-label="Speak" aria-pressed={voice === "listening"} onClick={() => (voice === "off" ? setVoice("notice") : listen())}>
                <Mic aria-hidden size={17} />
              </button>
            )}
          </form>
          {voice === "notice" && (
            <div className="voice-notice">
              <p>Your browser sends speech to its maker to turn it into words. Typing always works.</p>
              <button className="button" onClick={listen}>
                Use the microphone
              </button>{" "}
              <button className="button" onClick={() => setVoice("off")}>
                Not now
              </button>
            </div>
          )}
          {step && (
            <p className="step" aria-live="polite">
              {step}
            </p>
          )}
          {proposal && (
            <div className="proposal">
              {proposal.notes.map((n) => (
                <p key={n} className="note">
                  {n}
                </p>
              ))}
              {proposal.items.length > 0 && (
                <>
                  <ul>
                    {proposal.items.map((i) => (
                      <li key={i.id}>
                        <span>{name(i.id)}</span>
                        <span className="reason">{i.reason}</span>
                      </li>
                    ))}
                  </ul>
                  {proposal.missing.length > 0 && <p className="note">Not sold here: {proposal.missing.join(", ")}.</p>}
                  {proposal.source === "ai" && <p className="note">Suggested by a free AI model; only products this store sells are kept.</p>}
                  <div className="actions">
                    <button
                      className="button primary"
                      onClick={() => {
                        setPrevious(list);
                        setList({ items: proposal.items, picked: new Set() });
                        setProposal(null);
                        setStep(null);
                      }}
                    >
                      <Check aria-hidden size={16} /> Use this list
                    </button>
                    <button className="button" onClick={() => setProposal(null)}>
                      Discard
                    </button>
                  </div>
                </>
              )}
            </div>
          )}
          {list && (
            <div className="current">
              <p className="progress">
                {done} of {count} in the cart
              </p>
              <ol>
                {stops.map((s) => (
                  <li key={s.id}>
                    <label>
                      <input type="checkbox" checked={list.picked.has(s.id)} onChange={(e) => pick(s.id, e.target.checked)} />
                      <span>{name(s.id)}</span>
                      <span className="aisle">Aisle {s.aisle}</span>
                    </label>
                  </li>
                ))}
              </ol>
              {previous !== undefined && (
                <button
                  className="button"
                  onClick={() => {
                    setList(previous);
                    setPrevious(undefined);
                  }}
                >
                  <Undo2 aria-hidden size={16} /> Undo
                </button>
              )}
            </div>
          )}
        </>
      )}
      {next && (
        <button className="button primary pick" onClick={() => pick(next.id)}>
          Pick {name(next.id)} <kbd aria-hidden>E</kbd>
        </button>
      )}
    </section>
  );
}
