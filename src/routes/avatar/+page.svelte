<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  let state = $state("idle");

  onMount(() => {
    invoke<string>("current_state").then((s) => (state = s));
    const stop = listen<string>("state", (e) => (state = e.payload));
    return () => stop.then((f) => f());
  });
</script>

<div class="avatar {state}" title={state}>P</div>

<style>
  :global(html, body) {
    margin: 0;
    background: transparent;
    overflow: hidden;
  }
  .avatar {
    width: 32px;
    height: 32px;
    border: 2px solid #000;
    font: bold 18px/32px monospace;
    text-align: center;
    color: #000;
    background: #ddd;
  }
  .listening {
    background: #f55;
  }
  .working {
    background: #59f;
  }
  .asking {
    background: #fb3;
  }
  .done {
    background: #5c5;
  }
</style>
