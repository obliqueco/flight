<script lang="ts">
  import {
    ArrowLeft,
    RotateCcw,
    Scan,
    ScanEye,
    PlaneTakeoff,
  } from "lucide-svelte";
  import { bench } from "./sandbox";
  import { flightConfig } from "./flight";
  let {
    controls: b,
    exit,
    reset,
    pins,
    pick,
    fly,
    release,
    flares,
    chaff,
  }: {
    controls: ReturnType<typeof bench>;
    exit: () => void;
    reset: () => void;
    pins?: Float32Array;
    pick: (x: number, y: number) => number;
    fly: () => void;
    release: (chaff: boolean) => void;
    flares?: number;
    chaff?: number;
  } = $props();
  const wing = ["Intact", "Hit", "Breached", "Critical", "Detached"];
  const motor = ["Intact", "Damaged", "Struggling", "Failed"];
  const actuator = ["Free", "Jammed"];
  const damage = [
    ["left", "Left wing", wing],
    ["right", "Right wing", wing],
    ["leftEngine", "Left engine", motor],
    ["rightEngine", "Right engine", motor],
    ["leftJam", "Left aileron", actuator],
    ["rightJam", "Right aileron", actuator],
    ["leak", "Fuel tank", ["Sealed", "Leaking"]],
    ["nose", "Nose gear", ["Working", "Stuck up"]],
  ] as const;
  let showPins = $state(true);
  let selected = $state(-1);
  let hover = $state(-1);
  let controlsOpen = $state(false);
  const current = $derived(hover >= 0 ? hover : selected);
  const faults = $derived(damage.filter(([key]) => b[key] > 0).length);
  function change(index: number, value?: number) {
    const [key, , labels] = damage[index];
    b[key] = value ?? (b[key] + 1) % labels.length;
    selected = index;
  }
  function repair() {
    for (const [key] of damage) b[key] = 0;
    b.fuelKg = bench().fuelKg;
    selected = -1;
  }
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
  let dragging = false;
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
    dragging = false;
  }}
  onpointermove={(e) => {
    if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
    if (!dragging && Math.hypot(e.x - last.x, e.y - last.y) < 5) return;
    dragging = true;
    b.yaw -= (e.x - last.x) * 0.008;
    b.pitch = Math.max(-1.54, Math.min(1.54, b.pitch + (e.y - last.y) * 0.008));
    last = e;
  }}
  onpointerup={(e) => {
    if (dragging || e.button !== 0) return;
    const index = pick(e.clientX / innerWidth, e.clientY / innerHeight);
    if (index >= 0) change(index);
    else selected = -1;
  }}
  onwheel={(e) => zoom(b.distance * Math.exp(e.deltaY * 0.0015))}
></div>
{#if showPins && pins}
  {#each damage as [key, name, labels], i}
    <button
      class={["pin", { hit: b[key] > 0, selected: current === i }]}
      style:left={`${100 * pins[i * 2]}%`}
      style:top={`${100 * pins[i * 2 + 1]}%`}
      aria-label={`Cycle ${name}: ${labels[b[key]]}`}
      onpointerenter={() => (hover = i)}
      onpointerleave={() => (hover = -1)}
      onclick={() => change(i)}
    >
      {i + 1}
    </button>
  {/each}
{/if}
<div class="inspector">
  {#if current >= 0}
    {#each damage as [key, name, labels], i}
      {#if current === i}
        <strong>{i + 1} · {name}</strong>
        <span>
          {labels[b[key]]} · {[
            "Wing structure",
            "Wing structure",
            "Left thrust",
            "Right thrust",
            "Roll control",
            "Roll control",
            "Fuel supply",
            "Landing support",
          ][i]}
        </span>
        {#if b[key]}<button onclick={() => change(i, 0)}>Repair</button>{/if}
      {/if}
    {/each}
  {:else}
    <strong>
      {faults
        ? `${faults} active ${faults === 1 ? "fault" : "faults"}`
        : "All systems normal"}
    </strong>
    <span>
      {showPins
        ? "Click a numbered part to cycle damage"
        : "Component markers hidden"}
    </span>
  {/if}
</div>
<aside>
  <header>
    <button title="Main menu (Esc)" onclick={exit}><ArrowLeft /></button>
    <strong>Sandbox</strong>
    <button
      title="Component markers"
      aria-pressed={showPins}
      onclick={() => {
        showPins = !showPins;
        hover = -1;
      }}
    >
      <ScanEye />
    </button>
    <button
      title="Reset all"
      onclick={() => {
        selected = -1;
        controlsOpen = false;
        reset();
      }}
    >
      <RotateCcw />
    </button>
  </header>
  <div class="tabs">
    <button aria-pressed={!controlsOpen} onclick={() => (controlsOpen = false)}>
      Damage · {faults}
    </button>
    <button aria-pressed={controlsOpen} onclick={() => (controlsOpen = true)}>
      Controls
    </button>
  </div>
  <section>
    {#if !controlsOpen}
      <h2>
        Components <button onclick={repair}> Repair all </button>
      </h2>
      {#each damage as [key, name, labels], index}
        <div class={["row", { focused: current === index }]}>
          <small>{index + 1}</small>{name}<span class={{ hit: b[key] > 0 }}>
            {labels[b[key]]}
          </span>
        </div>
        <div class="stages">
          {#each labels as label, i}
            <button
              aria-label={`${name}: ${label}`}
              title={label}
              aria-pressed={b[key] === i}
              class={{ hit: i > 0 }}
              onclick={() => change(index, i)}
            >
              {labels.length === 2 ? label : i}
            </button>
          {/each}
        </div>
        {#if key === "leak" && (b.leak || b.fuelKg < 1360)}
          <div class="fuel">
            {Math.ceil(b.fuelKg)} kg · {b.leak && b.fuelKg > 0
              ? `−${flightConfig.leakKgPerSecond} kg/s`
              : "No flow"}
          </div>
        {/if}
      {/each}
    {:else}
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
    {/if}
  </section>
  <div class="test">
    <button class="primary" onclick={fly}><PlaneTakeoff />Test flight</button>
    <span>6,000 ft · Fresh fuel · Keep damage</span>
  </div>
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
  .pin {
    position: fixed;
    transform: translate(-50%, -50%);
    width: 24px;
    height: 24px;
    padding: 0;
    border: 1px solid #b7e6ff;
    border-radius: 50%;
    background: #0e2237e6;
    color: #dcf4ff;
    font-size: 12px;
    font-weight: 650;
    box-shadow: 0 0 0 4px #121a232b;
  }
  .pin.hit {
    background: var(--amber);
    color: #19140c;
    border-color: #ffe4b8;
  }
  .pin.selected,
  .pin:hover {
    z-index: 1;
    outline: 2px solid white;
    outline-offset: 3px;
  }
  .inspector {
    position: fixed;
    right: var(--edge);
    top: var(--edge);
    display: grid;
    gap: 4px;
    padding: 13px 16px;
    pointer-events: none;
  }
  .inspector button {
    pointer-events: auto;
    grid-column: 2;
    grid-row: 1/3;
    margin-left: 12px;
  }
  .inspector span,
  .test span,
  small {
    color: var(--muted);
    font-size: 12px;
  }
  .tabs,
  .test {
    display: flex;
    gap: 6px;
    padding: 12px 16px;
    border-bottom: var(--border);
  }
  .tabs button {
    flex: 1;
  }
  .test {
    border-top: var(--border);
    flex-direction: column;
    text-align: center;
  }
  .test button {
    height: 36px;
  }
  .row span {
    margin-left: auto;
  }
  .focused,
  .focused small {
    color: var(--accent);
  }
  .fuel {
    margin: -4px 0 10px;
    color: var(--amber);
    font-size: 12px;
  }
  aside,
  .inspector,
  footer {
    position: fixed;
    background: #10171eee;
    border: var(--border);
    border-radius: 10px;
    box-shadow: 0 8px 30px #0002;
    font-size: 13px;
    z-index: 2;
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
      bottom: 39dvh;
      font-size: 11px;
    }
  }
</style>
