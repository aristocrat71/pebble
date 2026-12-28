<script lang="ts" module>
  export type Look = "idle" | "asleep" | "listening" | "asking";
</script>

<script lang="ts">
  import "./stone.css";
  import "./stone-motion.css";
  import "./stone-extras.css";

  let { look, media }: { look: Look; media: boolean } = $props();

  const paint = $derived(look === "listening" ? "p-flow" : "p-idle");
  const motion = $derived(
    { idle: media ? "m-jam" : "m-jelly", asleep: "m-sleep", listening: "m-jelly", asking: "m-spin" }[
      look
    ],
  );
  const face = $derived(look === "idle" && media ? "happy" : look);
  // The five bars that would point up into the notch are left out.
  const ring = Array.from({ length: 11 }, (_, k) => k + 3);
</script>

<div class="stone {paint} {motion}" class:x-dim={look === "asleep" && media} role="img" aria-label={look}>
  {#if media}
    <div class="viz">
      {#each ring as i (i)}<b style="--i:{i}"></b>{/each}
    </div>
  {/if}
  <i></i>
  <div class="wob">
    <div class="body">
      <div class="paint"></div>
      <svg class="face" viewBox="0 0 100 84" aria-hidden="true">
        {#if face === "idle"}
          <g class="eye"><ellipse cx="36" cy="43" rx="5" ry="6" /><circle cx="34.3" cy="40.6" r="1.8" fill="#fff" /></g>
          <g class="eye"><ellipse cx="64" cy="43" rx="5" ry="6" /><circle cx="62.3" cy="40.6" r="1.8" fill="#fff" /></g>
          <path class="ln" d="M45 56 Q50 61 55 56" />
        {:else if face === "asleep"}
          <path class="ln" d="M30 44 Q36 49 42 44" /><path class="ln" d="M58 44 Q64 49 70 44" />
          <ellipse cx="50" cy="58" rx="2.4" ry="2.8" />
        {:else if face === "asking"}
          <g class="eye"><ellipse cx="38" cy="42" rx="5" ry="6" /><circle cx="36.3" cy="39.6" r="1.8" fill="#fff" /></g>
          <g class="eye"><ellipse cx="66" cy="42" rx="5" ry="6" /><circle cx="64.3" cy="39.6" r="1.8" fill="#fff" /></g>
          <path class="ln" d="M29 31 L41 31" /><path class="ln" d="M58 29 Q66 24 73 29" />
          <path class="ln" d="M46 58 Q50 56 54 58" />
        {:else if face === "happy"}
          <path class="ln" d="M30 46 Q36 39 42 46" /><path class="ln" d="M58 46 Q64 39 70 46" />
          <path d="M43 54 Q50 65 57 54 Z" />
        {:else}
          {#each [0, 1, 2, 3, 4] as b (b)}
            <rect class="bar" style="--b:{b}" x={29.25 + b * 9} y="29" width="5.5" height="30" rx="2.75" />
          {/each}
        {/if}
      </svg>
    </div>
    {#if media}
      <svg class="phones" viewBox="0 0 100 84" aria-hidden="true">
      <defs>
      <linearGradient id="shell" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#4A4472"/>
      <stop offset="1" stop-color="#15112B"/>
      </linearGradient>
      </defs>
      <path d="M4 38 C4 -19 96 -19 96 38" fill="none" stroke="#1B1730" stroke-width="7.5" stroke-linecap="round"/>
      <path d="M9 30 C13 -11 87 -11 91 30" fill="none" stroke="#fff" stroke-opacity=".22" stroke-width="1.8" stroke-linecap="round"/>
      <path d="M31 -1.5 C41 -6.5 59 -6.5 69 -1.5" fill="none" stroke-width="4" stroke-linecap="round" style="stroke:var(--c2)"/>
      <rect x="1.5" y="33" width="5" height="12" rx="2.5" fill="#2A2547"/>
      <rect x="5" y="31" width="8" height="30" rx="4" fill="#4B4670"/>
      <rect x="-10" y="29" width="18" height="34" rx="9" fill="url(#shell)"/>
      <path d="M-6.5 36 Q-7.5 46 -6.5 56" fill="none" stroke="#fff" stroke-opacity=".28" stroke-width="1.6" stroke-linecap="round"/>
      <circle cx="-1" cy="46" r="5.2" style="fill:var(--c2)"/>
      <circle cx="-1" cy="46" r="2.2" fill="#1B1730"/>
      <g transform="translate(100 0) scale(-1 1)">
      <rect x="1.5" y="33" width="5" height="12" rx="2.5" fill="#2A2547"/>
      <rect x="5" y="31" width="8" height="30" rx="4" fill="#4B4670"/>
      <rect x="-10" y="29" width="18" height="34" rx="9" fill="url(#shell)"/>
      <path d="M-6.5 36 Q-7.5 46 -6.5 56" fill="none" stroke="#fff" stroke-opacity=".28" stroke-width="1.6" stroke-linecap="round"/>
      <circle cx="-1" cy="46" r="5.2" style="fill:var(--c2)"/>
      <circle cx="-1" cy="46" r="2.2" fill="#1B1730"/>
      </g>
      </svg>
    {/if}
  </div>
  {#if look === "asleep"}
    <span class="zzz" aria-hidden="true"><b>z</b><b>z</b><b>z</b></span>
  {:else if look === "asking"}
    <span class="q" aria-hidden="true">?</span>
  {/if}
  {#if media && (look === "idle" || look === "asleep")}
    <span class="notes" aria-hidden="true"><b>♪</b><b>♫</b></span>
  {/if}
</div>
