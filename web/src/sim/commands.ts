/** What the cart can be told, with the words that point to each. */
export const COMMANDS = [
  { name: "follow", label: "follow me", words: ["follow", "come", "continue", "resume", "go"] },
  { name: "wait", label: "wait", words: ["wait", "stop", "hold", "halt", "here", "pause"] },
  { name: "closer", label: "stay closer", words: ["closer", "close", "near", "nearer"] },
  { name: "back", label: "stay back", words: ["back", "away", "space", "farther", "further", "distance"] },
  { name: "left", label: "keep left", words: ["left"] },
  { name: "right", label: "keep right", words: ["right"] },
] as const;

export type CommandName = (typeof COMMANDS)[number]["name"];

/** The command whose words appear most in `text`, or null when none do. Earlier commands win ties. */
export function matchCommand(text: string): { name: CommandName; label: string } | null {
  // ponytail: keyword overlap, not a language model; enough for six commands.
  const words = text.toLowerCase().match(/[a-z]+/g) ?? [];
  let best: (typeof COMMANDS)[number] | null = null;
  let most = 0;
  for (const c of COMMANDS) {
    const hits = words.filter((w) => (c.words as readonly string[]).includes(w)).length;
    if (hits > most) [best, most] = [c, hits];
  }
  return best && { name: best.name, label: best.label };
}
