<script lang="ts">
  import { Crosshair, Shield, Video } from "lucide-svelte";
  import { label, type Action } from "./controls";
  import type { WeaponState } from "./weapons";

  let {
    state,
    armed,
    ground,
    following,
    fps,
    onaction,
  }: {
    state: WeaponState;
    armed: boolean;
    ground: boolean;
    following: boolean;
    fps: boolean;
    onaction: (action: Action) => void;
  } = $props();

  const range = (m: number) =>
    m >= 1000 ? `${(m / 1000).toFixed(2)} km` : `${Math.round(m)} m`;
  const result = $derived(state.result < 0 ? "Miss" : `${state.hitName} hit`);
  const status = $derived(
    !state.seeking
      ? "Lock target"
      : ground
        ? "Ground safe"
        : state.locked
          ? "Locked"
          : state.target
            ? "Tracking"
            : "Searching",
  );
</script>

{#if armed && !following && state.target && !state.airTarget && state.x > 0 && state.x < 1 && state.y > 0 && state.y < 1}
  <div
    class={["designator", { locked: state.locked }]}
    style:left={state.x * 100 + "%"}
    style:top={state.y * 100 + "%"}
    aria-label="Carrier target"
  >
    <span>{state.target} · {state.section} · {range(state.range)}</span>
    <svg
      viewBox="-32 -32 64 64"
      fill="none"
      stroke="currentColor"
      stroke-width="2"
    >
      {#if state.locked}
        <path
          d="M0 -23L23 0 0 23 -23 0Z M0 -30V-19M0 19V30M-30 0H-19M19 0H30"
        />
        <circle r="1.5" fill="currentColor" />
      {:else}
        <path d="M-23 -13V-23H-13 M13 -23H23V-13 M23 13V23H13 M-13 23H-23V13" />
        <circle
          r="16"
          transform="rotate(-90)"
          pathLength="1"
          stroke-dasharray="{state.progress} 1"
        />
      {/if}
    </svg>
  </div>
{/if}

<section class={{ fps, following }} aria-label="Combat systems">
  {#if following}
    <div class="readout">
      {#if !state.followed}
        <strong>Hostile launch</strong>
      {:else}
        <strong>Kite {String(state.fired).padStart(2, "0")}</strong>
        <span>{state.followed}</span>
      {/if}
      {#if !state.followed}
        <span>Catapult</span>
      {:else if state.result && !state.speed}
        <b class={{ miss: state.result < 0 }}>{result}</b>
      {:else}
        <span>{Math.round(state.speed)} m/s</span>
        <span>{range(state.remaining)}</span>
      {/if}
    </div>
  {:else if armed}
    <div class="rack">
      <svg viewBox="0 0 54 24" aria-hidden="true">
        {#each [0, 2, 3, 1] as index, slot}
          <path
            transform="translate({slot * 13 + (slot > 1 ? 4 : 0)} 0)"
            class={{ empty: !state.rack[index] }}
            d="M4 5 6 1 8 5V10L11 14V15L8 14V19L10 22H2L4 19V14L1 15V14L4 10Z"
          />
        {/each}
      </svg>
      <strong>{state.loaded}</strong>
      {#if state.loaded === 0}
        <span>Empty</span>
      {:else}
        <button
          class={{
            locked: state.locked,
            active: state.seeking && !state.locked,
          }}
          aria-pressed={state.seeking}
          aria-keyshortcuts="N"
          title={state.seeking
            ? "Release lock (N)"
            : "Lock target ahead (N or right click)"}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => onaction("lock")}
        >
          <Crosshair />{status}<kbd>{label("lock")}</kbd>
        </button>
        {#if state.target && !state.airTarget}
          <button
            aria-keyshortcuts="Y"
            title="Cycle carrier aim point (Y)"
            onmousedown={(e) => e.preventDefault()}
            onclick={() => onaction("nextSection")}
          >
            {state.section}<kbd>{label("nextSection")}</kbd>
          </button>
        {/if}
        {#if state.locked}
          <button
            disabled={!state.ready || ground}
            class="fire"
            aria-keyshortcuts="Enter"
            onclick={() => onaction("fire")}
          >
            Fire <kbd>{label("fire")}</kbd>
          </button>
        {/if}
      {/if}
    </div>
  {/if}
  {#if !following && (!ground || state.total || state.job)}
    <div class="combat">
      <span
        class={[
          "health",
          { critical: state.health <= 36, damaged: state.health < 70 },
        ]}
        aria-label="Airframe integrity"
      >
        <Shield />{state.health}%
      </span>
      {#if armed}
        <span
          class={{ critical: state.ammo < 60, firing: state.spool > 0.1 }}
          title="Hold left mouse or 5 to fire"
        >
          <small>20 MM</small>{state.ammo}
        </span>
      {/if}
      {#each ["flares", "chaff"] as const as kind (kind)}
        <button
          class={{
            critical: !state[kind],
            urgent:
              !!state[kind] &&
              state.threat?.phase === 3 &&
              state.threat.counter === kind,
          }}
          disabled={ground || !state[kind]}
          title={kind === "flares"
            ? "Drop flares against fighter missiles (6)"
            : "Drop chaff against ship missiles (7)"}
          aria-keyshortcuts={label(kind)}
          onmousedown={(e) => e.preventDefault()}
          onclick={() => onaction(kind)}
        >
          <small>{kind}</small>{state[kind]}<kbd>{label(kind)}</kbd>
        </button>
      {/each}
      {#if state.total}
        <span title="Fighters down">
          <small>KILLS</small>{state.kills}{state.fleet
            ? ""
            : `/${state.total}`}
        </span>
      {/if}
    </div>
  {/if}
  {#if state.canFollow || state.result || state.hits}
    <div class="shots">
      {#if state.canFollow}
        <button
          aria-keyshortcuts="I"
          onmousedown={(e) => e.preventDefault()}
          onclick={() => onaction("missileCamera")}
        >
          <Video />{following
            ? "Return to jet"
            : state.followed
              ? "Follow missile"
              : "Watch launch"}<kbd>
            {label("missileCamera")}
          </kbd>
        </button>
      {/if}
      {#if !following}
        {#if state.result}
          <b role="status" class={{ miss: state.result < 0 }}>{result}</b>
        {:else if state.hits}
          <span>{state.hits} {state.hits === 1 ? "hit" : "hits"}</span>
        {/if}
      {/if}
    </div>
  {/if}
</section>

<style>
  section {
    position: fixed;
    top: 16px;
    left: var(--edge);
    display: grid;
    gap: 6px;
    justify-items: start;
    font-size: 13px;
  }
  section.fps {
    top: 56px;
  }
  .combat {
    display: flex;
    align-items: center;
    border-radius: 3px;
    background: var(--panel);
  }
  .combat span {
    height: 32px;
    font: 16px var(--instrument);
  }
  .combat button {
    height: 32px;
    font: 16px var(--instrument);
  }
  .combat button:disabled {
    cursor: default;
  }
  .combat > * + * {
    border-left: var(--border);
  }
  .combat .urgent {
    background: var(--danger);
    color: #2a0903;
  }
  .combat .urgent small {
    color: inherit;
  }
  .combat .urgent kbd {
    border-color: #2a090366;
  }
  .combat small {
    font:
      600 10px system-ui,
      sans-serif;
    color: var(--muted);
    letter-spacing: 0.05em;
    text-transform: uppercase;
  }
  .health {
    color: var(--ok);
  }
  .health :global(svg) {
    width: 15px;
    height: 15px;
  }
  .damaged,
  .firing {
    color: var(--amber);
  }
  .combat .critical {
    color: var(--danger);
  }
  .rack,
  .shots,
  .readout {
    display: flex;
    align-items: center;
    border-radius: 3px;
    background: var(--panel);
    overflow: hidden;
  }
  .readout {
    height: 38px;
    padding-left: 12px;
  }
  .rack > svg {
    width: 47px;
    fill: #e3edf5;
    margin: 0 7px 0 10px;
  }
  .empty {
    fill: #ffffff24;
  }
  strong {
    font: 17px var(--instrument);
    padding-right: 10px;
  }
  button,
  section span,
  b {
    padding: 0 10px;
    height: 38px;
    display: flex;
    align-items: center;
    border: 0;
    border-radius: 0;
    gap: 7px;
    background: none;
  }
  .rack button,
  .readout span,
  .rack span {
    border-left: var(--border);
  }
  button:hover:enabled {
    background: #ffffff20;
  }
  button.fire {
    background: var(--ok);
    color: #0a2418;
    font-weight: 600;
  }
  button.fire:hover:enabled {
    background: #acffc2;
  }
  button.fire:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .fire kbd {
    border-color: #0a241866;
  }
  .shots > * {
    height: 32px;
  }
  .shots span,
  .rack span {
    color: var(--muted);
  }
  .active,
  .miss {
    color: var(--amber);
  }
  .designator {
    position: fixed;
    transform: translate(-50%, -50%);
    color: var(--amber);
    width: 64px;
    height: 64px;
    pointer-events: none;
    filter: drop-shadow(0 1px 2px #091623e6);
  }
  .designator span {
    position: absolute;
    bottom: 100%;
    left: 50%;
    transform: translateX(-50%);
    text-transform: uppercase;
    white-space: nowrap;
    letter-spacing: 0.06em;
    font: 14px var(--instrument);
    background: #081724c9;
    padding: 3px 6px;
    border-radius: 2px;
  }
  b,
  .locked {
    color: var(--ok);
  }
  @media (max-width: 980px) {
    section {
      top: 62px;
    }
    section:not(.following) {
      scale: 0.9;
      transform-origin: left top;
    }
  }
  @media (max-width: 640px) {
    section,
    section.fps {
      top: 105px;
    }
    section:not(.following) {
      scale: 0.82;
    }
  }
</style>
