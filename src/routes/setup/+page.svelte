<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  type Row = { permission: string; granted: boolean };
  const why: Record<string, string> = {
    input_monitoring: "Hear the \\ key in every app",
    accessibility: "Read buttons and fields, and click and type",
    screen_recording: "See the screen",
    microphone: "Hear your spoken request",
  };
  let rows: Row[] = $state([]);

  async function refresh() {
    rows = await invoke<Row[]>("permissions");
  }

  onMount(() => {
    refresh();
    const timer = setInterval(refresh, 2000);
    return () => clearInterval(timer);
  });
</script>

<main>
  <h1>Pebble needs four permissions</h1>
  <p>Grant each one, then quit and reopen Pebble.</p>
  {#each rows as row}
    <div class="row">
      <span class="mark">{row.granted ? "OK" : "--"}</span>
      <span class="what">{why[row.permission]}</span>
      {#if !row.granted}
        <button onclick={() => invoke("request_permission", { permission: row.permission })}>Ask</button>
        <button onclick={() => invoke("open_permission_settings", { permission: row.permission })}>Settings</button>
      {/if}
    </div>
  {/each}
</main>

<style>
  main {
    padding: 16px;
    font: 14px monospace;
  }
  h1 {
    font-size: 16px;
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 8px;
    border: 2px solid #000;
    margin-bottom: 8px;
  }
  .what {
    flex: 1;
  }
  button {
    border: 2px solid #000;
    background: #fff;
    font: 12px monospace;
  }
</style>
