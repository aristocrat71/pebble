<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  let text = $state("");
  let input: HTMLInputElement;

  onMount(() => {
    const stop = listen("bar-opened", () => {
      text = "";
      input.focus();
    });
    return () => stop.then((f) => f());
  });

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && text.trim()) invoke("submit_text", { text });
    if (e.key === "Escape") invoke("submit_text", { text: null });
  }
</script>

<input bind:this={input} bind:value={text} onkeydown={onKey} placeholder="Type a request" />

<style>
  :global(html, body) {
    margin: 0;
    background: transparent;
  }
  input {
    box-sizing: border-box;
    width: 100%;
    height: 56px;
    padding: 0 12px;
    border: 2px solid #000;
    background: #fff;
    font: 18px monospace;
    outline: none;
  }
</style>
