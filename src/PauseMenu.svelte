<script lang="ts">
  import {
    Crosshair,
    EyeOff,
    Keyboard,
    Play,
    Settings as Gear,
  } from "lucide-svelte";
  import { label, type Start } from "./controls";

  let {
    onresume,
    oncontrols,
    onsettings,
    onhide,
    onstart,
    armed,
    onloadout,
  }: {
    onresume: () => void;
    oncontrols: () => void;
    onsettings: () => void;
    onhide: () => void;
    onstart: (start: Start) => void;
    armed: boolean;
    onloadout: (armed: boolean) => void;
  } = $props();

  const decks = [
    { id: "carrier", name: "Deck launch", detail: "CV-82 · Catapult" },
    { id: "southFinal", name: "South carrier", detail: "Final · 175 kt" },
    { id: "northFinal", name: "North carrier", detail: "Final · 175 kt" },
  ] as const;
  const starts: { id: Start; name: string; detail: string; path: string }[] = [
    {
      id: "runway",
      name: "Runway 36",
      detail: "Stopped, idle",
      path: "M8 38H52C72 38 82 30 92 14",
    },
    {
      id: "final",
      name: "Short final",
      detail: "180 ft, 175 kt",
      path: "M8 14L62 36Q66 38 72 38H92",
    },
    {
      id: "coast",
      name: "Coast",
      detail: "800 ft, 408 kt",
      path: "M8 24C28 24 32 18 50 18S74 24 92 24",
    },
    {
      id: "low",
      name: "Low pass",
      detail: "16 ft, 408 kt",
      path: "M8 34H92",
    },
    {
      id: "cruise",
      name: "Cruise",
      detail: "36,000 ft, 520 kt",
      path: "M8 9H92",
    },
  ];
</script>

<div class="shade">
  <section class="glass" aria-labelledby="pause-title">
    <h2 id="pause-title">Flight paused</h2>
    <div class="actions">
      <button class="primary" onclick={onresume}>
        <Play fill="currentColor" />Resume <kbd>Space</kbd>
      </button>
      <button onclick={oncontrols}><Keyboard />Controls <kbd>H</kbd></button>
      <button onclick={onsettings}><Gear />Settings <kbd>G</kbd></button>
      <button onclick={onhide}><EyeOff />Hide HUD <kbd>U</kbd></button>
    </div>
    <div class="loadout" role="group" aria-label="Aircraft loadout">
      <h3>Loadout</h3>
      <button aria-pressed={armed} onclick={() => onloadout(true)}>
        <svg viewBox="0 0 28 28" fill="currentColor" aria-hidden="true">
          <path
            d="M12 6L14 1 16 6V12L20 17V19L16 17V22L18 25V27L14 26 10 27V25L12 22V17L8 19V17L12 12Z"
          />
        </svg>
        Armed
      </button>
      <button aria-pressed={!armed} onclick={() => onloadout(false)}>
        Clean
      </button>
      <button class="dogfight" onclick={() => onstart("dogfight")}>
        <Crosshair />Dogfight <kbd>{label("dogfight")}</kbd>
      </button>
    </div>
    <h3>Start a new flight</h3>
    <div class="starts decks">
      {#each decks as { id, name, detail } (id)}
        <button onclick={() => onstart(id)}>
          <svg viewBox="0 0 100 48" aria-hidden="true">
            <path fill="#164469" d="M0 41H100V48H0Z" />
            <g
              transform={id === "carrier" ? "translate(-23)" : "translate(14)"}
            >
              <path
                fill="#233849"
                d="M31 34H83L77 41H37ZM39 34V28H42V23H44V28H48V34Z"
              />
              <path stroke="#cfdfed" d="M30 34H84" />
            </g>
            <path
              class="route"
              d={id === "carrier"
                ? "M23 32H49Q65 32 91 8"
                : "M4 12L49 30Q53 32 58 32H86"}
            />
          </svg>
          <span class="name">{name}</span>
          <span class="detail">{detail}</span>
          <kbd>{label(id)}</kbd>
        </button>
      {/each}
    </div>
    <div class="starts">
      {#each starts as { id, name, detail, path } (id)}
        <button onclick={() => onstart(id)}>
          <svg viewBox="0 0 100 48" aria-hidden="true">
            <path class="ground" d="M0 41H100V48H0Z" />
            <path class="route" d={path} />
          </svg>
          <span class="name">{name}</span>
          <span class="detail">{detail}</span>
          <kbd>{label(id)}</kbd>
        </button>
      {/each}
    </div>
  </section>
</div>

<style>
  .shade {
    box-sizing: border-box;
    padding: 76px 16px clamp(12px, 100vh - 550px, 220px);
  }
  section {
    box-sizing: border-box;
    width: min(660px, 100%);
    max-height: 100%;
    overflow: auto;
    padding: 22px 24px 24px;
  }
  h2 {
    margin: 0 0 16px;
  }
  h3 {
    margin: 22px 0 10px;
  }
  .actions,
  .starts {
    display: grid;
    gap: 8px;
  }
  .actions {
    grid-template-columns: 1.35fr 1fr 1fr 1.1fr;
  }
  .loadout {
    display: flex;
    gap: 8px;
    align-items: center;
    border-block: var(--border);
    padding: 12px 0;
    margin: 18px 0 0;
  }
  .loadout h3 {
    margin: 0 auto 0 0;
  }
  .loadout {
    flex-wrap: wrap;
  }
  .loadout .dogfight {
    color: var(--amber);
    gap: 8px;
  }
  .loadout button {
    height: 34px;
    min-width: 90px;
    gap: 4px;
  }
  .loadout [aria-pressed="true"] {
    background: #6fcbff1f;
    border-color: #6fcbff80;
    color: var(--accent);
  }
  .actions kbd {
    margin-left: auto;
  }
  .actions button {
    padding: 0 10px;
    justify-content: flex-start;
  }
  .starts {
    grid-template-columns: repeat(5, 1fr);
  }
  .decks {
    grid-template-columns: repeat(3, 1fr);
    margin-bottom: 8px;
  }
  .starts button {
    position: relative;
    align-content: start;
    height: auto;
    padding: 0 0 10px;
    display: grid;
    gap: 3px;
    justify-content: stretch;
    text-align: left;
    overflow: hidden;
  }
  .starts svg {
    width: 100%;
    height: auto;
    max-height: 66px;
    margin-bottom: 6px;
    background: linear-gradient(#2463a8, #4c9bd8);
  }
  .ground {
    fill: #80502b;
  }
  .route {
    fill: none;
    stroke: white;
    stroke-width: 2;
    stroke-dasharray: 5 3;
  }
  .starts button:hover .route {
    stroke: var(--prograde);
    stroke-dasharray: none;
  }
  .starts span {
    padding: 0 10px;
  }
  .starts kbd {
    position: absolute;
    top: 6px;
    right: 6px;
    background: #0b1319d9;
  }
  .name {
    font-weight: 600;
  }
  .detail {
    font-size: 11px;
    color: var(--muted);
  }
  @media (max-width: 640px), (max-height: 740px) {
    .shade {
      padding-block: 12px;
      z-index: 1;
    }
  }
  @media (max-width: 640px) {
    section {
      padding: 16px;
    }
    .actions {
      grid-template-columns: 1fr 1fr;
    }
    .starts {
      grid-template-columns: 1fr;
    }
    .starts button {
      grid-template-columns: 84px 1fr;
      padding: 0;
      align-items: center;
    }
    .starts svg {
      grid-row: 1 / 3;
      margin: 0;
    }
    .starts kbd {
      top: 50%;
      right: 12px;
      transform: translateY(-50%);
    }
    .name {
      align-self: end;
    }
    .detail {
      align-self: start;
    }
  }
</style>
