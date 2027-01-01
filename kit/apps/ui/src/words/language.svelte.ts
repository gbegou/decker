// The language of the interface: which there are, which one is shown, and the person's choice.
//
// English is in the code (en.ts). Every other language is a file of `languages/`, found by its name: adding
// `de.po` there adds German, with nothing else to write. A window loads only the one it shows.
//
// The choice is kept in the settings file of decker, for every program, and in the storage of the web view, which
// can be read before anything is drawn. Without a choice it is the language of the system. It has nothing to do
// with the language of a document, which decides its hyphens and the word "Figure".

import type { Backend } from "../backend/backend";
import { libraryOptions } from "../library/open.svelte";
import { Catalog } from "./catalog";

/** Where the web view keeps the choice. */
const KEPT = "decker.language";
/** Where it keeps the language that new documents start in. */
const KEPT_NEW = "decker.newLanguage";
/** The language of the table in the code. */
const ENGLISH = "en";

const files = import.meta.glob<string>("./languages/*.po", { query: "?raw", import: "default" });
const fileOf = (language: string): string => `./languages/${language}.po`;

/** The languages the interface has, by their tags. */
export const languages: string[] = [ENGLISH, ...Object.keys(files).map((path) => path.replace(/^.*\/|\.po$/g, ""))].sort();

const now = $state<{ catalog: Catalog | null; choice: string | null; forNew: string | null }>({ catalog: null, choice: null, forNew: null });
/** The program behind this window, which keeps the choice for the others. */
let keeper: Backend | null = null;
/** The number of the last change: one that loads slowly does not undo a newer one. */
let asked = 0;

/** The translations shown; `null` in English. What reads it is drawn again when the language changes. */
export const catalog = (): Catalog | null => now.catalog;
/** What the person chose; `null` for the language of the system. */
export const chosenLanguage = (): string | null => now.choice;
/** The language that new documents start in, by its tag (`en-GB`); `null` for that of the interface. */
export const newLanguage = (): string | null => now.forNew;
/** The language shown. */
export const shownLanguage = (): string => now.catalog?.language ?? ENGLISH;

/** The name of a language in itself: "français". */
export const languageName = (tag: string): string => new Intl.DisplayNames([tag], { type: "language" }).of(tag) ?? tag;

/** The first language of the person's system that the interface has: "fr" for "fr-CA". English for none. */
export function systemLanguage(wanted: readonly string[] = navigator.languages): string {
  for (const tag of wanted) {
    const parts = tag.toLowerCase().split("-");
    for (let length = parts.length; length > 0; length--) {
      const found = languages.find((one) => one.toLowerCase() === parts.slice(0, length).join("-"));
      if (found) return found;
    }
  }
  return ENGLISH;
}

/** The way the system writes dates, when it is in the language shown; else that of the language. */
export const dateLocale = (): string | undefined =>
  navigator.language.split("-")[0] === shownLanguage().split("-")[0] ? undefined : shownLanguage();

/** Where English and French are written in ways of their own, that decker can spell. */
const OWN_REGIONS: Record<string, string[]> = { en: ["US", "GB", "CA", "AU"], fr: ["CA", "CH", "BE"] };

/** The locale of a new document: the language chosen for them, or that of the interface. */
export const localeOfNew = (chosen = newLanguage()): string => (chosen?.includes("-") ? chosen : localeFor(chosen ?? shownLanguage()));

/**
 * The locale a new document takes its language and its paper from: this language, as the person's system has it
 * ("fr-CA"). For a language the system does not have, the region of the system is kept when it has a way of its own.
 */
export function localeFor(shown: string, system: readonly string[] = typeof navigator === "undefined" ? [] : navigator.languages): string {
  const [own = ENGLISH] = shown.split("-");
  const same = system.find((tag) => tag.split("-")[0] === own);
  if (same || shown !== own) return same ?? shown;
  const region = system[0]?.split("-").find((part, rank) => rank > 0 && /^[A-Z]{2}$/.test(part));
  if (region && OWN_REGIONS[own]?.includes(region)) return `${own}-${region}`;
  // English with no region is American, on American paper: not for someone whose system is in another language.
  return own === ENGLISH && region ? "en-GB" : own;
}

async function show(choice: string | null): Promise<void> {
  const turn = ++asked;
  const language = choice !== null && languages.includes(choice) ? choice : systemLanguage();
  const load = files[fileOf(language)];
  // A file that cannot be loaded leaves the interface in English: it can be used, and the choice is not lost.
  const file = load ? await load().catch(() => null) : null;
  if (turn !== asked) return;
  now.catalog = file === null ? null : new Catalog(language, file);
  now.choice = choice;
  document.documentElement.lang = shownLanguage();
  tellKeeper();
}

/** Tells the program which language this window shows: some messages are in the pages, which it makes. */
function tellKeeper(): void {
  keeper?.call({ type: "Speak", value: { language: shownLanguage() } }).catch(() => undefined);
}

/** Shows the interface in the language this program had last. Awaited before anything is drawn. */
export async function startLanguage(): Promise<void> {
  // Another window of this program changed it.
  window.addEventListener("storage", (event) => event.key === KEPT && void show(event.newValue || null));
  now.forNew = localStorage.getItem(KEPT_NEW) || null;
  window.addEventListener("storage", (event) => event.key === KEPT_NEW && (now.forNew = event.newValue || null));
  await show(localStorage.getItem(KEPT) || null);
}

/** Takes the choice made in another program of decker, if there was one. */
export async function followLanguage(backend: Backend): Promise<void> {
  keeper = backend;
  tellKeeper();
  const turn = asked;
  try {
    const before = now.forNew;
    const { language, new_language } = await libraryOptions(backend);
    if (before === now.forNew) keepNew(new_language);
    // A choice made while the answer was on its way is the newest one.
    if (turn !== asked || language === now.choice) return;
    keep(language);
    await show(language);
  } catch {
    // The settings cannot be read: this program keeps what it knows.
  }
}

/** Chooses a language for every program of decker; `null` for that of the system. */
export async function chooseLanguage(choice: string | null): Promise<void> {
  keep(choice);
  await show(choice);
  if (keeper) await libraryOptions(keeper, { type: "SetLanguage", value: { language: choice } }).catch(() => undefined);
}

/** Chooses the language that new documents start in, for every program of decker; `null` for that of the interface. */
export async function chooseNewLanguage(choice: string | null): Promise<void> {
  keepNew(choice);
  if (keeper) await libraryOptions(keeper, { type: "SetNewLanguage", value: { language: choice } }).catch(() => undefined);
}

function keepNew(choice: string | null): void {
  now.forNew = choice;
  localStorage.setItem(KEPT_NEW, choice ?? "");
}

const keep = (choice: string | null): void => localStorage.setItem(KEPT, choice ?? "");
