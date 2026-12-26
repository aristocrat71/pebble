<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  type Row = { permission: string; granted: boolean };
  const info: Record<string, { name: string; why: string }> = {
    input_monitoring: { name: "Input Monitoring", why: "Hears the \\ key in every app." },
    accessibility: { name: "Accessibility", why: "Reads buttons and fields, and clicks and types." },
    microphone: { name: "Microphone", why: "Hears your spoken request." },
  };
  let rows: Row[] = $state([]);
  const left = $derived(rows.filter((r) => !r.granted).length);

  // Closes only once the last missing one is allowed, so the tray can still open it.
  let missing = false;
  async function refresh() {
    rows = await invoke<Row[]>("permissions");
    const done = rows.length > 0 && rows.every((r) => r.granted);
    if (!done) missing = true;
    if (done && missing) {
      missing = false;
      invoke("close_setup");
    }
  }

  onMount(() => {
    refresh();
    const timer = setInterval(refresh, 2000);
    return () => clearInterval(timer);
  });
</script>

<main>
  <h1>{left ? `${left} of ${rows.length} permissions left` : "All permissions allowed"}</h1>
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
    macOS may ask you to reopen Pebble after Input Monitoring.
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
