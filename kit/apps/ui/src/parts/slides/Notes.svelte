<!--
  The speaker's notes of the slide shown, in a plain field under the canvas. What is
  typed is sent after a short pause, and when the keyboard leaves (`SetNotes`). A
  formula and a citation are shown as they are written, `$x^2$` and `[@key]`, and are made by
  writing them so; a style is not shown, and is kept (see `slides/text.ts`).

  Misspelled words are underlined in red: the text is drawn again, in the same place and the
  same letters, behind the field (which is see-through), with a wavy line under the words the
  session reported. The word the caret is in is left alone. A right click on such a word opens
  the menu of suggestions (`oncontext`).
-->
<script lang="ts">
  import type { OpenPresentation } from "../../slides/open.svelte";
  import { findSlide } from "../../slides/model";
  import { notesWords, segments } from "../../slides/spelling";
  import { notesEdited, notesShown, placeInField } from "../../slides/text";
  import type { SlideSite } from "../../wire/SlideSite";
  import type { SlideSpan } from "../../wire/SlideSpan";
  import { say } from "../../words/words";

  interface Props {
    presentation: OpenPresentation;
    /** Opens the menu of a misspelled word at a point of the window. */
    oncontext?: (x: number, y: number, site: SlideSite, offset: number) => void;
    /** The find of the search bar the person is at, when it is in the notes of a slide; `null` for none. */
    found?: SlideSpan | null;
  }
  let { presentation, oncontext, found = null }: Props = $props();

  /** How long after the last key the notes are sent, in milliseconds. */
  const PAUSE = 500;

  const slide = $derived(findSlide(presentation.model, presentation.slide));
  const plain = $derived(slide ? notesShown(slide.notes) : "");

  let field: HTMLTextAreaElement | undefined = $state();
  let mirror: HTMLDivElement | undefined = $state();
  /** What the field holds now, and where its caret is (an index in it). */
  let value = $state("");
  let caret = $state<number | null>(null);

  /** The misspelled words of the notes, as the session last reported; none while the field holds what was not sent. */
  const wrong = $derived(
    presentation.spell.on && value === plain && slide
      ? notesWords(presentation.spell.words.get(slide.id)).map(({ start, end }) => ({
          start: placeInField(slide.notes, start),
          end: placeInField(slide.notes, end),
          place: start,
        }))
      : [],
  );
  const pieces = $derived(segments(value, wrong, caret));

  /** Whether a find is in the notes shown. */
  const isHere = (find: SlideSpan) => find.slide === slide?.id && find.site.type === "Notes";
  /** The place of the find the person is at; `null` when it is not in these notes. */
  const current = $derived(found && isHere(found) ? found.start : null);
  /** The notes cut where each find of the search bar starts and ends; nothing when there is none in them. */
  const marked = $derived.by(() => {
    // The one the person is at is known before the others are asked.
    const finds = [...(found ? [found] : []), ...presentation.found.finds.filter((find) => find.start !== found?.start || !isHere(find))].filter(isHere);
    if (!slide || finds.length === 0 || value !== plain) return [];
    const { notes } = slide;
    return segments(value, finds.map(({ start, end }) => ({ start: placeInField(notes, start), end: placeInField(notes, end), place: start })), null);
  });
  let finds: HTMLDivElement | undefined = $state();
  // The find comes into sight when the notes are longer than the field.
  $effect(() => {
    if (marked.length === 0 || !field) return;
    const mark = finds?.querySelector<HTMLElement>("mark.current");
    if (mark) field.scrollTop = Math.max(0, mark.offsetTop - field.clientHeight / 2);
    scrolled();
  });

  /** Keeps what is drawn behind the field where its text is. */
  function scrolled(): void {
    for (const layer of [mirror, finds]) if (layer && field) layer.scrollTop = field.scrollTop;
  }

  /** Notes the field's text and caret after a key, a click or a change of slide. */
  function look(): void {
    if (!field) return;
    value = field.value;
    caret = field.selectionStart === field.selectionEnd ? field.selectionStart : null;
  }

  /**
   * Right click: on a misspelled word, the menu of suggestions; elsewhere the browser's own.
   * Which word is found from where the words are drawn (the field does not say what is under
   * the mouse, and the right button does not always move its caret).
   */
  function context(event: MouseEvent): void {
    if (!slide || !oncontext || !mirror) return;
    const words = Array.from(mirror.querySelectorAll<HTMLElement>("[data-place]"));
    const hit = words.find((word) =>
      Array.from(word.getClientRects()).some(
        (box) => box.left <= event.clientX && event.clientX <= box.right && box.top <= event.clientY && event.clientY <= box.bottom,
      ),
    );
    if (!hit) return;
    event.preventDefault();
    oncontext(event.clientX, event.clientY, { type: "Notes", value: { slide: slide.id } }, Number(hit.dataset.place));
  }
  let waiting: ReturnType<typeof setTimeout> | undefined;
  /** The slide the notes typed belong to: they are sent to it even if another is shown meanwhile. */
  let typedFor: number | null = null;
  /**
   * How many times the presentation had been asked for when the notes typed were sent: one that was asked for
   * by then may not have them. `Infinity` while they wait to be sent.
   */
  let sentAt = 0;
  /** Which reading of the file the field shows the notes of. */
  let read = 0;

  /** Sends the notes typed, if some were typed since they were last sent. */
  function send(): void {
    if (waiting === undefined || !field || typedFor === null) return;
    clearTimeout(waiting);
    waiting = undefined;
    const container = { type: "Slide" as const, value: typedFor };
    // The notes go to the slide they were typed for: it is shown (nothing chosen on it) first.
    if (presentation.slide !== typedFor) presentation.select({ type: "Elements", value: { container, elements: [] } });
    const before = findSlide(presentation.model, typedFor)?.notes ?? [];
    sentAt = Infinity;
    presentation.run({ type: "SetNotes", value: notesEdited(before, field.value) }, (asks) => (sentAt = asks));
    presentation.unsent.noted();
  }

  /**
   * Has the field show the notes of the slide, unless the person is typing in it, or the presentation held is
   * from before what was typed in it. When someone else's version was read, the notes typed next are about that
   * one, and the field shows it under the caret too.
   */
  function show(): void {
    const isOthers = presentation.readings !== read;
    if (isOthers && presentation.isArriving) return look();
    const awaited = slide?.id === typedFor && (waiting !== undefined || presentation.modelAsk <= sentAt);
    if (field && !awaited && (isOthers || document.activeElement !== field)) {
      if (field.value !== plain) field.value = plain;
      read = presentation.readings;
    }
    look();
  }

  // A save asked while the notes wait for a pause takes them as they are.
  $effect(() => presentation.unsent.hold(send, () => waiting !== undefined));

  // Each time the presentation comes, and not only when its notes are others: when a version is restored right
  // after notes were typed, the window may never hear of those, and the field would keep them.
  $effect(() => {
    void presentation.modelAsk;
    void plain;
    void slide;
    show();
  });
</script>

<section class="notes" aria-label={say("notes.title")}>
  <div class="wrap">
    <div class="mirror" bind:this={mirror} aria-hidden="true">{#each pieces as piece}{#if piece.wrong}<span class="wrong" data-squiggle data-place={piece.place}>{piece.text}</span>{:else}{piece.text}{/if}{/each}</div>
    {#if marked.length > 0}
      <div class="mirror" bind:this={finds} aria-hidden="true">{#each marked as piece}{#if piece.wrong}<mark data-found class:current={piece.place === current}>{piece.text}</mark>{:else}{piece.text}{/if}{/each}</div>
    {/if}
    <textarea
      bind:this={field}
      data-notes
      placeholder={say("notes.hint")}
      disabled={!slide}
      readonly={presentation.isArriving}
      spellcheck="false"
      oninput={() => {
        typedFor = presentation.slide;
        // Known at once, so that "Save" is offered before the notes are sent.
        presentation.modified = true;
        look();
        clearTimeout(waiting);
        waiting = setTimeout(send, PAUSE);
        presentation.unsent.noted();
      }}
      onkeyup={look}
      onclick={look}
      onfocus={look}
      oncontextmenu={context}
      onscroll={scrolled}
      onblur={() => {
        send();
        show();
      }}
    ></textarea>
  </div>
</section>

<style>
  .notes {
    height: 100%;
    display: flex;
    background: var(--panel);
  }
  .wrap {
    position: relative;
    flex: 1;
    background: var(--field);
  }
  /* The mirror and the field must lay out their text alike: same box, same font. */
  textarea,
  .mirror {
    position: absolute;
    inset: 0;
    box-sizing: border-box;
    margin: 0;
    padding: 8px 12px;
    border: 0;
    font: inherit;
    line-height: inherit;
    white-space: pre-wrap;
    overflow-wrap: break-word;
    scrollbar-gutter: stable;
  }
  textarea {
    width: 100%;
    height: 100%;
    resize: none;
    background: transparent;
    color: var(--ink);
    outline: none;
    overflow: auto;
  }
  .mirror {
    color: transparent;
    overflow: hidden;
    pointer-events: none;
  }
  mark {
    color: transparent;
    background: color-mix(in srgb, var(--warning) 30%, transparent);
  }
  mark.current {
    background: var(--accent-soft);
    outline: 1px solid var(--accent);
  }
  .wrong {
    text-decoration: underline wavy var(--error);
    text-decoration-thickness: 1px;
  }
</style>
