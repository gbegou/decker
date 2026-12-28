// The way Tab goes through a panel, a form or a bar: from field to field, and to what removes or
// closes something only once its fields are behind. Space and Enter press a button: words typed
// after one Tab too few must not take away what they were typed about.

/** Notes where the keyboard is: a field, a button that takes something away, another thing, or outside. */
const HERE = (region) => {
  const at = document.activeElement;
  if (!region.contains(at) || at === region) return null;
  const seen = (globalThis.deckerTabbed ??= new Map());
  if (seen.has(at)) return "again";
  seen.set(at, seen.size);
  const groups = (globalThis.deckerGroups ??= new Map());
  const around = at.closest("[role=group], fieldset, details, form, section");
  const group = around && region.contains(around) ? around : region;
  if (!groups.has(group)) groups.set(group, groups.size);
  const name = at.getAttribute("aria-label") || at.closest("label")?.innerText || at.innerText || at.placeholder || at.tagName;
  const written = at.matches("textarea, select, input:not([type=checkbox], [type=radio], [type=color], [type=range]), [contenteditable=true]");
  const removes = at.matches("button") && (at.dataset.removes !== undefined || /^(Remove|Delete|Close)\b/.test(name));
  return { name: name.trim().split("\n")[0], kind: written ? "field" : removes ? "removes" : "other", group: groups.get(group) };
};

/** All that Tab goes through in a region, from its first field. */
export async function tabbed(page, region) {
  await region.evaluate(() => {
    delete globalThis.deckerTabbed;
    delete globalThis.deckerGroups;
  });
  await region.locator("input:visible, textarea:visible, select:visible").first().focus();
  const all = [];
  for (let press = 0; press < 150; press += 1) {
    const here = await region.evaluate(HERE);
    if (here === null || here === "again") return all;
    all.push(here);
    await page.keyboard.press("Tab");
  }
  throw new Error("Tab does not leave the region");
}

/** The buttons that remove or close something with a field after them in the same group, as sentences. */
export function between(all) {
  return all.flatMap((one, at) => {
    if (one.kind !== "removes" || !all.slice(0, at).some((other) => other.kind === "field" && other.group === one.group)) return [];
    const next = all.slice(at + 1).find((other) => other.kind === "field" && other.group === one.group);
    return next ? [`"${one.name}" comes before "${next.name}"`] : [];
  });
}
