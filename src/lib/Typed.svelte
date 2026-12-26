<script lang="ts">
  let { lines }: { lines: string[] } = $props();
  let counts: number[] = $state([]);

  // Types each line once, in order. The text is in Fira Sans, not monospace,
  // so it is cut in script instead of by a CSS width animation.
  $effect(() => {
    const all = lines;
    const shown = all.map(() => 0);
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) {
      counts = all.map((line) => line.length);
      return;
    }
    counts = shown.slice();
    let line = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const tick = () => {
      while (line < all.length && shown[line] >= all[line].length) line += 1;
      if (line === all.length) return;
      shown[line] += 1;
      counts = shown.slice();
      timer = setTimeout(tick, Math.min(23, 600 / all[line].length));
    };
    tick();
    return () => clearTimeout(timer);
  });
</script>

{#each lines as line, i (i)}
  <span class="line">{line.slice(0, counts[i] ?? 0)}</span>
{/each}

<style>
  .line {
    display: block;
    white-space: pre;
    min-height: 18px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
