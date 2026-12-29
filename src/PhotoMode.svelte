<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import { innerHeight, innerWidth } from "svelte/reactivity/window";
  import {
    Aperture,
    ArrowLeft,
    Camera,
    Crosshair,
    Download,
    EyeOff,
    Focus,
    Grid3X3,
    Move,
    Pause,
    Play,
    Plus,
    RotateCcw,
    Trash2,
    X,
  } from "lucide-svelte";
  import type { Simulation } from "./game";
  import type { Flight } from "./flight";
  import { daytimeConfig } from "./daytime";
  import { actionFor } from "./controls";
  import {
    adjustments,
    adjustSpeed,
    clamp,
    defaultSpeed,
    flightCamera,
    fly,
    frameSubject,
    looks,
    maxFighters,
    orbit,
    photoLens,
    photoScene,
    photoSize,
    pickJet,
    place,
    playerJet,
    position,
    project,
    setDepth,
    shift,
    spawn,
    type Fighter,
  } from "./photo";

  let {
    sim,
    canvas,
    flight,
    portrait,
    phase,
    capture = $bindable(),
    onclose,
  }: {
    sim: Simulation;
    canvas: HTMLCanvasElement;
    flight: Flight;
    portrait: boolean;
    phase: number;
    capture: ReturnType<typeof photoSize> | undefined;
    onclose: () => void;
  } = $props();

  const tabs = ["Scene", "Camera", "Effects"] as const;
  const angles = ["heading", "pitch", "bank"] as const;
  const lights = { Flight: untrack(() => phase), ...daytimeConfig.phases };
  const width = $derived(innerWidth.current || 1);
  const height = $derived(innerHeight.current || 1);
  const size = $derived(photoSize(width, height));
  const frame = untrack(() => sim.photoView(flight.fraction));
  const course = frame[7];
  const floor = (x: number, z: number) => sim.photoFloor(flight.fraction, x, z);
  const initial = () =>
    portrait
      ? frameSubject([0, 0, 0], course, width / height)
      : flightCamera(frame);
  let camera = $state(untrack(initial));
  let free = $state(false);
  let speed = $state(defaultSpeed);
  let tab = $state<(typeof tabs)[number]>("Scene");
  let light = $state("Flight");
  let grid = $state(false);
  let hidden = $state(false);
  let jets = $state([editable(playerJet(frame, floor))]);
  let selected = $state(0);
  const jet = $derived(jets[selected]);
  const full = $derived(jets.length - 1 >= maxFighters);
  const hasAction = $derived(jets.length > 1 || jets[0].firing);
  let playing = $state(false);
  let time = $state(200);
  let effects = $state([...looks.Original]);
  let blur = $state(0);
  const lens = $derived(photoLens(camera));
  const scene = $derived(photoScene(jets, time));
  const subject = $derived(position(jet, time));
  const depth = $derived(project(camera, subject).depth);
  const focusDistance = $derived(!free && depth > 0 ? depth : camera.distance);
  const grade = $derived(Float32Array.of(...effects, focusDistance, blur));
  const keys = new Set<string>();
  let drag:
    | {
        id: number;
        x: number;
        y: number;
        moved: boolean;
        mode: "pan" | "orbit" | "look" | "jet";
      }
    | undefined;
  let hover = $state<{ index: number; x: number; y: number }>();
  let review = $state<{
    url: string;
    name: string;
    width: number;
    height: number;
  }>();
  let error = $state("");
  let pass = $state(0);
  const samples = 9;
  let settle = samples;

  $effect(() => {
    lens;
    scene;
    grade;
    settle = samples;
  });

  function togglePlay() {
    if (!hasAction) return;
    if (time >= 400) time = 0;
    playing = !playing;
  }
  function editable(initial: Fighter) {
    return { ...initial, initial };
  }
  function jetName(index: number) {
    return index === 0 ? "My jet" : `Fighter ${index}`;
  }
  function add() {
    if (full) return;
    playing = false;
    jets.push(
      editable(spawn(camera, jets, width / height, course, time, floor)),
    );
    selected = jets.length - 1;
    tab = "Scene";
  }
  function remove() {
    if (selected === 0) return;
    hover = undefined;
    jets.splice(selected, 1);
    selected = Math.min(selected, jets.length - 1);
    if (!hasAction) playing = false;
  }
  function resetJet() {
    playing = false;
    Object.assign(jet, jet.initial, { firing: jet.firing });
  }
  function fire() {
    jet.firing = !jet.firing;
    if (!hasAction) playing = false;
  }
  function focus() {
    camera = frameSubject(subject, jet.heading, width / height);
    free = false;
  }
  function resetView() {
    camera = initial();
    free = false;
    speed = defaultSpeed;
  }
  function wheel(e: WheelEvent) {
    e.preventDefault();
    hover = undefined;
    const unit = e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? height : 1;
    const delta = e.deltaY * unit;
    if (e.ctrlKey) speed = adjustSpeed(speed, delta);
    else camera.fov = clamp(camera.fov * Math.exp(delta * 0.0015), 10, 90);
  }
  function lighting(name: keyof typeof lights) {
    light = name;
    sim.setTime(lights[name], true);
    settle = samples;
  }
  function hit(e: PointerEvent) {
    const x = (e.clientX - width / 2) / height;
    const y = e.clientY / height - 0.5;
    return pickJet(
      camera,
      jets,
      time,
      x,
      y,
      (e.pointerType === "touch" ? 20 : 10) / height,
    );
  }
  function moveJet(dx: number, dy: number) {
    if (depth <= 0) return;
    playing = false;
    place(jet, shift(camera, subject, depth, dx, dy), time);
  }
  function pointerDown(e: PointerEvent & { currentTarget: HTMLElement }) {
    if (drag) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    hover = undefined;
    let mode: "look" | "pan" | "jet" | "orbit";
    if (e.button === 2 || e.altKey) mode = "look";
    else if (e.button !== 0 || e.shiftKey) mode = "pan";
    else {
      const target = hit(e);
      mode = free ? "look" : "orbit";
      if (target >= 0) {
        mode = "jet";
        playing = false;
        selected = target;
        tab = "Scene";
      }
    }
    drag = { id: e.pointerId, x: e.clientX, y: e.clientY, mode, moved: false };
  }
  function pointerMove(e: PointerEvent) {
    if (!drag) {
      const index = hit(e);
      hover =
        index < 0 || e.shiftKey || e.altKey
          ? undefined
          : { index, x: e.clientX, y: e.clientY };
      return;
    }
    if (drag.id !== e.pointerId) return;
    const dx = (e.clientX - drag.x) / height;
    const dy = (e.clientY - drag.y) / height;
    if (!dx && !dy) return;
    drag.moved = true;
    drag.x = e.clientX;
    drag.y = e.clientY;
    if (drag.mode === "jet") {
      moveJet(dx, dy);
    } else if (drag.mode === "pan") {
      camera.eye = shift(camera, camera.eye, focusDistance, -dx, -dy);
    } else if (drag.mode === "look" || free) {
      free = true;
      orbit(camera, dx, dy, true);
    } else {
      orbit(camera, dx, dy, false, subject);
    }
  }
  function stop() {
    playing = false;
    keys.clear();
    drag = undefined;
    hover = undefined;
  }
  function renderPhoto() {
    stop();
    error = "";
    hidden = false;
    pass = 0;
    capture = { ...size };
  }
  function back() {
    if (hidden) hidden = false;
    else if (review) {
      URL.revokeObjectURL(review.url);
      review = undefined;
      settle = samples;
    } else if (capture) {
      capture = undefined;
    } else {
      if (light !== "Flight") lighting("Flight");
      onclose();
    }
  }
  onDestroy(() => {
    if (review) URL.revokeObjectURL(review.url);
  });

  function keyDown(e: KeyboardEvent) {
    if (e.isComposing || e.ctrlKey || e.metaKey || e.altKey) return;
    hover = undefined;
    if (e.code === "Escape" || actionFor(e) === "photo") {
      e.preventDefault();
      if (!e.repeat) back();
      return;
    }
    if (capture) return;
    if (e.code === "KeyU" && !e.repeat) hidden = !hidden;
    if (review) return;
    if (e.code.startsWith("Arrow") && !(e.target instanceof HTMLInputElement)) {
      e.preventDefault();
      const step = (e.shiftKey ? 12 : 2) / height;
      moveJet(
        step * (+(e.code === "ArrowRight") - +(e.code === "ArrowLeft")),
        step * (+(e.code === "ArrowDown") - +(e.code === "ArrowUp")),
      );
      return;
    }
    if (
      [
        "KeyW",
        "KeyA",
        "KeyS",
        "KeyD",
        "KeyQ",
        "KeyE",
        "ShiftLeft",
        "ShiftRight",
      ].includes(e.code)
    ) {
      keys.add(e.code);
      return;
    }
    if (
      e.repeat ||
      (e.target instanceof HTMLButtonElement &&
        e.target.matches(":focus-visible") &&
        (e.code === "Space" || e.code === "Enter"))
    )
      return;
    switch (e.code) {
      case "Space":
        togglePlay();
        break;
      case "KeyF":
        fire();
        break;
      case "KeyN":
        add();
        break;
      case "KeyC":
        focus();
        break;
      case "KeyR":
        resetJet();
        break;
      case "KeyG":
        grid = !grid;
        break;
      case "Delete":
      case "Backspace":
        remove();
        break;
      case "Enter":
        renderPhoto();
        break;
      default:
        return;
    }
    e.preventDefault();
  }

  export function tick(dt: number, dirty: boolean) {
    if (review || (capture && pass === samples)) return;
    if (!capture) {
      if (playing) {
        time = Math.min(400, time + dt * 100);
        if (time >= 400) playing = false;
      }
      const moved = fly(camera, keys, dt, speed);
      if (moved) {
        free = true;
        hover = undefined;
      }
      if (dirty || moved || playing) settle = samples;
      if (!settle) return;
      settle--;
    }
    const eye = camera.eye;
    eye[1] = Math.max(eye[1], floor(eye[0], eye[2]) + 0.65);
    if (!sim.photoFrame(flight.surfaces, flight.fraction, lens, scene, grade)) {
      if (capture) {
        capture = undefined;
        error = "Render interrupted. Try again.";
      }
      return;
    }
    if (!capture || ++pass !== samples) return;
    const target = capture;
    canvas.toBlob((blob) => {
      if (capture !== target) return;
      capture = undefined;
      if (!blob) {
        error = "Couldn’t create the PNG. Try again.";
        return;
      }
      review = {
        ...target,
        url: URL.createObjectURL(blob),
        name: `Vector-${new Date().toISOString().replace(/[:.]/g, "-")}.png`,
      };
    }, "image/png");
  }
</script>

<svelte:window
  onkeydown={keyDown}
  onmousedown={(e) => {
    if (e.target instanceof Element && e.target.closest("button")) {
      if (document.activeElement instanceof HTMLInputElement)
        document.activeElement.blur();
      e.preventDefault();
    }
  }}
  onkeyup={(e) => keys.delete(e.code)}
  onblur={stop}
/>

{#if review}
  <img src={review.url} alt="Rendered flight" />
  {#if !hidden}
    <div class="tray glass">
      <button onclick={back}><ArrowLeft />Edit</button>
      <span>Epic · {review.width} × {review.height}</span>
      <a class="primary" href={review.url} download={review.name}>
        <Download />Save PNG
      </a>
    </div>
  {/if}
{:else if capture}
  <div class="tray glass" role="status">
    <Aperture />
    {pass === samples ? "Creating PNG…" : "Rendering Epic…"}
    <progress value={pass} max={samples} aria-label="Rendering photo"
    ></progress>
    <button class="icon" title="Cancel render (Esc)" onclick={back}>
      <X />
    </button>
  </div>
{:else}
  <div
    class={["finder", { hover }]}
    role="presentation"
    onpointerdown={pointerDown}
    onpointermove={pointerMove}
    onpointerleave={() => (hover = undefined)}
    onpointerup={(e) => {
      if (drag?.id === e.pointerId && !drag.moved) hidden = false;
    }}
    onlostpointercapture={() => (drag = undefined)}
    oncontextmenu={(e) => e.preventDefault()}
    onwheel={wheel}
  ></div>
  {#if !hidden}
    {#if grid}<div class="grid"></div>{/if}
    {#if hover}
      <div
        class="grab-label glass"
        style:left="{Math.min(hover.x + 16, width - 108)}px"
        style:top="{Math.max(hover.y - 38, 6)}px"
      >
        <Move size={14} />{jetName(hover.index)}
      </div>
    {/if}
    <section class="studio glass" aria-label="Photo mode">
      <header>
        <Aperture />
        <h2>Photo mode</h2>
        <button
          class="icon"
          title="Rule of thirds (G)"
          aria-pressed={grid}
          onclick={() => (grid = !grid)}
        >
          <Grid3X3 />
        </button>
        <button
          class="icon"
          title="Hide controls (U)"
          onclick={() => (hidden = true)}
        >
          <EyeOff />
        </button>
        <button class="icon" title="Exit photo mode (Esc)" onclick={back}>
          <X />
        </button>
      </header>
      <div class="tabs">
        {#each tabs as name}
          <button aria-pressed={tab === name} onclick={() => (tab = name)}>
            {name}
          </button>
        {/each}
      </div>
      <div class="tools">
        {#if tab === "Scene"}
          <div class="row">
            <h3>Aircraft</h3>
            <button
              class="add"
              disabled={full}
              title="Add fighter (N)"
              onclick={add}
            >
              <Plus />Add fighter
            </button>
          </div>
          <div class="row roster" role="group" aria-label="Select aircraft">
            {#each jets as fighter, i}
              <button
                title={jetName(i)}
                class={{ armed: fighter.firing }}
                aria-pressed={i === selected}
                onclick={() => (selected = i)}
              >
                {i || "My jet"}
              </button>
            {/each}
            {#if selected !== 0}
              <button
                class="icon remove"
                title="Remove fighter (Delete)"
                onclick={remove}
              >
                <Trash2 />
              </button>
            {/if}
          </div>
          <p class="move-note">
            {free
              ? "Free camera. Press C to orbit this jet again."
              : "Drag a jet to move it, or the sky to orbit."}
          </p>
          <div class="row actions">
            <button title="Frame selected jet (C)" onclick={focus}>
              <Focus />Frame
            </button>
            <button
              title="Fire cannon (F)"
              aria-pressed={jet.firing}
              onclick={fire}
            >
              <Crosshair />Fire cannon
            </button>
          </div>
          <label>
            Distance <output>
              {depth > 0 ? Math.round(depth) + " m" : "Behind camera"}
            </output>
            <input
              type="range"
              min="10"
              max={Math.max(180, Math.ceil(depth))}
              value={Math.round(depth)}
              disabled={depth <= 0}
              oninput={(e) => {
                playing = false;
                setDepth(camera, jet, time, +e.currentTarget.value);
              }}
            />
          </label>
          {#each angles as angle}
            {const limit = $derived(angle === "pitch" ? 90 : 180)}
            <label>
              {angle[0].toUpperCase() + angle.slice(1)}
              <output>{Math.round(jet[angle])}°</output>
              <input
                type="range"
                min={-limit}
                max={limit}
                value={jet[angle]}
                oninput={(e) => {
                  playing = false;
                  place(jet, subject, time);
                  jet[angle] = +e.currentTarget.value;
                }}
              />
            </label>
          {/each}
          <div class="row precision">
            <p>Arrow keys to nudge</p>
            <button title="Reset selected jet (R)" onclick={resetJet}>
              <RotateCcw />Reset jet
            </button>
          </div>
        {:else if tab === "Camera"}
          <label>
            Field of view <output>{Math.round(camera.fov)}°</output>
            <input type="range" min="10" max="90" bind:value={camera.fov} />
          </label>
          <label>
            Camera roll <output>{Math.round(camera.bank)}°</output>
            <input type="range" min="-180" max="180" bind:value={camera.bank} />
          </label>
          <label>
            Depth blur <output>{blur}%</output>
            <input type="range" min="0" max="100" bind:value={blur} />
          </label>
          {#if blur && free}
            <label>
              Focus distance <output>{Math.round(camera.distance)} m</output>
              <input
                type="range"
                min="0"
                max="4.68"
                step="0.01"
                value={Math.log10(camera.distance)}
                oninput={(e) =>
                  (camera.distance = 10 ** +e.currentTarget.value)}
              />
            </label>
          {:else if blur}
            <p class="focus">
              Focus: {jetName(selected)}
            </p>
          {/if}
          <h3>Lighting</h3>
          <div class="row lights">
            {#each Object.keys(lights) as name}
              <button
                aria-pressed={light === name}
                onclick={() => lighting(name as keyof typeof lights)}
              >
                {name}
              </button>
            {/each}
          </div>
          <div class="row actions">
            <button onclick={focus}><Focus />Frame jet</button>
            <button onclick={resetView}>
              <RotateCcw />Reset view
            </button>
          </div>
          <p>Right-drag to look around. Shift-drag to pan.</p>
        {:else}
          <div class="row looks">
            {#each Object.entries(looks) as [name, values]}
              <button
                aria-pressed={values.every((v, i) => v === effects[i])}
                onclick={() => (effects = [...values])}
              >
                {name}
              </button>
            {/each}
          </div>
          {#each adjustments as [name, min, max, step, unit], i}
            <label>
              {name} <output>{effects[i]}{unit}</output>
              <input type="range" {min} {max} {step} bind:value={effects[i]} />
            </label>
          {/each}
        {/if}
      </div>
      {#if hasAction}
        <div class="timeline">
          <button
            class="icon"
            title={playing ? "Pause action (Space)" : "Play action (Space)"}
            onclick={togglePlay}
          >
            {#if playing}<Pause fill="currentColor" />{:else}<Play
                fill="currentColor"
              />{/if}
          </button>
          <label>
            {playing ? "Slow motion · 0.1×" : "Action paused"}
            <output>{Math.round(time)} ms</output>
            <input
              type="range"
              min="0"
              max="400"
              aria-label="Action time"
              bind:value={time}
              oninput={() => (playing = false)}
            />
          </label>
        </div>
      {/if}
      <footer>
        <button class="primary" onclick={renderPhoto}>
          <Camera />Render photo <kbd>Enter</kbd>
        </button>
        <small>Epic · {size.width} × {size.height} · PNG</small>
        {#if error}<p role="alert">{error}</p>{/if}
      </footer>
    </section>
    <div class="tips">
      <span><kbd>WASD</kbd> Fly</span>
      <span><kbd>Q / E</kbd> Down / up</span>
      <span><kbd>Right drag</kbd> Look</span>
      <span>
        <kbd>Ctrl + scroll</kbd> <output>{+speed.toFixed(1)} m/s</output>
      </span>
      <span><kbd>Shift</kbd> 2×</span>
      <span><kbd>Scroll</kbd> Zoom</span>
      <span><kbd>U</kbd> Hide</span>
    </div>
  {/if}
{/if}

<style>
  .finder,
  img,
  .grid {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .finder {
    cursor: grab;
    touch-action: none;
  }
  .finder:active {
    cursor: grabbing;
  }
  .finder.hover {
    cursor: move;
  }
  .grab-label {
    position: fixed;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 9px;
    font-size: 12px;
    border-radius: 3px;
    color: var(--accent);
    pointer-events: none;
  }
  img {
    object-fit: contain;
    background: #060d13;
  }
  .grid {
    pointer-events: none;
    background:
      linear-gradient(90deg, transparent calc(100% - 1px), #ffffff61 0) 0 0 /
        calc(100% / 3) 100%,
      linear-gradient(transparent calc(100% - 1px), #ffffff61 0) 0 0 / 100%
        calc(100% / 3);
  }
  .glass {
    background: #09131dec;
    box-shadow: 0 6px 24px #03112633;
  }
  .studio {
    position: fixed;
    top: var(--edge);
    left: var(--edge);
    width: min(280px, calc(100vw - 2 * var(--edge)));
    max-height: calc(100dvh - 2 * var(--edge));
    display: flex;
    flex-direction: column;
    font-size: 13px;
    box-sizing: border-box;
    overflow: auto;
  }
  header,
  .row,
  .tabs,
  .timeline,
  .tips,
  .tray,
  a {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  header {
    padding: 12px 10px 8px 15px;
    gap: 3px;
  }
  header > :global(svg) {
    color: var(--amber);
    width: 20px;
    margin-right: 5px;
  }
  h2 {
    font-size: 21px;
    margin-right: auto;
  }
  h3 {
    font: 600 12px system-ui;
    margin-right: auto;
  }
  .studio button,
  .tray button,
  a {
    height: 33px;
    padding: 0 9px;
    gap: 6px;
    font-size: 13px;
  }
  .studio button :global(svg) {
    width: 15px;
    height: 15px;
  }
  button.icon {
    background: none;
    border-color: transparent;
    width: 30px;
    padding: 0;
    color: #d3e1ed;
  }
  button.icon:hover,
  .tabs button:hover {
    background: #ffffff17;
  }
  button:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .tabs {
    padding: 0 14px;
    border-bottom: var(--border);
  }
  .tabs button {
    flex: 1;
    background: transparent;
    color: var(--muted);
    border: none;
    border-radius: 0;
    border-bottom: 2px solid transparent;
    height: 37px;
  }
  .tabs [aria-pressed="true"] {
    color: white;
    border-color: var(--amber);
  }
  .tools {
    padding: 14px 15px;
    min-height: 110px;
    overflow-y: auto;
  }
  .focus {
    margin-bottom: 12px;
  }
  .row [aria-pressed="true"],
  .icon[aria-pressed="true"] {
    color: var(--accent);
    background: #6fcbff1c;
    border-color: #6fcbff80;
  }
  .add {
    color: var(--accent);
  }
  .roster {
    margin-top: 10px;
    gap: 5px;
  }
  .roster button {
    min-width: 32px;
    height: 30px;
    position: relative;
  }
  .armed::after {
    content: "";
    width: 4px;
    height: 4px;
    border-radius: 50%;
    position: absolute;
    top: 3px;
    right: 3px;
    background: var(--amber);
  }
  .remove {
    margin-left: auto;
  }
  .remove:hover {
    color: var(--danger);
  }
  .move-note {
    margin-top: 9px;
  }
  .precision {
    justify-content: space-between;
  }
  .actions {
    margin: 10px 0 14px;
  }
  .actions button {
    flex: 1 0 auto;
  }
  .actions [aria-pressed="true"] {
    color: var(--amber);
    background: #ffb23e19;
    border-color: #ffb23e88;
  }
  p {
    margin: 0;
    font-size: 12px;
    color: var(--muted);
    line-height: 1.5;
  }
  label {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    margin-bottom: 5px;
    cursor: pointer;
    font-size: 12px;
  }
  output {
    color: var(--accent);
  }
  input[type="range"] {
    grid-column: span 2;
    width: 100%;
    height: 20px;
    margin: 0;
    appearance: none;
    background: linear-gradient(#526474, #526474) center / 100% 3px no-repeat;
    cursor: pointer;
    accent-color: var(--amber);
  }
  input::-webkit-slider-thumb {
    appearance: none;
    width: 10px;
    height: 14px;
    background: var(--amber);
    border-radius: 2px;
  }
  .looks,
  .lights {
    gap: 3px;
    margin: 0 0 15px;
  }
  .lights {
    margin-top: 8px;
  }
  .looks button,
  .lights button {
    flex: auto;
    font-size: 11px;
    padding: 0 4px;
  }
  .timeline {
    padding: 12px 15px 0;
    border-top: var(--border);
    gap: 10px;
  }
  .timeline button {
    background: #ffffff14;
    border: var(--border);
    width: 34px;
  }
  .timeline label {
    flex: 1;
    margin: 0;
  }
  footer {
    padding: 12px 15px 14px;
    text-align: center;
  }
  footer .primary {
    width: 100%;
    font-size: 14px;
    height: 39px;
    gap: 10px;
  }
  small {
    display: block;
    margin-top: 9px;
    color: var(--muted);
    font-size: 11px;
  }
  .tray {
    position: fixed;
    bottom: var(--edge);
    left: 50%;
    transform: translateX(-50%);
    padding: 10px;
    gap: 15px;
    white-space: nowrap;
  }
  progress {
    width: 80px;
    accent-color: var(--amber);
  }
  a {
    text-decoration: none;
    border-radius: 3px;
  }
  .tips {
    position: fixed;
    bottom: var(--edge);
    right: var(--edge);
    padding: 10px 14px;
    border-radius: 3px;
    background: #07111dde;
    gap: 14px;
    flex-wrap: wrap;
    max-width: calc(100vw - 380px);
    white-space: nowrap;
    font-size: 12px;
    pointer-events: none;
  }
  kbd {
    font-size: 12px;
    margin-right: 2px;
  }
  @media (max-width: 970px) {
    .tips {
      gap: 10px;
    }
  }
  @media (max-width: 640px), (max-height: 620px) {
    header {
      padding-block: 5px;
    }
    .tabs button {
      height: 30px;
    }
    .tools {
      padding-block: 10px;
    }
    .timeline {
      padding-top: 6px;
    }
    footer {
      padding-block: 6px 10px;
    }
    small {
      margin-top: 5px;
    }
  }
  @media (max-width: 640px) {
    .tips {
      display: none;
    }
    .studio {
      top: auto;
      bottom: var(--edge);
      width: calc(100vw - 2 * var(--edge));
      max-height: 42dvh;
    }
    .tray {
      gap: 6px;
      font-size: 12px;
      padding: 6px;
    }
  }
</style>
