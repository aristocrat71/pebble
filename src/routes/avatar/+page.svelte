<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import Typed from "$lib/Typed.svelte";
  import Stone, { type Look } from "$lib/Stone.svelte";
  import "$lib/fira.css";

  const GRADIENTS: Record<string, string[]> = {
    ocean: ["#3B6BFF", "#7CF5C9", "#19E3FF"],
    lime: ["#19E3FF", "#F2E838", "#7BE037"],
    candy: ["#FF8AD8", "#FFF27A", "#8AD1FF"],
  };
  const SLEEP_AFTER_MS = 60000;

  let current = $state("idle");
  let gradient = $state("ocean");
  let asleep = $state(false);
  let media = $state(false);
  let hover = $state(false);
  let question = $state("");
  let note = $state("");
  let noteTimer: ReturnType<typeof setTimeout> | undefined;
  let sleepTimer: ReturnType<typeof setTimeout> | undefined;
  let choices: string[] = $state([]);
  let choiceTimer: ReturnType<typeof setTimeout> | undefined;
  let stone: HTMLElement | undefined = $state();
  let noteBox: HTMLElement | undefined = $state();

  let colours = $derived(
    (GRADIENTS[gradient] ?? GRADIENTS.ocean).map((c, i) => `--c${i + 1}: ${c}`).join("; "),
  );
  // Working has no look of its own, and done is idle again.
  let look: Look = $derived(
    current === "listening" || current === "working"
      ? "listening"
      : current === "asking"
        ? "asking"
        : asleep
          ? "asleep"
          : "idle",
  );
  let lines = $derived(
    current === "asking"
      ? [`${question} \\ yes, Esc no`]
      : choices.length
        ? ["Which tab? Say a number or a name.", ...choices.map((t, i) => `${i + 1}. ${t}`)]
        : note
          ? [note]
          : [],
  );

  function wake() {
    asleep = false;
    clearTimeout(sleepTimer);
    sleepTimer = setTimeout(() => (asleep = true), SLEEP_AFTER_MS);
  }

  // The core forgets the list after the same 30 s.
  function showChoices(titles: string[]) {
    choices = titles;
    clearTimeout(choiceTimer);
    if (titles.length) choiceTimer = setTimeout(() => (choices = []), 30000);
  }

  function showNote(text: string) {
    note = text;
    clearTimeout(noteTimer);
    noteTimer = setTimeout(() => (note = ""), 5000);
  }

  // The window ignores the pointer, so Pebble compares the pointer with this box itself.
  function sendBox() {
    const boxes = [stone, noteBox].flatMap((el) => (el ? [el.getBoundingClientRect()] : []));
    if (!boxes.length) return;
    const left = Math.min(...boxes.map((b) => b.left));
    const top = Math.min(...boxes.map((b) => b.top));
    const right = Math.max(...boxes.map((b) => b.right));
    const bottom = Math.max(...boxes.map((b) => b.bottom));
    invoke("avatar_box", { rect: { x: left, y: top, width: right - left, height: bottom - top } });
  }

  $effect(() => {
    const watched = [stone, noteBox].filter((el): el is HTMLElement => !!el);
    const observer = new ResizeObserver(sendBox);
    watched.forEach((el) => observer.observe(el));
    sendBox();
    return () => observer.disconnect();
  });

  onMount(() => {
    wake();
    invoke<string>("current_state").then((s) => (current = s));
    invoke<string>("avatar_gradient").then((g) => (gradient = g));
    const on = <T,>(name: string, handle: (value: T) => void) =>
      listen<T>(name, (e) => {
        wake();
        handle(e.payload);
      });
    const stops = [
      on<string>("state", (s) => (current = s)),
      on<string>("gradient", (g) => (gradient = g)),
      on<string>("question", (q) => (question = q)),
      on<string>("note", showNote),
      on<string[]>("choices", showChoices),
      on("activity", () => {}),
      // Sound and hover are not activity: music alone must not keep the stone awake.
      listen<boolean>("media", (e) => (media = e.payload)),
      listen<boolean>("hover", (e) => (hover = e.payload)),
    ];
    return () => {
      clearTimeout(sleepTimer);
      stops.forEach((s) => s.then((f) => f()));
    };
  });
</script>

<div class="spot" class:faded={hover} style={colours}>
  <div class="stone-room" bind:this={stone}>
    <Stone {look} {media} />
  </div>
  {#if lines.length}
    <div class="note" class:multi={lines.length > 1} bind:this={noteBox}>
      <Typed {lines} />
    </div>
  {/if}
</div>

<style>
  :global(html, body) {
    margin: 0;
    background: transparent;
    overflow: hidden;
  }
  /* 24 px above the stone matches ROOM_ABOVE in windows.rs. */
  .spot {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding-top: 24px;
    transition: opacity 180ms ease;
  }
  .spot.faded {
    opacity: 0.1;
  }
  .stone-room {
    margin-bottom: 14px;
  }
  .note {
    max-width: 600px;
    padding: 7px 16px;
    background: #fff;
    border: 1.5px solid rgba(14, 11, 31, 0.16);
    border-radius: 999px;
    box-shadow: 0 4px 12px rgba(14, 11, 31, 0.16);
    font: 500 13px/18px "Fira Sans", system-ui, sans-serif;
    color: #0e0b1f;
  }
  .note.multi {
    border-radius: 16px;
    padding: 9px 16px;
  }
  @media (prefers-reduced-motion: reduce) {
    .spot {
      transition: none;
    }
  }
</style>
