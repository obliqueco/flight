<script lang="ts">
  import { ArrowLeft, RotateCcw, Scan } from "lucide-svelte";
  import { bench } from "./sandbox";
  let {
    controls: b,
    exit,
    reset,
    release,
    flares,
    chaff,
  }: {
    controls: ReturnType<typeof bench>;
    exit: () => void;
    reset: () => void;
    release: (chaff: boolean) => void;
    flares?: number;
    chaff?: number;
  } = $props();
  const wing = ["Intact", "Hit", "Breached", "Critical", "Detached"];
  const motor = ["Intact", "Damaged", "Struggling", "Failed"];
  const damage = [
    ["left", "Left wing", wing],
    ["right", "Right wing", wing],
    ["leftEngine", "Left engine", motor],
    ["rightEngine", "Right engine", motor],
  ] as const;
  const settings = [
    ["throttle", "Throttle", 0, 100, "%"],
    ["airspeed", "Airflow", 0, 800, " kt"],
    ["gear", "Landing gear", 0, 100, "%"],
    ["brakes", "Speed brakes", 0, 60, "°"],
    ["flaps", "Flaps", 0, 30, "°"],
    ["roll", "Ailerons", -25, 25, "°"],
    ["elevator", "Elevators", -25, 25, "°"],
    ["rudder", "Rudder", -30, 30, "°"],
  ] as const;
  let last = { x: 0, y: 0 };
  function zoom(distance: number) {
    b.distance = Math.max(7, Math.min(44, distance));
  }
</script>

<div
  class="orbit"
  role="presentation"
  onpointerdown={(e) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    last = e;
  }}
  onpointermove={(e) => {
    if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
    b.yaw -= (e.x - last.x) * 0.008;
    b.pitch = Math.max(-1.54, Math.min(1.54, b.pitch + (e.y - last.y) * 0.008));
    last = e;
  }}
  onwheel={(e) => zoom(b.distance * Math.exp(e.deltaY * 0.0015))}
></div>
<aside>
  <header>
    <button title="Main menu (Esc)" onclick={exit}><ArrowLeft /></button>
    <strong>Sandbox</strong>
    <button title="Reset all" onclick={reset}><RotateCcw /></button>
  </header>
  <section>
    <h2>
      Damage <button onclick={() => (b.left = b.right = b.leftEngine = b.rightEngine = 0)}>
        Repair all
      </button>
    </h2>
    {#each damage as [key, name, labels]}
      <div class="row">
        {name}<span class={{ hit: b[key] > 0 }}>{labels[b[key]]}</span>
      </div>
      <div class="stages">
        {#each labels as label, i}
          <button
            aria-label={`${name}: ${label}`}
            title={label}
            aria-pressed={b[key] === i}
            class={{ hit: i > 0 }}
            onclick={() => (b[key] = i)}
          >
            {i}
          </button>
        {/each}
      </div>
    {/each}
    <h2>Countermeasures</h2>
    <div class="stages">
      <button disabled={!flares} onclick={() => release(false)}>
        Flares · {flares}
      </button>
      <button disabled={!chaff} onclick={() => release(true)}>
        Chaff · {chaff}
      </button>
    </div>
    <h2>Flight controls</h2>
    {#each settings as [key, name, min, max, unit]}
      <label>
        <span class="row">{name}<span>{b[key]}{unit}</span></span>
        <input type="range" {min} {max} bind:value={b[key]} />
      </label>
    {/each}
  </section>
</aside>
<footer>
  <button
    title="Reset camera"
    onclick={() => {
      const { yaw, pitch, distance } = bench();
      Object.assign(b, { yaw, pitch, distance });
    }}
  >
    <Scan />
  </button>
  Drag to orbit · Scroll to zoom
  <button onclick={() => zoom(b.distance + 2)} aria-label="Zoom out">−</button>
  <button onclick={() => zoom(b.distance - 2)} aria-label="Zoom in">+</button>
</footer>

<style>
  .orbit {
    position: fixed;
    inset: 0;
    cursor: grab;
    touch-action: none;
  }
  .orbit:active {
    cursor: grabbing;
  }
  aside,
  footer {
    position: fixed;
    background: #10171eee;
    border: var(--border);
    border-radius: 10px;
    box-shadow: 0 8px 30px #0002;
    font-size: 13px;
  }
  aside {
    left: var(--edge);
    top: var(--edge);
    max-height: calc(100dvh - 2 * var(--edge));
    width: 268px;
    display: flex;
    flex-direction: column;
  }
  header,
  footer,
  .row,
  h2,
  .stages {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  header {
    padding: 10px;
    border-bottom: var(--border);
    font-size: 17px;
    gap: 10px;
  }
  strong {
    flex: 1;
  }
  section {
    overflow: auto;
    padding: 14px 18px;
    scrollbar-width: thin;
  }
  button {
    height: 30px;
    padding: 0 8px;
    border-radius: 5px;
  }
  h2,
  .row {
    justify-content: space-between;
  }
  h2 {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 1.5px;
    color: var(--muted);
    margin: 0 0 10px;
  }
  h2:not(:first-child) {
    border-top: var(--border);
    margin: 18px 0 14px;
    padding-top: 16px;
  }
  h2 button {
    font-size: 12px;
    height: 25px;
  }
  .stages {
    margin: 6px 0 12px;
    gap: 4px;
  }
  .stages button {
    flex: 1;
    height: 26px;
  }
  button[aria-pressed="true"] {
    background: var(--accent);
    color: #10171e;
    font-weight: 600;
  }
  button.hit[aria-pressed="true"] {
    background: var(--amber);
  }
  .row span {
    color: var(--accent);
  }
  .row .hit {
    color: var(--amber);
  }
  input {
    width: 100%;
    margin: 5px 0 10px;
    accent-color: var(--accent);
    height: 12px;
    cursor: pointer;
  }
  footer {
    bottom: var(--edge);
    right: var(--edge);
    padding: 6px;
    gap: 10px;
  }
  @media (max-aspect-ratio: 6/5) {
    aside {
      top: auto;
      bottom: 0;
      left: 0;
      width: 100%;
      max-height: 37dvh;
    }
    footer {
      bottom: auto;
      top: 10px;
    }
  }
</style>
