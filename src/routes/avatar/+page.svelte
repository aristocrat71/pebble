<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";

  let current = $state("idle");
  let question = $state("");
  let note = $state("");
  let noteTimer: ReturnType<typeof setTimeout> | undefined;
  let choices: string[] = $state([]);
  let choiceTimer: ReturnType<typeof setTimeout> | undefined;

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
    const stops = [
      listen<string>("state", (e) => (current = e.payload)),
      listen<string>("question", (e) => (question = e.payload)),
      listen<string>("note", (e) => showNote(e.payload)),
      listen<string[]>("choices", (e) => showChoices(e.payload)),
    ];
    return () => stops.forEach((s) => s.then((f) => f()));
  });
</script>

<div class="row">
  <div class="avatar {current}" title={current}>P</div>
  {#if current === "asking"}
    <div class="question">{question} \ yes, Esc no</div>
  {:else if choices.length}
    <div class="question">
      Which tab? Say a number or a name.
      {#each choices as title, i (i)}
        <div class="choice">{i + 1}. {title}</div>
      {/each}
    </div>
  {:else if note}
    <div class="question">{note}</div>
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
    gap: 4px;
    align-items: flex-start;
  }
  .question {
    max-width: 370px;
    padding: 4px 6px;
    border: 2px solid #000;
    background: #fff;
    font: 12px monospace;
  }
  .choice {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .avatar {
    flex: none;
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
