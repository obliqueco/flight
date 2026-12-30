<script lang="ts">
  import { label, type Action } from "./controls";
  import {
    ballLine,
    ballRadius,
    cardinals,
    groundPath,
    project,
    ticks,
    type HudState,
  } from "./hud";

  let {
    hud,
    disabled,
    onaction,
  }: {
    hud: HudState;
    disabled: boolean;
    onaction: (action: Action) => void;
  } = $props();

  const rotationSpeed = 155;
  const knotPixels = 1.5;
  const footPixels = 0.15;
  const degreePixels = 3.4;
  const middle = 95;
  const range = (from: number, to: number, step: number) =>
    Array.from({ length: (to - from) / step + 1 }, (_, i) => from + i * step);
  const meridians = range(0, 315, 45).map((bearing) =>
    range(-80, 80, 10).map((elevation) => [bearing, elevation] as const),
  );
  const parallels = [-60, -30, 30, 60].map((elevation) =>
    range(0, 360, 10).map((bearing) => [bearing, elevation] as const),
  );
  const loads = [0, 3, 6, 9];

  const speed = $derived(Math.round(hud.speed));
  const altitude = $derived(Math.round(hud.altitude));
  const heading = $derived(Math.round(hud.heading) % 360);
  const throttle = $derived(Math.round(hud.throttle));
  const climb = $derived(Math.round(hud.climb / 10) * 10 || 0);
  const restarting = $derived(hud.ignition !== "normal");
  const burner = $derived(!restarting && throttle > 50);
  const grid = $derived(
    [...meridians, ...parallels]
      .map((line) => ballLine(line, hud.heading, hud.pitch))
      .join(""),
  );
  const ladder = $derived(
    ticks(hud.pitch, 45, 10)
      .filter((e) => e && Math.abs(e) < 90)
      .map((elevation) => {
        const width =
          (elevation % 30 ? 7 : 13) / Math.cos((elevation * Math.PI) / 180);
        return {
          elevation,
          path: ballLine(
            [-1, -0.5, 0, 0.5, 1].map(
              (i) => [hud.heading + i * width, elevation] as const,
            ),
            hud.heading,
            hud.pitch,
          ),
          text: project(hud.heading + width, elevation, hud.heading, hud.pitch),
        };
      }),
  );
  const bearings = $derived(
    range(0, 315, 45)
      .map((bearing) => ({
        name: bearing % 90 ? String(bearing) : cardinals[bearing / 45],
        ...project(bearing, 0, hud.heading, hud.pitch),
      }))
      .filter(({ depth }) => depth > 0.4),
  );
  const prograde = $derived({
    x: ballRadius * Math.sin((hud.beta * Math.PI) / 180),
    y: ballRadius * Math.sin((hud.alpha * Math.PI) / 180),
  });
  const trendEnd = $derived(
    Math.max(20, Math.min(152, middle - hud.trend * 5 * knotPixels)),
  );
  const climbY = $derived(
    middle -
      Math.sign(hud.climb) *
        Math.min(1, Math.sqrt(Math.abs(hud.climb) / 20000)) *
        70,
  );
  const flapMode = $derived(
    hud.flapCommand < 0
      ? "Auto"
      : hud.flapCommand
        ? "Set " + hud.flapCommand * 20 + "°"
        : "Up",
  );
  const gearState = $derived(
    hud.gearDown
      ? hud.gear === 1
        ? "Down"
        : "Extending"
      : hud.gear > 0
        ? "Retracting"
        : "Up",
  );
  const gearLight = $derived(
    gearState === "Down" ? "on" : gearState === "Up" ? "" : "transit",
  );

  // Gauge arcs run bottom to top. Side -1 is left, 1 is right.
  function onArc(fraction: number, radius: number, side: number) {
    const angle = ((fraction - 0.5) * Math.PI) / 2;
    return [
      side * radius * Math.cos(angle),
      -radius * Math.sin(angle),
    ] as const;
  }
  const loadFraction = (g: number) => Math.max(0, Math.min(1, (g + 3) / 12));
</script>

<svg
  class="compass"
  viewBox="0 0 380 52"
  role="img"
  aria-label="Heading {heading} degrees"
>
  <defs>
    <linearGradient id="compass-fade">
      <stop offset="0" stop-color="#fff" stop-opacity="0" />
      <stop offset=".18" stop-color="#fff" />
      <stop offset=".82" stop-color="#fff" />
      <stop offset="1" stop-color="#fff" stop-opacity="0" />
    </linearGradient>
    <mask id="compass-mask">
      <rect width="380" height="52" fill="url(#compass-fade)" />
    </mask>
  </defs>
  <g mask="url(#compass-mask)">
    <rect class="panel" y="0" width="380" height="32" />
    {#each ticks(hud.heading, 55, 5) as bearing (bearing)}
      {const x = $derived(190 + (bearing - hud.heading) * degreePixels)}
      {const named = $derived((bearing + 360) % 360)}
      <path class="tick" d="M{x} 32v{bearing % 10 ? -4 : -8}" />
      {#if named % 30 === 0 || named % 45 === 0}
        <text
          class={{ minor: named % 45 !== 0 }}
          {x}
          y="18"
          text-anchor="middle"
        >
          {named % 45 ? String(named).padStart(3, "0") : cardinals[named / 45]}
        </text>
      {/if}
    {/each}
    {#if hud.moving}
      {const drift = $derived(((hud.track - hud.heading + 540) % 360) - 180)}
      <path
        class="track"
        d="M{190 + drift * degreePixels} 26l5 6l-5 6l-5 -6z"
      />
    {/if}
  </g>
  <path class="readout" d="M190 25l7 6h19v20h-52v-20h19z" />
  <text class="value" x="190" y="47" text-anchor="middle">
    {String(heading).padStart(3, "0")}
  </text>
</svg>

<div class="systems" role="group" aria-label="Aircraft systems">
  <button
    disabled={disabled || hud.onGround}
    title="Landing gear (L)"
    onclick={() => onaction("gear")}
  >
    <span class="legs" aria-hidden="true">
      <i class={hud.faults & 8 ? "failed" : gearLight}></i><i class={gearLight}></i><i class={gearLight}
      ></i>
    </span>
    <span class="name">Gear</span>
    <b class={hud.faults & 8 ? "transit" : gearLight}>{hud.faults & 8 && hud.gear === 1 ? "Mains only" : gearState}</b>
    <kbd>{label("gear")}</kbd>
  </button>
  <button {disabled} title="Cycle flaps (F)" onclick={() => onaction("flaps")}>
    <i class={hud.flap > 0.5 ? "on" : ""} aria-hidden="true"></i>
    <span class="name">Flaps <small>{flapMode}</small></span>
    <b class={hud.flap > 0.5 ? "on" : ""}>{Math.round(hud.flap)}°</b>
    <kbd>{label("flaps")}</kbd>
  </button>
  <button
    {disabled}
    title="Air brake (B)"
    aria-pressed={hud.airBrakeOut}
    onclick={() => onaction("airBrake")}
  >
    <i class={hud.airBrake > 0.5 ? "transit" : ""} aria-hidden="true"></i>
    <span class="name">Air brake</span>
    <b class={hud.airBrake > 0.5 ? "transit" : ""}>
      {hud.airBrake > 0.5 ? Math.round(hud.airBrake) + "°" : "In"}
    </b>
    <kbd>{label("airBrake")}</kbd>
  </button>
  <div title="Hold X for wheel brakes">
    <i class={hud.wheelBrake ? "transit" : ""} aria-hidden="true"></i>
    <span class="name">Wheels</span>
    <b class={hud.wheelBrake ? "transit" : ""}>
      {hud.wheelBrake ? "Brake" : "Free"}
    </b>
    <kbd>{label("brakes")}</kbd>
  </div>
</div>

<div class="instruments" role="group" aria-label="Flight instruments">
  <svg
    class="tape"
    viewBox="0 0 92 190"
    role="img"
    aria-label="True airspeed {Math.round(hud.airspeed)} knots, ground speed {Math.round(hud.groundSpeed)} knots"
  >
    <defs>
      <clipPath id="speed-clip">
        <rect y="18" width="92" height="136" />
      </clipPath>
    </defs>
    <rect class="panel" width="92" height="190" rx="3" />
    <text class="caption" x="10" y="13">{hud.onGround ? "GS" : "TAS"}</text>
    <text class="caption" x="82" y="13" text-anchor="end">KT</text>
    <g clip-path="url(#speed-clip)">
      {#each ticks(hud.speed, 55, 10) as value (value)}
        {#if value >= 0}
          {const y = $derived(middle - (value - hud.speed) * knotPixels)}
          <path class="tick" d="M92 {y}h{value % 20 ? -6 : -10}" />
          {#if value % 20 === 0}
            <text class="scale" x="76" y={y + 4.5} text-anchor="end">
              {value}
            </text>
          {/if}
        {/if}
      {/each}
      {#if hud.gearDown}
        {const y = $derived(middle - (rotationSpeed - hud.speed) * knotPixels)}
        <path class="bug" d="M92 {y}l-7 -5v10z" />
        <text class="bug" x="10" y={y + 3.5}>VR</text>
      {/if}
      {#if Math.abs(hud.trend) > 1}
        <path class="trend" d="M88.5 {middle}V{trendEnd}" />
      {/if}
    </g>
    <path class="readout" d="M4 81h70v8l8 6l-8 6v8H4z" />
    <text class="value" x="69" y="102.5" text-anchor="end">{speed}</text>
    <path class="rule" d="M0 18H92M0 154H92M0 172H92" />
    <text class="caption" x="10" y="167">{hud.onGround ? "TAS" : "GS"}</text>
    <text class="foot" x="82" y="167" text-anchor="end">
      {Math.round(hud.onGround ? hud.airspeed : hud.groundSpeed)}
    </text>
    <text class="caption" x="10" y="185">Δ KT/S</text>
    <text class="foot" x="82" y="185" text-anchor="end">
      {hud.trend.toFixed(1).replace("-0.0", "0.0")}
    </text>
  </svg>

  <svg
    class="ball"
    viewBox="-118 -94 236 188"
    role="img"
    aria-label="Attitude: pitch {Math.round(hud.pitch)}, bank {Math.round(
      hud.bank,
    )} degrees. Throttle {throttle} percent. Load {hud.load.toFixed(1)} g."
  >
    <defs>
      <clipPath id="ball-clip"><circle r={ballRadius} /></clipPath>
      <radialGradient id="ball-shade" cx=".5" cy=".4" r=".62">
        <stop offset=".55" stop-color="#001018" stop-opacity="0" />
        <stop offset="1" stop-color="#001018" stop-opacity=".62" />
      </radialGradient>
      <linearGradient id="ball-sky" x2="0" y2="1">
        <stop offset="0" stop-color="#2463a8" />
        <stop offset="1" stop-color="#4c9bd8" />
      </linearGradient>
      <linearGradient id="ball-ground" x2="0" y2="1">
        <stop offset="0" stop-color="#9a5e2f" />
        <stop offset="1" stop-color="#5d3519" />
      </linearGradient>
    </defs>
    <circle class="bezel" r="90" />
    <g clip-path="url(#ball-clip)">
      <g transform="rotate({-hud.bank})">
        <circle r={ballRadius} fill="url(#ball-sky)" />
        <path d={groundPath(hud.pitch)} fill="url(#ball-ground)" />
        <path class="grid" d={grid} />
        <path
          class="horizon"
          d={ballLine(
            range(-90, 90, 10).map((a) => [hud.heading + a, 0] as const),
            hud.heading,
            hud.pitch,
          )}
        />
        {#each ladder as { elevation, path, text } (elevation)}
          <path class="ladder" d={path} />
          <text class="pitch" x={text.x + 3} y={text.y + 2.5}>
            {Math.abs(elevation)}
          </text>
        {/each}
        {#each bearings as { name, x, y } (name)}
          <text class="bearing" {x} y={y + 10} text-anchor="middle">
            {name}
          </text>
        {/each}
      </g>
      <circle r={ballRadius} fill="url(#ball-shade)" />
      {#if hud.speed > 20 && Math.hypot(prograde.x, prograde.y) < ballRadius}
        <g
          class="prograde"
          transform="translate({prograde.x} {prograde.y})"
          aria-hidden="true"
        >
          <circle r="6" />
          <path d="M-6 0h-6M6 0h6M0 -6v-5" />
        </g>
      {/if}
    </g>
    <g class="bank">
      {#each [-60, -45, -30, -20, -10, 0, 10, 20, 30, 45, 60] as angle}
        <path d="M0 -78V{angle % 30 ? -82 : -86}" transform="rotate({angle})" />
      {/each}
      <path
        class="pointer"
        d="M0 -77l-5 9h10z"
        transform="rotate({-hud.bank})"
      />
    </g>
    <path class="wings" d="M-40 0H-17L0 11L17 0H40" />
    <circle class="nose" r="1.8" />

    {#each [-1, 1] as side}
      {const [x0, y0] = $derived(onArc(0, 100, side))}
      {const [x1, y1] = $derived(onArc(1, 100, side))}
      <path
        class="groove"
        d="M{x0} {y0}A100 100 0 0 {side < 0 ? 1 : 0} {x1} {y1}"
      />
      {#if side < 0}
        <path
          class={["power", { burner }]}
          d="M{x0} {y0}A100 100 0 0 1 {x1} {y1}"
          pathLength="100"
          stroke-dasharray="{restarting ? hud.coreRpm : hud.throttle} 101"
        />
      {/if}
    {/each}
    {#each [0, 0.25, 0.5, 0.75, 1] as fraction}
      {const [x0, y0] = $derived(onArc(fraction, 105, -1))}
      {const [x1, y1] = $derived(
        onArc(fraction, fraction === 0.5 ? 113 : 110, -1),
      )}
      <path
        class={["mark", { afterburner: fraction >= 0.5 }]}
        d="M{x0} {y0}L{x1} {y1}"
      />
    {/each}
    {#each loads as g}
      {const [x0, y0] = $derived(onArc(loadFraction(g), 105, 1))}
      {const [x1, y1] = $derived(onArc(loadFraction(g), 109, 1))}
      {const [tx, ty] = $derived(onArc(loadFraction(g), 114, 1))}
      <path class="mark" d="M{x0} {y0}L{x1} {y1}" />
      <text class="load" x={tx} y={ty + 3} text-anchor="middle">{g}</text>
    {/each}
    <path
      class={["needle", { high: hud.load > 7 || hud.load < -1 }]}
      d="M104 0L96 0"
      transform="rotate({(0.5 - loadFraction(hud.load)) * 90})"
    />
    <text class="caption" x="-116" y="78">{restarting ? "N2" : burner ? "A/B" : "THR"}</text>
    <text class={["gauge", { burner }]} x="-116" y="92">{restarting ? Math.round(hud.coreRpm) : throttle}%</text>
    <text class="caption" x="116" y="78" text-anchor="end">LOAD</text>
    <text class="gauge" x="116" y="92" text-anchor="end">
      {hud.load.toFixed(1)} G
    </text>
  </svg>

  <svg
    class="tape"
    viewBox="0 0 92 190"
    role="img"
    aria-label="Altitude {altitude} feet, climbing {climb} feet per minute"
  >
    <defs>
      <clipPath id="altitude-clip">
        <rect y="18" width="92" height="154" />
      </clipPath>
    </defs>
    <rect class="panel" width="92" height="190" rx="3" />
    <text class="caption" x="10" y="13">ALT</text>
    <text class="caption" x="82" y="13" text-anchor="end">FT MSL</text>
    <g clip-path="url(#altitude-clip)">
      <rect
        class="surface"
        y={middle + hud.clearance * footPixels}
        width="78"
        height="190"
      />
      {#each ticks(hud.altitude, 540, 100) as value (value)}
        {const y = $derived(middle - (value - hud.altitude) * footPixels)}
        <path class="tick" d="M0 {y}h{value % 200 ? 6 : 10}" />
        {#if value >= 0 && value % 200 === 0}
          <text class="scale" x="15" y={y + 4.5}>{value}</text>
        {/if}
      {/each}
    </g>
    <path class="rule" d="M78 18V172" />
    <path class="climb" d="M85 {middle}V{climbY}" />
    <path class="tick" d="M80 25h10M80 95h10M80 165h10M82 60h6M82 130h6" />
    <path class="readout" d="M90 81H18v8l-8 6l8 6v8H90z" />
    <text class="value" x="86" y="102.5" text-anchor="end">
      {altitude.toLocaleString("en-US")}
    </text>
    <path class="rule" d="M0 18H92M0 172H92" />
    <text class="caption" x="10" y="185">V/S</text>
    <text class="foot" x="82" y="185" text-anchor="end">
      {climb > 0 ? "+" : ""}{climb.toLocaleString("en-US")}
    </text>
  </svg>
</div>

<dl class="data">
  <div>
    <dt>Above ground</dt>
    <dd>
      {Math.round(hud.clearance).toLocaleString("en-US")}<small>ft</small>
    </dd>
  </div>
  <div>
    <dt>Angle of attack</dt>
    <dd>
      {hud.speed > 20
        ? hud.alpha.toFixed(1).replace("-0.0", "0.0")
        : "–"}<small>deg</small>
    </dd>
  </div>
  <div>
    <dt>Net thrust</dt>
    <dd>{hud.thrust.toFixed(1).replace("-0.0", "0.0")}<small>kN</small></dd>
  </div>
  <div>
    <dt>Wind</dt>
    <dd>
      {#if hud.windKnots >= 0.5}
        <svg
          viewBox="-8 -8 16 16"
          role="img"
          aria-label="From {cardinals[Math.round(hud.windFrom / 45) % 8]}"
          style:transform="rotate({hud.windFrom - hud.heading + 180}deg)"
        >
          <path d="M0 -7L4 1H1V7H-1V1H-4Z" />
        </svg>
        {Math.round(hud.windKnots)}<small>kt</small>
      {:else}
        Calm
      {/if}
    </dd>
  </div>
</dl>

<style>
  .compass,
  .instruments,
  .systems,
  .data {
    position: fixed;
  }
  svg {
    font-family: var(--instrument);
    fill: none;
    stroke-width: 1.5;
    overflow: visible;
  }
  text {
    fill: white;
    stroke: none;
  }
  .panel {
    fill: var(--panel);
  }
  .tick,
  .rule {
    stroke: #ffffff8c;
  }
  .rule {
    stroke: var(--line);
    stroke-width: 1;
  }
  .readout {
    fill: #05090d;
    stroke: #ffffffb3;
    stroke-width: 1;
  }
  .value {
    font-size: 20px;
  }
  .caption {
    font-size: 10px;
    fill: var(--muted);
    letter-spacing: 0.04em;
  }
  .scale {
    font-size: 13px;
    fill: #d7e2ea;
  }
  .foot {
    font-size: 13px;
  }

  .compass {
    top: 16px;
    left: 50%;
    width: 380px;
    transform: translateX(-50%);
  }
  .compass text {
    font-size: 15px;
  }
  .compass .minor {
    font-size: 12px;
    fill: var(--muted);
  }
  .compass .value {
    font-size: 17px;
  }
  .track {
    fill: var(--prograde);
  }

  .instruments {
    --unit: clamp(0.62px, min(0.111vh, 0.215vw), 1.2px);
    bottom: max(14px, env(safe-area-inset-bottom));
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: calc(6 * var(--unit));
  }
  .tape {
    width: calc(92 * var(--unit));
  }
  .ball {
    width: calc(236 * var(--unit));
  }
  .bug {
    fill: var(--accent);
    font-size: 10px;
  }
  .trend {
    stroke: var(--prograde);
    stroke-width: 3;
  }
  .surface {
    fill: #9a5e2f8c;
  }
  .climb {
    stroke: var(--prograde);
    stroke-width: 5;
  }
  .bezel {
    fill: #0b1117;
    stroke: #ffffff40;
    stroke-width: 1;
  }
  .grid {
    stroke: #ffffff42;
    stroke-width: 0.8;
  }
  .horizon,
  .ladder {
    stroke: white;
  }
  .ladder {
    stroke-width: 1.1;
  }
  .pitch {
    font-size: 8px;
  }
  .bearing {
    font-size: 9px;
  }
  .prograde {
    stroke: var(--prograde);
    stroke-width: 2;
  }
  .bank {
    stroke: #ffffffb3;
    stroke-width: 1.3;
  }
  .pointer {
    fill: white;
    stroke: none;
  }
  .wings {
    stroke: var(--amber);
    stroke-width: 3.5;
    stroke-linejoin: round;
  }
  .nose {
    fill: var(--amber);
  }
  .groove {
    stroke: #0b1117d9;
    stroke-width: 9;
  }
  .power {
    stroke: var(--ok);
    stroke-width: 5;
  }
  .power.burner {
    stroke: var(--amber);
  }
  .mark {
    stroke: #ffffffd9;
  }
  .mark.afterburner {
    stroke: var(--amber);
  }
  .needle {
    stroke: white;
    stroke-width: 4;
  }
  .needle.high {
    stroke: var(--danger);
  }
  .load {
    font-size: 9px;
  }
  .ball .caption,
  .gauge,
  .load {
    paint-order: stroke;
    stroke: #0b1117b3;
    stroke-width: 3px;
  }
  .ball .caption {
    fill: #e3ecf2;
  }
  .gauge {
    font-size: 16px;
  }
  .gauge.burner {
    fill: var(--amber);
  }

  .systems,
  .data {
    bottom: max(14px, env(safe-area-inset-bottom));
    width: 206px;
    margin: 0;
    background: var(--panel);
    border-radius: 3px;
    font-size: 12px;
  }
  .systems {
    left: var(--edge);
  }
  .data {
    right: var(--edge);
  }
  .systems > *,
  .data > * {
    box-sizing: border-box;
    width: 100%;
    height: 31px;
    padding: 0 10px;
    display: flex;
    align-items: center;
    justify-content: flex-start;
    gap: 8px;
  }
  .systems > * + *,
  .data > * + * {
    border-top: 1px solid var(--line);
  }
  .systems button {
    background: none;
    border-width: 0;
    border-radius: 0;
    font: inherit;
    pointer-events: auto;
  }
  .systems button + button {
    border-top-width: 1px;
  }
  .systems button:hover:enabled {
    background: #ffffff1f;
  }
  .systems button:disabled {
    cursor: default;
  }
  .systems b,
  dd {
    margin-left: auto;
    font: 14px var(--instrument);
    color: var(--muted);
  }
  .systems small {
    color: var(--muted);
    font-size: 11px;
  }
  .systems kbd {
    min-width: 11px;
    text-align: center;
    padding: 1px 3px;
    font-size: 11px;
  }
  .systems b.on {
    color: var(--ok);
  }
  .systems b.transit {
    color: var(--amber);
  }
  i {
    width: 7px;
    height: 7px;
    flex: none;
    border-radius: 50%;
    background: #ffffff2b;
  }
  i.on {
    background: var(--ok);
  }
  i.transit {
    background: var(--amber);
  }
  i.failed {
    background: var(--danger);
  }
  .legs {
    display: grid;
    grid-template-columns: 7px 7px;
    gap: 2px;
    margin-inline: -4px -5px;
    justify-items: center;
  }
  .legs i {
    width: 6px;
    height: 6px;
  }
  .legs i:first-child {
    grid-column: 1 / -1;
  }
  dt {
    color: var(--muted);
  }
  dd {
    display: flex;
    align-items: center;
    color: white;
    white-space: nowrap;
  }
  dd small {
    width: 22px;
    margin-left: 4px;
    font-size: 11px;
    color: var(--muted);
  }
  dd svg {
    width: 18px;
    margin-right: 6px;
    fill: var(--prograde);
  }

  @media (max-width: 1160px) {
    .compass {
      width: 300px;
    }
  }
  @media (max-width: 980px) {
    .data {
      display: none;
    }
    .compass {
      left: var(--edge);
      transform: none;
    }
    .systems {
      left: 50%;
      transform: translateX(-50%);
      bottom: calc(
        max(14px, env(safe-area-inset-bottom)) + 12px + 200 *
          clamp(0.62px, min(0.111vh, 0.215vw), 1.2px)
      );
      width: min(440px, 100vw - 20px);
      display: flex;
    }
    .systems > * {
      padding: 0 8px;
      gap: 5px;
      border-top: 0;
    }
    .systems > * + *,
    .systems button + button {
      border-top: 0;
      border-left: 1px solid var(--line);
    }
    .systems kbd,
    .systems small {
      display: none;
    }
  }
  @media (max-width: 760px) {
    .compass {
      width: 240px;
    }
  }
  @media (max-width: 640px) {
    .compass {
      width: 300px;
      top: 60px;
      left: 50%;
      transform: translateX(-50%);
    }
    .systems > * {
      display: grid;
      grid-template-columns: auto 1fr;
      height: 40px;
      gap: 0 5px;
      place-content: center start;
      justify-items: start;
      font-size: 11px;
    }
    .systems b {
      margin: 0;
      grid-column: 1 / -1;
      font-size: 12px;
      text-align: left;
    }
  }
  @media (min-width: 641px) and (max-width: 980px) and (max-height: 500px) {
    .systems {
      left: var(--edge);
      bottom: 14px;
      transform: none;
      display: block;
      width: 128px;
    }
    .systems > * + *,
    .systems button + button {
      border-left: 0;
      border-top: 1px solid var(--line);
    }
    .systems > * {
      height: 27px;
    }
  }
</style>
