<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import Typed from "$lib/Typed.svelte";
  import "$lib/fira.css";

  const GRADIENTS: Record<string, string[]> = {
    ocean: ["#3B6BFF", "#7CF5C9", "#19E3FF"],
    lime: ["#19E3FF", "#F2E838", "#7BE037"],
    candy: ["#FF8AD8", "#FFF27A", "#8AD1FF"],
  };
  // Working has no look of its own, and done is idle again.
  const LOOK: Record<string, string> = {
    idle: "idle",
    listening: "listening",
    working: "listening",
    asking: "asking",
    done: "idle",
  };

  let current = $state("idle");
  let gradient = $state("ocean");
  let question = $state("");
  let note = $state("");
  let noteTimer: ReturnType<typeof setTimeout> | undefined;
  let choices: string[] = $state([]);
  let choiceTimer: ReturnType<typeof setTimeout> | undefined;

  let colours = $derived(
    (GRADIENTS[gradient] ?? GRADIENTS.ocean).map((c, i) => `--c${i + 1}: ${c}`).join("; "),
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

  onMount(() => {
    invoke<string>("current_state").then((s) => (current = s));
    invoke<string>("avatar_gradient").then((g) => (gradient = g));
    const stops = [
      listen<string>("state", (e) => (current = e.payload)),
      listen<string>("gradient", (e) => (gradient = e.payload)),
      listen<string>("question", (e) => (question = e.payload)),
      listen<string>("note", (e) => showNote(e.payload)),
      listen<string[]>("choices", (e) => showChoices(e.payload)),
    ];
    return () => stops.forEach((s) => s.then((f) => f()));
  });
</script>

<div class="row" style={colours}>
  <div class="stone {LOOK[current] ?? 'idle'}" title={current}>
    <i class="ground"></i>
    <div class="body"><div class="paint"></div></div>
  </div>
  {#if lines.length}
    <div class="note" class:multi={lines.length > 1}>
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
  .row {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 5px 0 0 4px;
  }

  .stone {
    flex: none;
    position: relative;
    width: 56px;
    height: 47px;
    margin-bottom: 8px;
  }
  .body {
    position: absolute;
    inset: 0;
    overflow: hidden;
    border-radius: 58% 42% 46% 54% / 54% 50% 50% 46%;
    border: 1.5px solid rgba(14, 11, 31, 0.16);
    background: #f2ede2;
    transform-origin: 50% 100%;
    animation: jelly 4.6s ease-in-out infinite;
  }
  .paint {
    position: absolute;
  }
  .body::after {
    content: "";
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background:
      radial-gradient(circle at 30% 24%, rgba(255, 255, 255, 0.6) 0, rgba(255, 255, 255, 0) 30%),
      radial-gradient(circle at 34% 28%, transparent 45%, rgba(14, 11, 31, 0.55) 100%);
    box-shadow:
      inset -3px -4px 7px rgba(14, 11, 31, 0.36),
      inset 2px 3px 4px rgba(255, 255, 255, 0.4);
  }
  .ground {
    position: absolute;
    left: 10%;
    right: 6%;
    bottom: -16%;
    height: 24%;
    border-radius: 50%;
    filter: blur(2px);
    background: radial-gradient(closest-side, rgba(14, 11, 31, 0.5), rgba(14, 11, 31, 0));
    animation: shade 4.6s ease-in-out infinite;
  }

  .idle .paint {
    inset: -28%;
    background:
      radial-gradient(circle at 30% 34%, var(--c1) 0 16%, transparent 44%),
      radial-gradient(circle at 70% 66%, var(--c3) 0 18%, transparent 48%),
      radial-gradient(circle at 62% 26%, var(--c2) 0 10%, transparent 30%),
      #f2ede2;
    animation: drift 7s ease-in-out infinite;
  }
  /* The bands repeat twice and move by half, so the loop has no seam. */
  .listening .paint {
    inset: -10% -10% -210% -10%;
    background: linear-gradient(
      180deg,
      var(--c1),
      var(--c2),
      var(--c3),
      var(--c1),
      var(--c2),
      var(--c3),
      var(--c1)
    );
    animation: flow 4s linear infinite;
  }
  .asking .paint {
    inset: -10% -40%;
    background: linear-gradient(100deg, var(--c1) 0 43%, var(--c2) 45% 55%, var(--c3) 57% 100%);
    animation: sway 1.8s ease-in-out infinite;
  }

  @keyframes jelly {
    0%,
    100% {
      transform: translateY(0) scale(1, 1);
    }
    30% {
      transform: translateY(-2px) scale(0.97, 1.04);
    }
    55% {
      transform: translateY(0) scale(1.05, 0.95);
    }
    78% {
      transform: scale(0.985, 1.02);
    }
  }
  @keyframes shade {
    50% {
      transform: scaleX(0.9);
      opacity: 0.7;
    }
  }
  @keyframes drift {
    0%,
    100% {
      transform: rotate(-16deg) scale(1.05);
    }
    50% {
      transform: rotate(16deg) scale(1.16);
    }
  }
  @keyframes flow {
    to {
      transform: translateY(-50%);
    }
  }
  @keyframes sway {
    0%,
    100% {
      transform: translateX(-14%);
    }
    50% {
      transform: translateX(14%);
    }
  }

  .note {
    margin-top: 6px;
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
    .body,
    .paint,
    .ground {
      animation: none;
    }
  }
</style>
