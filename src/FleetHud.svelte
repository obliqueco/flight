<script lang="ts">
  import type { WeaponState } from "./weapons";

  let {
    fleet,
    heading,
    markers,
  }: {
    fleet: NonNullable<WeaponState["fleet"]>;
    heading: number;
    markers: boolean;
  } = $props();

  // Metres from the centre to the edge of the map.
  const reach = 20000;
  const size = 80;
  const scale = size / reach;
  const pct = (v: number) => `${100 * v}%`;
  const km = (m: number) => (m / 1000).toFixed(1) + " km";
  const side = {
    friendly: "Friendly",
    hostile: "Hostile",
    disabled: "Disabled",
  };
  const nearest = $derived(
    (["friendly", "hostile"] as const).flatMap(
      (status) =>
        fleet.ships
          .filter((ship) => ship.status === status)
          .sort((a, b) => a.range - b.range)[0] ?? [],
    ),
  );

  // Hold ships beyond the map on its rim so they still show a bearing.
  function blip(ship: { east: number; south: number; range: number }) {
    const fit = Math.min(1, (reach * 0.93) / ship.range) * scale;
    return `${ship.east * fit} ${ship.south * fit}`;
  }
</script>

{#if markers}
  <div class="ships" aria-label="Carriers">
    {#each fleet.ships as ship (ship.name)}
      {#if ship.x >= 0}
        <div
          class={["ship", ship.status]}
          style:left={pct(ship.x)}
          style:top={pct(ship.y)}
        >
          <span>
            <strong>{side[ship.status]}</strong>
            {ship.hull}
            {ship.name} · {km(ship.range)}
          </span>
          <svg viewBox="-10 -10 20 20" aria-hidden="true">
            {#if ship.status === "friendly"}
              <path d="M-6 -6H6V6H-6Z" />
            {:else}
              <path d="M0 -8 8 0 0 8 -8 0Z" />
            {/if}
            {#if ship.status === "disabled"}<path d="M-8 8 8 -8" />{/if}
          </svg>
        </div>
      {:else if nearest.includes(ship) && ship.range > 500}
        {const dx = $derived(Math.cos(ship.bearing))}
        {const dy = $derived(Math.sin(ship.bearing))}
        {const edge = $derived(Math.max(Math.abs(dx), Math.abs(dy)))}
        <svg
          class={["arrow", ship.status]}
          style:left={pct(0.5 + (0.42 * dx) / edge)}
          style:top={pct(0.46 + (0.25 * dy) / edge)}
          style:transform="translate(-50%, -50%) rotate({ship.bearing}rad)"
          viewBox="-14 -14 28 28"
          aria-label="{side[ship.status]} {ship.name}, {km(ship.range)}"
        >
          <path d="M-5 -8 8 0 -5 8Z" />
        </svg>
      {/if}
    {/each}
  </div>
{/if}

<section aria-label="Tactical map">
  <svg viewBox="-86 -86 172 172" role="img" aria-label="Carriers around you">
    <clipPath id="map-edge"><circle r={size} /></clipPath>
    <circle class="ring" r={size} />
    <circle class="ring" r={size / 2} />
    <g clip-path="url(#map-edge)">
      <g transform="rotate({-heading})">
        {#each fleet.ships as ship (ship.name)}
          {#if ship.status === "hostile"}
            <circle
              class={["zone", { inside: fleet.zone === ship.name }]}
              cx={ship.east * scale}
              cy={ship.south * scale}
              r={fleet.radius * scale}
            />
          {/if}
        {/each}
      </g>
    </g>
    <g transform="rotate({-heading})">
      {#each fleet.ships as ship (ship.name)}
        <g
          class={ship.status}
          transform="translate({blip(ship)}) rotate({heading})"
        >
          <path
            class="blip"
            d={ship.status === "friendly"
              ? "M-3.5 -3.5H3.5V3.5H-3.5Z"
              : "M0 -5 5 0 0 5 -5 0Z"}
          />
        </g>
      {/each}
      <text y={8 - size} transform="rotate({heading} 0 {5 - size})">N</text>
    </g>
    <path class="own" d="M0 -6 4.5 5 0 2.5 -4.5 5Z" />
  </svg>
  {#if fleet.war}
    <ul>
      {#each fleet.ships as ship (ship.name)}
        {#if ship.status !== "friendly"}
          <li class={ship.status}>
            <span>{ship.name}</span>
            <span>
              {ship.status === "disabled"
                ? "Disabled"
                : `${ship.aircraft} aircraft`}
            </span>
          </li>
        {/if}
      {/each}
    </ul>
  {/if}
</section>

<style>
  .ships {
    position: fixed;
    inset: 0;
    pointer-events: none;
  }
  .friendly {
    color: var(--accent);
  }
  .hostile {
    color: var(--danger);
  }
  .disabled {
    color: var(--muted);
  }
  .ship,
  .arrow {
    position: absolute;
    transform: translate(-50%, -50%);
    filter: drop-shadow(0 1px 2px #06101ae6);
  }
  .ship svg {
    display: block;
    width: 20px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
  }
  .ship span {
    position: absolute;
    bottom: calc(100% + 4px);
    left: 50%;
    transform: translateX(-50%);
    padding: 3px 7px;
    border-radius: 2px;
    background: #081724c9;
    color: white;
    font: 13px var(--instrument);
    white-space: nowrap;
  }
  /* Ships on one bearing keep both labels readable. */
  .ship.friendly span {
    top: calc(100% + 4px);
    bottom: auto;
  }
  .ship strong {
    margin-right: 5px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .friendly strong {
    color: var(--accent);
  }
  .hostile strong {
    color: var(--danger);
  }
  .disabled strong {
    color: var(--muted);
  }
  .arrow {
    width: 26px;
    fill: currentColor;
  }
  section {
    position: fixed;
    top: 62px;
    right: var(--edge);
    width: 172px;
    border-radius: 3px;
    background: var(--panel);
    pointer-events: none;
  }
  section > svg {
    display: block;
    width: 100%;
  }
  .ring {
    fill: none;
    stroke: var(--line);
  }
  .zone {
    fill: #ff6a5526;
    stroke: var(--danger);
    stroke-dasharray: 4 3;
  }
  .zone.inside {
    fill: #ff6a5552;
    stroke-dasharray: none;
  }
  .blip {
    fill: currentColor;
  }
  .own {
    fill: white;
  }
  text {
    fill: var(--muted);
    font: 10px var(--instrument);
    text-anchor: middle;
  }
  ul {
    margin: 0;
    padding: 6px 10px 8px;
    border-top: var(--border);
    list-style: none;
    font: 13px/1.5 var(--instrument);
  }
  li {
    display: flex;
    justify-content: space-between;
  }
  li span + span {
    color: white;
  }
  @media (max-width: 760px), (max-height: 520px) {
    section {
      width: 112px;
    }
    ul {
      display: none;
    }
  }
</style>
