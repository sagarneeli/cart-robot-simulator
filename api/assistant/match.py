"""Matches a question to a known recipe or to products named in it, without AI."""

import re


def words(text: str) -> str:
    """Lowercase words joined by single spaces, padded so whole-word checks are a substring test."""
    return " " + " ".join(re.findall(r"[a-z]+", text.lower())) + " "


def _names(product: dict) -> set[str]:
    name = words(product["name"]).strip()
    return {name, name.removesuffix("s"), name + "s"}


def match(catalog: dict, question: str) -> tuple[str, list[tuple[str, str]]] | None:
    """(what was found, [(product id, reason)]) for a recipe or named products, or None."""
    text = words(question)
    best = None
    for recipe in catalog["recipes"]:
        for alias in recipe["aliases"]:
            a = words(alias)
            if a in text and (best is None or len(a) > best[0]):
                best = (len(a), recipe)
    if best:
        r = best[1]
        return f"Found the recipe for {r['name'].lower()}", [(i, f"For {r['name'].lower()}") for i in r["items"]]
    found: list[tuple[str, str]] = []
    for p in catalog["products"]:
        hits = [n for n in _names(p) if f" {n} " in text]
        if hits:
            found.append((max(hits, key=len), p["id"]))
    # "oat milk" names oat milk, not milk as well.
    found = [(n, i) for n, i in found if not any(n != m and f" {n} " in f" {m} " for m, _ in found)]
    if found:
        return f"Found {len(found)} products you named", [(i, "You asked for it") for _, i in found]
    return None
