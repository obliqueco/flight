<script lang="ts">
  import { label, type Start } from "./controls";

  let { onstart }: { onstart: (start: Start) => void } = $props();

  const decks = [
    { id: "dogfight", name: "Dogfight", detail: "1,600 ft · 3 fighters" },
    { id: "carrier", name: "Deck launch", detail: "CV-82 · Catapult" },
    { id: "southFinal", name: "South carrier", detail: "Final · 175 kt" },
    { id: "northFinal", name: "North carrier", detail: "Final · 175 kt" },
  ] as const;
  const deckRoutes = {
    carrier: "M23 32H49Q65 32 91 8",
    southFinal: "M4 12L49 30Q53 32 58 32H86",
    northFinal: "M4 12L49 30Q53 32 58 32H86",
  };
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

<div class="starts decks">
  {#each decks as { id, name, detail } (id)}
    <button onclick={() => onstart(id)}>
      <svg viewBox="0 0 100 48" aria-hidden="true">
        <path fill="#164469" d="M0 41H100V48H0Z" />
        {#if id === "dogfight"}
          <path class="route" d="M6 34C30 34 44 30 58 20" />
          <path
            fill="#ff7964"
            d="M78 9 82 17 78 15 74 17ZM88 21 92 29 88 27 84 29ZM66 5 70 13 66 11 62 13Z"
          />
        {:else}
          <g transform={id === "carrier" ? "translate(-23)" : "translate(14)"}>
            <path
              fill="#233849"
              d="M31 34H83L77 41H37ZM39 34V28H42V23H44V28H48V34Z"
            />
            <path stroke="#cfdfed" d="M30 34H84" />
          </g>
          <path class="route" d={deckRoutes[id]} />
        {/if}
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

<style>
  .starts {
    display: grid;
    gap: 8px;
    grid-template-columns: repeat(5, 1fr);
  }
  .decks {
    grid-template-columns: repeat(4, 1fr);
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
  @media (max-width: 640px) {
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
