<script lang="ts">
  import type { WeaponState } from "./weapons";

  let {
    state,
    cues,
    aiming,
    armed,
  }: {
    state: WeaponState;
    cues: Float32Array;
    aiming: boolean;
    armed: boolean;
  } = $props();

  const aligned = $derived(armed && state.contacts.some((c) => c.aligned));
  const range = (m: number) =>
    m < 1000 ? `${Math.round(m)} m` : `${(m / 1000).toFixed(2)} km`;
  const pct = (v: number) => `${100 * v}%`;
  const onscreen = (x: number, y: number) => x > 0 && x < 1 && y > 0 && y < 1;
  const status = $derived(
    state.health <= 0
      ? "Airframe lost"
      : state.total && state.kills === state.total
        ? "Airspace clear"
        : state.down
          ? "Fighter down"
          : state.hurt
            ? "Taking fire"
            : "",
  );
</script>

<div class="combat" aria-label="Combat display">
  {#if state.hurt}
    <div class="damage" style:opacity={state.hurt * 1.8}></div>
  {/if}
  {#if state.health > 0}
    {#each state.contacts as contact (contact.name)}
      {const selected = $derived(state.target === contact.name)}
      {const locked = $derived(selected && state.locked)}
      {#if onscreen(contact.x, contact.y)}
        {#if armed && onscreen(contact.leadX, contact.leadY)}
          <svg class="guide" aria-hidden="true">
            <line
              x1={pct(contact.x)}
              y1={pct(contact.y)}
              x2={pct(contact.leadX)}
              y2={pct(contact.leadY)}
            />
          </svg>
          <svg
            class={["point", "lead", { aligned: contact.aligned }]}
            aria-label="Predicted aim point"
            style:left={pct(contact.leadX)}
            style:top={pct(contact.leadY)}
            viewBox="-12 -12 24 24"
          >
            <circle r="7" />
            <circle r="1.5" stroke="none" fill="currentColor" />
          </svg>
        {/if}
        <div
          class={[
            "point",
            "contact",
            {
              selected,
              locked,
              left: contact.x > 0.9 || (contact.x > 0.12 && contact.x < 0.5),
            },
          ]}
          style:left={pct(contact.x)}
          style:top={pct(contact.y)}
          style:--size={Math.max(38, Math.min(108, 17000 / contact.range)) +
            "px"}
        >
          <svg viewBox="-24 -24 48 48" aria-hidden="true">
            {#if locked}
              <path d="M0 -22 22 0 0 22 -22 0Z" />
            {:else}
              <path
                d="M-20 -11V-20H-11M11 -20H20V-11M20 11V20H11M-11 20H-20V11"
              />
              {#if selected}
                <circle
                  r="17"
                  pathLength="1"
                  stroke-dasharray="{state.progress} 1"
                  transform="rotate(-90)"
                />
              {/if}
            {/if}
          </svg>
          <div class="tag">
            <strong>{contact.name}</strong>
            <span>{range(contact.range)}</span>
            <div class="bar" aria-label="{contact.hp}% integrity">
              <div style:width="{contact.hp}%"></div>
            </div>
          </div>
        </div>
      {:else}
        {const dx = $derived(Math.cos(contact.bearing))}
        {const dy = $derived(Math.sin(contact.bearing))}
        {const edge = $derived(Math.max(Math.abs(dx), Math.abs(dy)))}
        <svg
          class="point arrow"
          style:left={pct(0.5 + (0.46 * dx) / edge)}
          style:top={pct(0.46 + (0.29 * dy) / edge)}
          style:transform="translate(-50%, -50%) rotate({contact.bearing}rad)"
          viewBox="-14 -14 28 28"
          aria-label="{contact.name}, {range(contact.range)}"
        >
          <path d="M-5 -8 8 0 -5 8 -1 0Z" fill="currentColor" />
        </svg>
      {/if}
    {/each}
    {#if aiming}
      <svg
        class="point cursor"
        style:left={pct(state.cursorX)}
        style:top={pct(state.cursorY)}
        viewBox="-20 -20 40 40"
        aria-label="Mouse steering direction"
      >
        <circle r="13" />
        <path d="M-18 0h5M18 0h-5M0 -18v5M0 18v-5" />
      </svg>
    {/if}
    {#if armed}
      <div
        class={["point", "bore", { aligned }]}
        style:left={pct(cues[0])}
        style:top={pct(cues[1])}
      >
        <svg viewBox="-32 -32 64 64" aria-label="Cannon direction">
          <circle r="21" stroke-dasharray="22 11" stroke-dashoffset="11" />
          <path d="M-29 0h13M29 0H16M0 -29v13M0 29V16" />
          <circle r="1.8" fill="currentColor" stroke="none" />
          {#if state.hit}
            <path
              class="hit"
              d="M-14 -14 -7 -7M14 -14 7 -7M-14 14 -7 7M14 14 7 7"
            />
          {/if}
        </svg>
        {#if aligned || state.hit}
          <b>{state.hit ? "Hit" : "Shoot"}</b>
        {/if}
      </div>
    {/if}
  {/if}
  {#if status}
    <div
      class={["status", { warning: state.health <= 0 || state.hurt > 0 }]}
      role="status"
    >
      {status}
      {#if state.health <= 0 || state.total === state.kills}
        <span><kbd>4</kbd> Fly again</span>
      {/if}
    </div>
  {/if}
</div>

<style>
  .combat,
  .damage,
  .guide {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
  .damage {
    background: radial-gradient(
      ellipse,
      transparent 45%,
      #ff2d1226 72%,
      #e62f0dcc
    );
  }
  .point,
  .status {
    position: absolute;
    transform: translate(-50%, -50%);
    filter: drop-shadow(0 1px 1px #06101ad9) drop-shadow(0 0 1px #091422b3);
  }
  svg {
    display: block;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linejoin: round;
    overflow: visible;
  }
  .contact,
  .arrow {
    color: #ff7964;
  }
  .contact {
    width: var(--size);
  }
  .contact path {
    vector-effect: non-scaling-stroke;
  }
  .selected {
    color: var(--amber);
  }
  .tag {
    position: absolute;
    left: calc(100% + 10px);
    top: 50%;
    transform: translateY(-50%);
    white-space: nowrap;
    display: grid;
    gap: 2px;
    font: 14px/1.1 var(--instrument);
    text-shadow: 0 1px 2px #091725;
  }
  .left .tag {
    right: calc(100% + 10px);
    left: auto;
    justify-items: end;
  }
  .tag strong,
  .bore b,
  .status {
    text-transform: uppercase;
    letter-spacing: 0.07em;
  }
  .tag span {
    color: white;
    font-size: 13px;
  }
  .bar {
    width: 46px;
    height: 3px;
    background: #06101a99;
  }
  .bar div {
    height: 100%;
    background: currentColor;
  }
  .guide {
    stroke: #beedff;
    stroke-width: 1.5;
    stroke-dasharray: 3 5;
    filter: drop-shadow(0 1px 1px #001424);
  }
  .lead {
    width: 22px;
    color: #84eaff;
  }
  .arrow {
    width: 24px;
  }
  .cursor {
    color: white;
    width: 32px;
    opacity: 0.9;
  }
  .bore {
    color: var(--amber);
    width: 54px;
  }
  .bore b {
    position: absolute;
    bottom: 100%;
    left: 50%;
    transform: translateX(-50%);
    font: bold 13px var(--instrument);
  }
  .hit {
    color: white;
    stroke-width: 3;
  }
  .aligned,
  .locked,
  .status {
    color: var(--ok);
  }
  .status {
    top: 17%;
    left: 50%;
    font: bold 18px var(--instrument);
    text-align: center;
  }
  .status.warning {
    color: #ff866a;
  }
  .status span {
    display: block;
    margin-top: 7px;
    color: white;
    font: 13px system-ui;
    text-transform: none;
    letter-spacing: normal;
  }
</style>
