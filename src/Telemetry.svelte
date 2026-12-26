<script lang="ts">
  import type { Flight } from "./flight";

  let {
    data,
    trend,
  }: { data: ReturnType<Flight["telemetry"]>; trend: number } = $props();
  const names = ["Lift", "Drag", "Thrust"];
  const colours = ["var(--accent)", "var(--danger)", "var(--ok)"];
  const surfaces = $derived(data.surfaces);
  const peak = $derived(Math.max(1, ...data.forces.map((f) => Math.abs(f.kN))));
  const arrows = $derived(
    data.forces.map(({ body: [x, , z], kN }) => ({
      angle: (Math.atan2(z, x) * 180) / Math.PI,
      length: kN ? (40 * Math.hypot(x, z)) / Math.sqrt(peak * Math.abs(kN)) : 0,
    })),
  );

  function fmt(value: number, places = 1) {
    const text = value.toFixed(places);
    return Number(text) === 0 ? (0).toFixed(places) : text;
  }
</script>

<aside class="telemetry" aria-label="Flight physics">
  <div class="panel glass">
    <div class="air">
      <span>TAS kt<b>{fmt(data.knots, 0)}</b></span>
      <span>Accel kt/s<b>{fmt(trend)}</b></span>
      <span>Mach<b>{fmt(data.mach, 3)}</b></span>
      <span>Load g<b>{fmt(data.load, 2)}</b></span>
      <span>AoA<b>{fmt(data.alpha)}°</b></span>
      <span>Slip<b>{fmt(data.beta)}°</b></span>
    </div>
    <div class="forces">
      <svg
        viewBox="-72 -46 144 92"
        role="img"
        aria-label="Force vectors at the centre of mass"
      >
        <title>
          Body side view, nose right. Arrow length uses a square-root scale.
        </title>
        <g stroke="#ffffff40" fill="none" stroke-dasharray="2 4">
          <circle r="41" />
          <path d="M-70 0H70 M0 -46V46" />
        </g>
        <path
          fill="#ffffff35"
          stroke="#ffffff70"
          stroke-linejoin="round"
          d="M-58 4L-61 -1L-54 -3L-61 -21L-52 -20L-34 -5L10 -6L21 -11L31 -10L41 -5Q60 -3 66 2L35 4L29 8L-15 6Z"
        />
        {#each arrows as { angle, length }, i}
          {#if length > 0}
            <g transform="rotate({angle}) translate(3 0)" color={colours[i]}>
              <path
                d="M0 0H{length}"
                stroke="currentColor"
                stroke-width="2.5"
              />
              <path
                d="M0 0L-7 -4V4Z"
                fill="currentColor"
                transform="translate({length} 0) scale({Math.min(
                  1,
                  length / 10,
                )})"
              />
            </g>
          {/if}
        {/each}
        <circle r="3" fill="#0b1319" stroke="white" stroke-width="1.5" />
      </svg>
      <div class="legend">
        {#each data.forces as force, i}
          <span
            title="Body X, Y, Z (kN): {force.body
              .map((v) => fmt(v, 2))
              .join(', ')}"
          >
            <i style:background={colours[i]}></i>
            {names[i]}<b>{fmt(force.kN)} kN</b>
          </span>
        {/each}
      </div>
    </div>
    <div
      class="cg"
      title="Centre of mass from the structural datum: aft, right, up"
    >
      CG · m
      {#each data.cgMetres as value, i}
        <span>{"XYZ"[i]} <b>{fmt(value, 3)}</b></span>
      {/each}
    </div>
  </div>

  <div class="panel glass">
    <div class="axes">
      <span>Axis</span>
      <span title="Command after keyboard shaping">Input %</span>
      <span title="Body angular velocity">Rate °/s</span>
      <span title="Aerodynamic moment about the centre of mass">Aero kN·m</span>
      {#each ["Roll", "Pitch", "Yaw"] as axis, i}
        <div>{axis}</div>
        <b>{fmt(data.commandPct[i], 0)}</b>
        <b>{fmt(data.rateDegS[i])}</b>
        <b>{fmt(data.momentKNm[i])}</b>
      {/each}
    </div>
    <div class="surfaces">
      <span>
        Aileron L/R <b>{fmt(surfaces.left)}° / {fmt(surfaces.right)}°</b>
      </span>
      <span>Rudder <b>{fmt(surfaces.rudder)}°</b></span>
      <span>Stabilator <b>{fmt(surfaces.tail)}°</b></span>
      <span>Brake <b>{fmt(surfaces.brake)}°</b></span>
      <span>Leading edge <b>{fmt(surfaces.leading)}°</b></span>
      <span>Flap <b>{fmt(surfaces.flap)}°</b></span>
    </div>
  </div>
</aside>

<style>
  .telemetry {
    position: fixed;
    inset: 72px var(--edge) auto;
    display: flex;
    justify-content: space-between;
    gap: 12px;
    pointer-events: none;
    font-size: 12px;
    line-height: 16px;
    white-space: nowrap;
  }
  .panel {
    flex: 0 0 296px;
    display: grid;
    align-content: space-between;
    background: #0b1319d9;
    padding: 12px 15px;
    pointer-events: auto;
  }
  .cg,
  .forces,
  .legend span,
  .surfaces span {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .air {
    display: grid;
    grid-template-columns: 1fr 1.4fr 1fr 1fr 0.8fr 36px;
  }
  .air,
  .axes > span,
  .cg {
    color: var(--muted);
    font-size: 11px;
  }
  b {
    font: 14px var(--instrument);
    color: white;
  }
  .air b {
    display: block;
    font-size: 15px;
    margin-top: 2px;
  }
  .forces,
  .cg,
  .surfaces {
    border-top: var(--border);
    margin-top: 9px;
  }
  .forces svg {
    width: 144px;
  }
  .cg {
    margin-top: 0;
  }
  .legend,
  .axes,
  .surfaces {
    display: grid;
    row-gap: 6px;
  }
  .legend {
    width: 138px;
  }
  .legend i {
    width: 9px;
    height: 3px;
    margin-right: 7px;
    border-radius: 2px;
  }
  .legend b {
    margin-left: auto;
  }
  .cg,
  .surfaces {
    padding-top: 9px;
  }
  .axes {
    grid-template-columns: 1fr 1fr 1.2fr 1.4fr;
    text-align: right;
  }
  .axes :nth-child(4n + 1) {
    text-align: left;
  }
  .axes b:nth-child(4n + 3) {
    color: var(--prograde);
  }
  .surfaces {
    grid-template-columns: 1.6fr 1fr;
    column-gap: 20px;
  }
  @media (max-height: 710px) {
    .telemetry {
      top: 68px;
    }
    .panel {
      padding-block: 7px;
    }
    .legend,
    .axes,
    .surfaces {
      row-gap: 3px;
    }
    .forces svg {
      height: 72px;
    }
    .forces,
    .surfaces {
      margin-top: 6px;
    }
    .cg,
    .surfaces {
      padding-top: 6px;
    }
  }
  @media (min-width: 640px) and (max-width: 800px), (max-height: 580px) {
    .panel {
      zoom: 0.83;
    }
  }
  @media (max-height: 500px) {
    .telemetry {
      top: 64px;
    }
  }
  @media (max-width: 639px) {
    .telemetry {
      inset: auto 0
        calc(80px + 200 * clamp(0.62px, min(0.111vh, 0.215vw), 1.2px));
      margin: auto;
      padding-inline: 12px;
      width: max-content;
      max-width: calc(100vw - 24px);
      overflow-x: auto;
      scroll-snap-type: x mandatory;
      scrollbar-width: none;
      pointer-events: auto;
    }
    .panel {
      scroll-snap-align: center;
    }
  }
</style>
