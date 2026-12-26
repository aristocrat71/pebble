<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { onMount, tick } from "svelte";

  type Line = { kind: string; text: string };
  const KEEP = 60;
  let lines = $state<Line[]>([{ kind: "end", text: "debug trail: waiting for a request" }]);
  let box: HTMLDivElement;

  onMount(() => {
    const stop = listen<Line>("trail", async (e) => {
      lines = [...lines, e.payload].slice(-KEEP);
      await tick();
      box.scrollTop = box.scrollHeight;
    });
    return () => stop.then((f) => f());
  });
</script>

<div class="trail" bind:this={box}>
  {#each lines as line}
    <div class="line {line.kind}"><span class="kind">{line.kind}</span> {line.text}</div>
  {/each}
</div>

<style>
  :global(html, body) {
    margin: 0;
    background: transparent;
    overflow: hidden;
  }
  .trail {
    box-sizing: border-box;
    height: 100vh;
    overflow: hidden;
    padding: 6px 8px;
    border: 2px solid #000;
    background: rgba(255, 255, 255, 0.85);
    font: 11px/1.35 monospace;
    color: #000;
  }
  .line {
    white-space: pre-wrap;
    word-break: break-word;
  }
  .kind {
    display: inline-block;
    width: 7ch;
    font-weight: bold;
  }
  .request .kind { color: #000; }
  .sees .kind { color: #06c; }
  .thinks .kind { color: #808; }
  .does .kind { color: #070; }
  .matched .kind { color: #a50; }
  .asks .kind { color: #b60; }
  .error .kind, .error { color: #c00; }
  .end .kind { color: #666; }
  .request { margin-top: 6px; font-weight: bold; }
</style>
