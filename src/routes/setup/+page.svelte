<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import "$lib/fira.css";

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
          <span class="name">{info[row.permission].name}</span>
          <span class="why">{info[row.permission].why}</span>
        </div>
        {#if row.granted}
          <span class="ok">Allowed</span>
        {:else}
          <button onclick={() => invoke("grant_permission", { permission: row.permission })}>Open Settings</button>
        {/if}
      </div>
    {/each}
  </div>
  <p class="hint">Not seeing Pebble in the list? Add it with the + button at the end of the list.</p>
</main>

<style>
  :global(body) {
    margin: 0;
    background: #f2ede2;
  }
  main {
    padding: 20px 22px;
    font: 400 13px/18px "Fira Sans", system-ui, sans-serif;
    color: #0e0b1f;
  }
  h1 {
    margin: 0 0 14px;
    font-size: 17px;
    font-weight: 700;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .row {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 12px 14px 12px 18px;
    background: #fff;
    border: 1.5px solid rgba(14, 11, 31, 0.16);
    border-radius: 16px;
    box-shadow: 0 4px 12px rgba(14, 11, 31, 0.1);
  }
  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .name {
    font-weight: 500;
  }
  .why {
    font-size: 12px;
    color: rgba(14, 11, 31, 0.6);
  }
  .ok,
  button {
    flex: none;
    padding: 6px 14px;
    border-radius: 999px;
    font: 500 12px/16px "Fira Sans", system-ui, sans-serif;
  }
  .ok {
    background: #e3f7ee;
    color: #146b47;
  }
  button {
    border: none;
    background: #0e0b1f;
    color: #fff;
    cursor: pointer;
    transition: transform 160ms cubic-bezier(0.34, 1.6, 0.64, 1);
  }
  button:hover {
    transform: scale(1.05);
  }
  button:active {
    transform: scale(0.95);
  }
  .hint {
    margin: 16px 0 0;
    text-align: center;
    font-size: 12px;
    color: rgba(14, 11, 31, 0.6);
  }
  @media (prefers-reduced-motion: reduce) {
    button {
      transition: none;
    }
  }
</style>
