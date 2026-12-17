<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  type Row = { permission: string; granted: boolean };
  const info: Record<string, { name: string; why: string }> = {
    input_monitoring: { name: "Input Monitoring", why: "Hears the \\ key in every app." },
    accessibility: { name: "Accessibility", why: "Reads buttons and fields, and clicks and types." },
    screen_recording: { name: "Screen Recording", why: "Sees the screen." },
    microphone: { name: "Microphone", why: "Hears your spoken request." },
  };
  let rows: Row[] = $state([]);
  const left = $derived(rows.filter((r) => !r.granted).length);

  async function refresh() {
    rows = await invoke<Row[]>("permissions");
    if (rows.length && rows.every((r) => r.granted)) invoke("close_setup");
  }

  onMount(() => {
    refresh();
    const timer = setInterval(refresh, 2000);
    return () => clearInterval(timer);
  });
</script>

<main>
  <h1>{left} of {rows.length} permissions left</h1>
  <div class="list">
    {#each rows as row (row.permission)}
      <div class="row">
        <div class="text">
          <span>{info[row.permission].name}</span>
          <span class="why">{info[row.permission].why}</span>
        </div>
        {#if row.granted}
          <span class="ok">✓ Allowed</span>
        {:else}
          <button onclick={() => invoke("grant_permission", { permission: row.permission })}>Open Settings</button>
        {/if}
      </div>
    {/each}
  </div>
  <p class="why">
    Not seeing Pebble in the list? Add it with the + button at the end of the list.<br />
    macOS may ask you to reopen Pebble after Input Monitoring or Screen Recording.
  </p>
</main>

<style>
  main {
    padding: 16px;
    font: 13px monospace;
  }
  h1 {
    font-size: 15px;
  }
  .list {
    border: 2px solid #000;
  }
  .row {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 10px;
  }
  .row + .row {
    border-top: 2px solid #000;
  }
  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .why {
    font-size: 11px;
    color: #555;
  }
  .ok {
    font-size: 12px;
  }
  button {
    border: 2px solid #000;
    background: #fff;
    font: 12px monospace;
  }
</style>
