<script lang="ts">
  import { onMount } from "svelte";
  import {
    ArrowUpDown,
    CloudRain,
    Crosshair,
    Gauge,
    Monitor,
    Orbit,
    Pause,
    RotateCcw,
    SunMoon,
    Volume2,
    VolumeX,
    X,
  } from "lucide-svelte";
  import { timeModes } from "./daytime";
  import { weatherModes } from "./weather";
  import { defaults, presets, supportsRays, type Quality } from "./settings";

  let {
    settings = $bindable(),
    resolution,
    saved,
    onclose,
  }: {
    settings: typeof defaults;
    resolution: { width: number; height: number };
    saved: boolean;
    onclose: () => void;
  } = $props();

  const qualities = Object.keys(presets) as Quality[];
  const descriptions = {
    "Ultra Low": "Fastest rendering. Water reflects only the sky.",
    Low: "Lower cloud detail and simpler reflections.",
    Medium: "Balances cloud detail and reflections with frame rate.",
    High: "Detailed clouds and smooth water reflections.",
    Ultra: "Supersampling, finer clouds and sharper reflections.",
    Epic: "Maximum terrain, foliage, grass and water detail. High GPU load.",
  };
  let dialog: HTMLDialogElement;
  let volume = $derived(settings.sound ? settings.volume : 0);

  function setVolume(value: number) {
    settings.sound = value > 0;
    if (value > 0) settings.volume = value;
  }

  onMount(() => {
    dialog.showModal();
    dialog.querySelector<HTMLInputElement>("input:checked")?.focus();
  });
</script>

<dialog
  bind:this={dialog}
  class="glass"
  aria-labelledby="settings-title"
  closedby="any"
  oncancel={onclose}
>
  <header>
    <h2 id="settings-title">Settings</h2>
    <span><Pause size={11} fill="currentColor" />Paused</span>
    <button class="close" title="Close settings" onclick={onclose}>
      <X />
    </button>
  </header>
  <fieldset>
    <legend>Graphics quality</legend>
    <span class="resolution" title="Render resolution">
      <Monitor size={14} />{resolution.width} × {resolution.height}
    </span>
    <div class="presets">
      {#each qualities as quality, level}
        <label>
          <input
            type="radio"
            name="quality"
            value={quality}
            bind:group={settings.quality}
          />
          <span class="bars" aria-hidden="true">
            {#each qualities as _, i}
              <i class={{ lit: i <= level }} style:height="{5 + i * 3}px"></i>
            {/each}
          </span>
          {quality}
        </label>
      {/each}
    </div>
    <p>{descriptions[settings.quality]}</p>
    <label class="option rays">
      <Orbit />Ray-traced reflections
      {#if supportsRays(settings.quality)}
        <input
          type="checkbox"
          role="switch"
          bind:checked={settings.rayTracing}
        />
      {:else}
        <span>Medium or higher</span>
      {/if}
    </label>
  </fieldset>
  <fieldset class="flight">
    <legend>Flight</legend>
    <div class="option">
      <button
        class="sound"
        title={settings.sound ? "Mute (M)" : "Enable sound (M)"}
        aria-pressed={settings.sound}
        onclick={() => (settings.sound = !settings.sound)}
      >
        {#if settings.sound}<Volume2 />{:else}<VolumeX />{/if}Sound
      </button>
      <input
        id="volume"
        type="range"
        aria-label="Sound volume"
        aria-valuetext="{volume}%"
        style:--volume="{volume}%"
        value={volume}
        oninput={(e) => setVolume(e.currentTarget.valueAsNumber)}
      />
      <output for="volume">{volume}%</output>
    </div>
    <label class="option">
      <Crosshair />Flight markers
      <input type="checkbox" role="switch" bind:checked={settings.markers} />
    </label>
    <label class="option">
      <ArrowUpDown />Invert pitch
      <span class="pitch">
        {settings.invertPitch ? "W ↑  S ↓" : "W ↓  S ↑"}
      </span>
      <input
        type="checkbox"
        role="switch"
        bind:checked={settings.invertPitch}
      />
    </label>
    <label class="option">
      <CloudRain />Weather
      <select bind:value={settings.weather}>
        {#each weatherModes as mode (mode)}<option>{mode}</option>{/each}
      </select>
    </label>
    {#if settings.weather === "Storm"}
      <p>Rain falls under the tall storm clouds. Fly toward a dark base.</p>
    {/if}
    <label class="option">
      <SunMoon />Time of day
      <select bind:value={settings.time}>
        {#each timeModes as mode (mode)}<option>{mode}</option>{/each}
      </select>
    </label>
    <label class="option">
      <Gauge />Show FPS
      <input type="checkbox" role="switch" bind:checked={settings.showFps} />
    </label>
  </fieldset>
  {#if !saved}
    <p role="status">
      Storage unavailable. Changes apply only to this session.
    </p>
  {/if}
  <div class="actions">
    <button class="reset" onclick={() => (settings = { ...defaults })}>
      <RotateCcw />Restore defaults
    </button>
    <button class="primary" onclick={onclose}>Done</button>
  </div>
</dialog>

<style>
  dialog.glass {
    box-sizing: border-box;
    width: 454px;
    max-width: calc(100vw - 24px);
    max-height: calc(100dvh - 24px);
    margin-right: clamp(18px, 1.6vw, 32px);
    padding: 24px 21px;
    color: white;
  }
  dialog::backdrop {
    background: #060d1326;
  }
  header,
  header span,
  .resolution,
  .option,
  .actions {
    display: flex;
    align-items: center;
  }
  header {
    gap: 14px;
    margin-bottom: 28px;
  }
  header span {
    gap: 6px;
    color: var(--amber);
    font-size: 12px;
  }
  fieldset {
    position: relative;
    margin: 0;
    padding: 0;
    border: none;
    min-width: 0;
  }
  legend {
    color: var(--muted);
    padding: 0;
    font-size: 13px;
    font-weight: 600;
    line-height: 18px;
  }
  .resolution {
    position: absolute;
    right: 0;
    bottom: 100%;
    gap: 6px;
    line-height: 18px;
    font-size: 12px;
    color: var(--muted);
  }
  .presets {
    display: grid;
    grid-template-columns: 1.18fr repeat(5, 1fr);
    gap: 6px;
    margin: 12px 0;
  }
  label,
  input {
    cursor: pointer;
  }
  .presets label {
    position: relative;
    display: grid;
    justify-items: center;
    align-content: center;
    text-align: center;
    gap: 9px;
    height: 65px;
    border: var(--border);
    border-radius: 3px;
    background: #ffffff0a;
    color: #d7e2ea;
    font-size: 12px;
    font-weight: 550;
  }
  .presets label:hover {
    background: #ffffff12;
  }
  .presets label:has(:checked) {
    border-color: var(--amber);
    background: #ffb23e1f;
    color: var(--amber);
  }
  .bars {
    display: flex;
    gap: 2px;
    align-items: end;
  }
  i {
    width: 3px;
    background: currentColor;
    opacity: 0.18;
    border-radius: 1px;
  }
  i.lit {
    opacity: 1;
  }
  input[type="radio"] {
    position: absolute;
    opacity: 0;
    inset: 0;
    width: 100%;
    height: 100%;
    margin: 0;
  }
  .presets label:has(:focus-visible),
  input:focus-visible,
  select:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  p {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
    line-height: 18px;
  }
  .flight {
    margin-top: 12px;
    padding-top: 6px;
  }
  .rays {
    margin-top: 6px;
  }
  .rays span {
    margin-left: auto;
    color: var(--muted);
    font-size: 12px;
  }
  .option {
    gap: 12px;
    min-height: 48px;
  }
  .option + .option {
    border-top: 1px solid #ffffff17;
  }
  .pitch {
    color: var(--muted);
    font-size: 12px;
    white-space: pre;
  }
  .option :global(svg) {
    color: var(--muted);
    width: 17px;
    height: 17px;
    stroke-width: 1.8;
  }
  input {
    margin: 0 0 0 auto;
    accent-color: var(--amber);
  }
  input[type="range"] {
    appearance: none;
    background: linear-gradient(
        to right,
        var(--amber) var(--volume),
        #51606b var(--volume)
      )
      center / 100% 4px no-repeat;
    height: 32px;
    width: 40%;
  }
  input[type="range"]::-webkit-slider-thumb {
    appearance: none;
    background: var(--amber);
    width: 9px;
    height: 20px;
    border-radius: 2px;
  }
  select {
    margin-left: auto;
    height: 32px;
    padding: 0 8px;
    border: var(--border);
    border-radius: 3px;
    background: #1c2a36;
    color: white;
    font: inherit;
    font-size: 13px;
    cursor: pointer;
  }
  output {
    color: var(--muted);
    width: 35px;
    text-align: right;
    font-size: 13px;
  }
  input[type="checkbox"] {
    appearance: none;
    border-radius: 3px;
    width: 40px;
    padding: 3px;
    background: #51606b;
  }
  input[type="checkbox"]::before {
    content: "";
    display: block;
    width: 16px;
    height: 14px;
    border-radius: 2px;
    background: white;
  }
  input[type="checkbox"]:checked {
    background: var(--amber);
  }
  input[type="checkbox"]:checked::before {
    transform: translateX(18px);
    background: #1c1203;
  }
  .actions {
    margin-top: 18px;
    justify-content: space-between;
  }
  .reset,
  .sound {
    border: none;
    background: none;
    padding: 0;
    gap: 12px;
  }
  .reset {
    color: var(--muted);
    font-size: 13px;
    gap: 8px;
  }
  .reset:hover,
  .sound:hover {
    color: var(--amber);
  }
  .primary {
    width: 112px;
    font-weight: 600;
  }
  @media (max-width: 900px) {
    dialog.glass {
      margin-inline: auto;
    }
    dialog::backdrop {
      background: #060d1366;
    }
  }
  @media (max-width: 460px) {
    dialog.glass {
      padding-inline: 16px;
    }
    .presets {
      grid-template-columns: repeat(3, 1fr);
      gap: 4px;
    }
    .presets label {
      height: 50px;
      gap: 4px;
      font-size: clamp(10px, 2.8vw, 12px);
    }
    p {
      min-height: 36px;
    }
  }
  @media (max-height: 580px) {
    header {
      margin-bottom: 16px;
    }
    .option {
      min-height: 42px;
    }
  }
  @media (min-width: 700px) and (max-height: 510px) {
    dialog[open] {
      display: grid;
      grid-template-columns: 1.3fr 1fr;
      column-gap: 28px;
      width: 760px;
      margin-inline: auto;
      padding-block: 18px;
    }
    header,
    .actions,
    p[role="status"] {
      grid-column: 1 / -1;
    }
    .flight {
      margin: 0;
    }
  }
</style>
