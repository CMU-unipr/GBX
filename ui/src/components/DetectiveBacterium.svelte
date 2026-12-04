<script lang="ts">
  // GBX's own mascot for the Manga appearance: a rod-shaped bacterium in a
  // deerstalker hat, investigating the genome with a magnifying glass.
  // Original artwork, used when the optional illustration pack is absent.
  let { pose = 'look', label = '' }: { pose?: 'look' | 'read' | 'listen' | 'fix'; label?: string } = $props();
</script>

<svg class="mascot" viewBox="0 0 320 210" role={label ? 'img' : undefined} aria-label={label || undefined} aria-hidden={label ? undefined : 'true'}>
  <!-- comic burst background -->
  <g class="burst">
    {#each Array(18) as _, i (i)}
      <path d={`M160 108 L${160 + 190 * Math.cos((i * 20 * Math.PI) / 180)} ${108 + 190 * Math.sin((i * 20 * Math.PI) / 180)} L${160 + 190 * Math.cos(((i * 20 + 9) * Math.PI) / 180)} ${108 + 190 * Math.sin(((i * 20 + 9) * Math.PI) / 180)}Z`} />
    {/each}
  </g>
  <!-- DNA strand in the back -->
  <g class="dna">
    {#each Array(9) as _, i (i)}
      <line x1={22 + i * 34} y1={30 + 14 * Math.sin(i * 0.9)} x2={22 + i * 34} y2={58 - 14 * Math.sin(i * 0.9)} />
    {/each}
    <path d={`M5 ${30} ${Array.from({ length: 10 }, (_, i) => `L${22 + i * 34} ${30 + 14 * Math.sin(i * 0.9)}`).join(' ')}`} />
    <path d={`M5 ${58} ${Array.from({ length: 10 }, (_, i) => `L${22 + i * 34} ${58 - 14 * Math.sin(i * 0.9)}`).join(' ')}`} />
  </g>
  <!-- flagella -->
  <g class="flag">
    <path d="M78 132 C55 120 48 146 26 134 S2 150 -8 140" />
    <path d="M84 150 C62 156 58 176 34 170 S12 186 0 182" />
  </g>
  <!-- body -->
  <rect class="body" x="74" y="96" width="150" height="72" rx="36" />
  <rect class="shine" x="92" y="104" width="70" height="10" rx="5" />
  <!-- ribosome dots -->
  <g class="dots"><circle cx="110" cy="150" r="3" /><circle cx="128" cy="156" r="2.5" /><circle cx="196" cy="150" r="3" /><circle cx="182" cy="157" r="2.2" /></g>
  <!-- face -->
  <g class="face">
    <ellipse class="eye" cx="138" cy="128" rx="11" ry="13" />
    <ellipse class="eye" cx="170" cy="128" rx="11" ry="13" />
    {#if pose === 'read'}
      <circle class="pupil" cx="139" cy="134" r="5" /><circle class="pupil" cx="171" cy="134" r="5" />
    {:else if pose === 'listen'}
      <circle class="pupil" cx="133" cy="126" r="5" /><circle class="pupil" cx="165" cy="126" r="5" />
    {:else}
      <circle class="pupil" cx="143" cy="127" r="5" /><circle class="pupil" cx="175" cy="127" r="5" />
    {/if}
    <path class="brow" d="M126 110 L148 114 M160 114 L182 108" />
    <path class="mouth" d={pose === 'fix' ? 'M146 150 Q156 158 166 150' : 'M148 151 Q156 147 164 151'} />
  </g>
  <!-- deerstalker hat -->
  <g class="hat">
    <path d="M116 100 Q154 58 194 98 Z" />
    <path class="hatband" d="M118 98 Q154 90 192 96" />
    <path d="M110 100 L96 106 L118 104 Z" />
    <path d="M194 98 L210 104 L190 103 Z" />
    <circle cx="154" cy="70" r="4" />
  </g>
  <!-- tool -->
  {#if pose === 'read'}
    <g class="book"><path d="M196 150 L236 140 L276 150 L276 186 L236 176 L196 186 Z" /><line x1="236" y1="140" x2="236" y2="176" /><path class="lines" d="M206 156 L228 151 M206 164 L228 159 M244 151 L266 156 M244 159 L266 164" /></g>
  {:else if pose === 'listen'}
    <g class="waves"><path d="M232 112 Q246 128 232 144" /><path d="M248 104 Q268 128 248 152" /><path d="M264 96 Q290 128 264 160" /></g>
  {:else if pose === 'fix'}
    <g class="wrench"><path d="M214 160 L262 112" /><circle cx="268" cy="106" r="11" /><circle class="hole" cx="272" cy="102" r="4" /></g>
  {:else}
    <g class="glass"><line x1="214" y1="150" x2="238" y2="128" /><circle cx="254" cy="112" r="22" /><circle class="lens" cx="254" cy="112" r="16" /><path class="glint" d="M244 104 Q248 98 255 98" /></g>
  {/if}
</svg>

<style>
  .mascot {
    width: 100%;
    height: auto;
    display: block;
    border-radius: 8px;
    background: var(--manga-panel, var(--panel));
    --ink: var(--ink-strong, #1d1b22);
  }
  .burst path {
    fill: var(--accent, #7b3fa0);
    opacity: 0.09;
  }
  .dna line,
  .dna path {
    stroke: var(--accent, #7b3fa0);
    stroke-width: 2;
    fill: none;
    opacity: 0.35;
  }
  .flag path {
    stroke: var(--ink);
    stroke-width: 3;
    fill: none;
    stroke-linecap: round;
  }
  .body {
    fill: #8fcf6a;
    stroke: var(--ink);
    stroke-width: 4;
  }
  .shine {
    fill: #fff;
    opacity: 0.45;
  }
  .dots circle {
    fill: #4f8f35;
  }
  .eye {
    fill: #fff;
    stroke: var(--ink);
    stroke-width: 3;
  }
  .pupil {
    fill: #1d1b22;
  }
  .brow,
  .mouth {
    stroke: var(--ink);
    stroke-width: 3.5;
    fill: none;
    stroke-linecap: round;
  }
  .hat path,
  .hat circle {
    fill: #b08a5a;
    stroke: var(--ink);
    stroke-width: 3;
    stroke-linejoin: round;
  }
  .hat .hatband {
    fill: none;
    stroke: #6b4f2c;
    stroke-width: 5;
  }
  .glass line,
  .wrench path {
    stroke: #6b4f2c;
    stroke-width: 8;
    stroke-linecap: round;
  }
  .glass circle {
    fill: none;
    stroke: var(--ink);
    stroke-width: 5;
  }
  .glass .lens {
    fill: #d9f1ff;
    stroke: none;
    opacity: 0.85;
  }
  .glint {
    stroke: #fff;
    stroke-width: 3;
    fill: none;
    stroke-linecap: round;
  }
  .book path {
    fill: #fff8e6;
    stroke: var(--ink);
    stroke-width: 3;
    stroke-linejoin: round;
  }
  .book line,
  .book .lines {
    stroke: var(--ink);
    stroke-width: 2;
    fill: none;
  }
  .waves path {
    stroke: var(--accent, #7b3fa0);
    stroke-width: 4;
    fill: none;
    stroke-linecap: round;
  }
  .wrench circle {
    fill: #9aa3ad;
    stroke: var(--ink);
    stroke-width: 3;
  }
  .wrench .hole {
    fill: var(--manga-panel, var(--panel));
  }
</style>
