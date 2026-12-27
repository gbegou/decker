<!--
  What of a picture shows: the shape it is cut to (a rectangle, rounded corners, an ellipse, the outline a PowerPoint file gave it)
  and how much is cut off each edge, in percent. The rest of the picture stays where it is.
-->
<script lang="ts">
  import { keptFields } from "../../document/kept.svelte";
  import { decimalOf } from "../../document/fields";
  import { cutTo, EDGES, percentOf, type Edge } from "../../slides/crop";
  import type { Crop } from "../../wire/Crop";
  import type { Mask } from "../../wire/Mask";
  import type { PictureBox } from "../../wire/PictureBox";
  import type { Size } from "../../wire/Size";
  import type { SlideCommand } from "../../wire/SlideCommand";
  import { say } from "../../words/words";

  interface Props {
    box: PictureBox;
    /** Asks for the natural size of a picture. */
    measure: (source: string) => Promise<Size | null>;
    /** Runs a command on the picture. */
    run: (command: SlideCommand) => void;
  }
  let { box, measure, run }: Props = $props();
  const kept = keptFields();

  /** The radius rounded corners start with, as a share of the shorter side. */
  const RADIUS = 0.1;

  /** The size of the picture, once it is known: the cuts have no fields before. */
  let natural = $state.raw<Size | null>(null);
  const source = $derived(box.picture.source);
  $effect(() => {
    const asked = source;
    void measure(asked).then((size) => {
      if (asked === source) natural = size;
    });
  });

  const crop = $derived(box.picture.crop);

  /** Sends the picture cut to a shape. */
  function maskTo(mask: Mask): void {
    run({ type: "ChangeFields", value: { of: { type: "Content" }, changes: [{ path: ["value", "mask"], value: mask }] } });
  }

  /** The mask a choice of the list stands for. */
  function maskOf(type: string): Mask {
    if (type === "Rounded") return { type: "Rounded", value: RADIUS };
    return type === "Ellipse" ? { type: "Ellipse" } : { type: "Rectangle" };
  }

  /** Sends what is cut off now. */
  function crops(to: Crop): void {
    if (natural) run({ type: "CropPicture", value: { crop: to, natural } });
  }

  /** Cuts an edge as typed; what is no number, or is too much, puts the field back. */
  function typed(edge: Edge, text: string, field: { value: string }): boolean {
    const percent = decimalOf(text, { min: 0 });
    if (natural && typeof percent === "number") crops(cutTo(crop, edge, percent, natural));
    if (natural) field.value = String(percentOf(box.picture.crop, edge, natural));
    return false;
  }
</script>

<section aria-label={say("cut.title")}>
  <h3>{say("cut.title")}</h3>
  <label>
    <span>{say("cut.shape")}</span>
    <select data-cut-shape value={box.mask.type} onchange={(event) => {
        if (event.currentTarget.value !== "Path") maskTo(maskOf(event.currentTarget.value));
      }}>
      <option value="Rectangle">{say("cut.Rectangle")}</option>
      <option value="Rounded">{say("cut.Rounded")}</option>
      <option value="Ellipse">{say("cut.Ellipse")}</option>
      {#if box.mask.type === "Path"}<option value="Path">{say("cut.Path")}</option>{/if}
    </select>
  </label>
  {#if box.mask.type === "Rounded"}
    <label>
      <span>{say("cut.radius")}</span>
      <input
        type="number"
        min="0"
        max="50"
        step="any"
        data-cut-radius
        {@attach kept(
          () => (box.mask.type === "Rounded" ? Math.round(box.mask.value * 1000) / 10 : ""),
          (text) => {
            const radius = decimalOf(text, { min: 0, max: 50 });
            if (typeof radius !== "number") return false;
            maskTo({ type: "Rounded", value: radius / 100 });
          },
        )}
      />
    </label>
  {/if}
  {#if natural}
    <div class="edges">
      {#each EDGES as edge (edge)}
        <label>
          <span>{say(`cut.${edge}`)}</span>
          <input
            type="number"
            min="0"
            max="95"
            step="any"
            data-cut={edge}
            {@attach kept(() => (natural ? percentOf(crop, edge, natural) : ""), (text, _, field) => typed(edge, text, field))}
          />
        </label>
      {/each}
    </div>
    {#if crop}
      <button type="button" data-cut-none onclick={() => crops({ left: 0, bottom: 0, right: 0, top: 0 })}>{say("cut.none")}</button>
    {/if}
  {/if}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  label span {
    color: var(--ink-soft);
    font-size: var(--text-small);
  }
  .edges {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .edges input {
    width: 100%;
    box-sizing: border-box;
  }
  button {
    align-self: start;
  }
</style>
