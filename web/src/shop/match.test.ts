import { describe, expect, it } from "vitest";
import { matchList } from "./match";

describe("matching without AI", () => {
  it("finds a known recipe", () => {
    const m = matchList("What do I need for a vegetable curry?");
    expect(m?.items.map((i) => i.id)).toEqual(["onions", "garlic", "fresh-ginger", "potatoes", "carrots", "spinach", "chickpeas", "coconut-milk", "curry-powder", "basmati-rice"]);
  });

  it("finds named products, preferring the longer name", () => {
    expect(matchList("I need milk, eggs and some bananas")?.items.map((i) => i.id).sort()).toEqual(["bananas", "eggs", "milk"]);
    expect(matchList("a carton of oat milk")?.items.map((i) => i.id)).toEqual(["oat-milk"]);
  });

  it("returns null when nothing is known", () => {
    expect(matchList("something for a picnic")).toBeNull();
  });
});
