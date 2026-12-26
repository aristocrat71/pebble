<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount, tick } from "svelte";
  import "$lib/fira.css";

  let text = $state("");
  let input: HTMLInputElement | undefined = $state();
  // Counts each opening, so the pill is drawn afresh and its animation plays again.
  let opened = $state(0);
  let shown = $state(false);

  onMount(() => {
    const stops = [
      listen("bar-opened", async () => {
        text = "";
        shown = true;
        opened += 1;
        await tick();
        input?.focus();
      }),
      // Hidden while the panel is away, so the next opening starts from the circle.
      listen("bar-closed", () => (shown = false)),
    ];
    return () => stops.forEach((s) => s.then((f) => f()));
  });

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && text.trim()) invoke("submit_text", { text });
    if (e.key === "Escape") invoke("submit_text", { text: null });
  }
</script>

<div class="stage">
  {#if shown}
    {#key opened}
      <div class="pill">
        <input bind:this={input} bind:value={text} onkeydown={onKey} placeholder="Type a request" />
      </div>
    {/key}
  {/if}
</div>

<style>
  :global(html, body) {
    margin: 0;
    background: transparent;
    overflow: hidden;
  }
  .stage {
    display: flex;
    justify-content: center;
    align-items: center;
    height: 100vh;
  }
  .pill {
    width: 480px;
    height: 44px;
    overflow: hidden;
    background: #fff;
    border: 1.5px solid rgba(14, 11, 31, 0.16);
    border-radius: 999px;
    box-shadow: 0 4px 12px rgba(14, 11, 31, 0.16);
    box-sizing: border-box;
    animation: open 560ms both;
  }
  /* A circle pops in, then stretches out to both sides and settles like jelly. */
  @keyframes open {
    0% {
      width: 44px;
      transform: scale(0.4);
      opacity: 0;
      animation-timing-function: cubic-bezier(0.34, 1.6, 0.64, 1);
    }
    28% {
      width: 44px;
      transform: scale(1);
      opacity: 1;
      animation-timing-function: cubic-bezier(0.34, 1.3, 0.64, 1);
    }
    78% {
      transform: scale(1, 0.94);
    }
    100% {
      width: 480px;
      transform: scale(1);
    }
  }
  input {
    box-sizing: border-box;
    width: 100%;
    height: 100%;
    padding: 0 20px;
    border: none;
    background: transparent;
    font: 500 15px "Fira Sans", system-ui, sans-serif;
    color: #0e0b1f;
    outline: none;
    animation: appear 180ms 320ms both;
  }
  input::placeholder {
    color: rgba(14, 11, 31, 0.42);
  }
  @keyframes appear {
    from {
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .pill,
    input {
      animation: none;
    }
  }
</style>
