import catalog from "../../../catalog/store.json";

export interface ListItem {
  id: string;
  reason: string;
}

export const PRODUCTS = new Map(catalog.products.map((p) => [p.id, p]));

const words = (text: string) => " " + (text.toLowerCase().match(/[a-z]+/g) ?? []).join(" ") + " ";

/**
 * A known recipe, or the products named in a question, matched without AI. The API repeats this check,
 * so a question gives the same list whether or not the server is awake.
 */
export function matchList(question: string): { found: string; items: ListItem[] } | null {
  const text = words(question);
  let best: { length: number; recipe: (typeof catalog.recipes)[number] } | null = null;
  for (const recipe of catalog.recipes) {
    for (const alias of recipe.aliases) {
      const a = words(alias);
      if (text.includes(a) && (!best || a.length > best.length)) best = { length: a.length, recipe };
    }
  }
  if (best) {
    const name = best.recipe.name.toLowerCase();
    return { found: `Found the recipe for ${name}`, items: best.recipe.items.map((id) => ({ id, reason: `For ${name}` })) };
  }
  let found: { name: string; id: string }[] = [];
  for (const p of catalog.products) {
    const n = words(p.name).trim();
    const hits = [n, n.replace(/s$/, ""), n + "s"].filter((v) => text.includes(` ${v} `));
    if (hits.length) found.push({ name: hits.reduce((a, b) => (b.length > a.length ? b : a)), id: p.id });
  }
  // "oat milk" names oat milk, not milk as well.
  found = found.filter((f) => !found.some((g) => g.name !== f.name && ` ${g.name} `.includes(` ${f.name} `)));
  if (!found.length) return null;
  return { found: `Found ${found.length} products you named`, items: found.map((f) => ({ id: f.id, reason: "You asked for it" })) };
}
