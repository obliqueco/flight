<script lang="ts" module>
  export interface Report {
    surface: "Water" | "Terrain" | "Carrier";
    speed: number;
    sink: number;
    seconds: number;
    topSpeed: number;
    topAltitude: number;
    topLoad: number;
    shotDown: boolean;
    roam: boolean;
    bandits: number;
    kills: number;
    hits: number;
  }
</script>

<script lang="ts">
  import { ChevronUp, House, RotateCcw } from "lucide-svelte";
  import type { Start } from "./controls";

  let {
    report,
    replay,
    onstart,
    onretry,
    onmenu,
  }: {
    report: Report;
    replay: boolean;
    onstart: (start: Start) => void;
    onretry: () => void;
    onmenu: () => void;
  } = $props();

  let expanded = $state(false);
  const whole = (value: number) => Math.round(value).toLocaleString("en-US");
  const time = $derived(
    Math.floor(report.seconds / 60) +
      ":" +
      String(Math.floor(report.seconds % 60)).padStart(2, "0"),
  );
  const rows = $derived([
    ["Flight time", time, ""],
    ["Top speed", whole(report.topSpeed), "kt"],
    ["Highest altitude", whole(report.topAltitude), "ft"],
    ["Peak load", report.topLoad.toFixed(1), "g"],
    ...(report.bandits
      ? [
          [
            "Fighters down",
            report.roam
              ? String(report.kills)
              : `${report.kills} / ${report.bandits}`,
            "",
          ],
          ["Cannon hits", whole(report.hits), ""],
        ]
      : []),
  ]);
</script>

<section aria-labelledby="report-title" class={{ expanded }}>
  <div class="summary">
    <div role="status">
      <h2 id="report-title">
        {replay ? "Replay · " : ""}{report.shotDown
          ? "Shot down · "
          : ""}{report.surface} impact
      </h2>
      <div class="readings">
        {whole(report.speed)} kt <span>Impact speed</span>
        <i></i>
        {whole(Math.max(0, report.sink))} fpm <span>Descent</span>
      </div>
    </div>
    <div class="actions">
      <button aria-expanded={expanded} onclick={() => (expanded = !expanded)}>
        Flight data <ChevronUp />
      </button>
      <button
        class="home"
        aria-label="Main menu"
        title="Main menu"
        onclick={onmenu}
      >
        <House />
      </button>
      <button class="retry" onclick={onretry}><RotateCcw />Retry</button>
    </div>
  </div>
  {#if expanded}
    <dl>
      {#each rows as [name, value, unit]}
        <div>
          <dt>{name}</dt>
          <dd>{value} <small>{unit}</small></dd>
        </div>
      {/each}
    </dl>
    <div class="starts">
      <button onclick={() => onstart("carrier")}>Carrier <kbd>1</kbd></button>
      {#if !report.roam}
        <button onclick={() => onstart("runway")}>Runway <kbd>R</kbd></button>
        {#if !report.bandits}
          <button onclick={() => onstart("coast")}>Coast <kbd>O</kbd></button>
        {/if}
        <button onclick={() => onstart("dogfight")}>
          Dogfight <kbd>4</kbd>
        </button>
      {/if}
    </div>
  {/if}
</section>

<style>
  section {
    position: fixed;
    inset: auto 0 0;
    box-sizing: border-box;
    max-height: 100dvh;
    overflow: auto;
    padding: 88px clamp(20px, 3.2vw, 64px)
      max(28px, env(safe-area-inset-bottom));
    background: linear-gradient(transparent, #04090f99 52%, #04090fe8);
    animation: reveal 0.38s 3s backwards;
    pointer-events: none;
  }
  .expanded {
    background: linear-gradient(transparent, #04090ff2 78px, #04090ff7);
    pointer-events: auto;
  }
  .summary,
  .readings,
  .actions,
  .starts {
    display: flex;
    align-items: center;
  }
  .summary {
    justify-content: space-between;
    gap: 18px;
    flex-wrap: wrap;
    text-shadow: 0 1px 6px #0008;
  }
  h2 {
    margin: 0 0 6px;
    font-size: clamp(22px, 2.2vw, 30px);
    font-weight: 560;
    letter-spacing: -0.035em;
  }
  .readings {
    gap: 6px;
    font-size: 14px;
    font-weight: 550;
  }
  .readings i {
    margin: 0 7px;
    width: 1px;
    height: 12px;
    background: #ffffff57;
  }
  .readings span {
    color: #c4cbd2;
    font-weight: 400;
    font-size: 13px;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(110px, 1fr));
    gap: 14px 20px;
    border-top: var(--border);
    padding-top: 17px;
    margin: 20px 0;
  }
  dt {
    color: var(--muted);
    font-size: 12px;
  }
  dd {
    margin: 2px 0 0;
    font: 24px var(--instrument);
  }
  small {
    font-size: 13px;
    color: var(--muted);
  }
  .starts {
    flex-wrap: wrap;
  }
  .actions,
  .starts {
    gap: 8px;
    pointer-events: auto;
  }
  button {
    height: 40px;
    font-weight: 500;
    border-radius: 8px;
    background: #161e27a6;
    border: 1px solid #ffffff3d;
    backdrop-filter: blur(14px);
  }
  button:hover {
    background: #45505d;
  }
  button[aria-expanded="true"] :global(svg) {
    transform: rotate(180deg);
  }
  .home {
    padding: 0 11px;
  }
  .retry {
    background: #f5f7fa;
    color: #0c151d;
    padding: 0 20px;
    font-weight: 620;
  }
  .retry:hover {
    background: #dce5ec;
  }
  @media (max-width: 670px) {
    section {
      padding: 78px 16px max(16px, env(safe-area-inset-bottom));
    }
    .actions {
      width: 100%;
    }
    .retry {
      flex: 1;
    }
    button {
      padding-inline: 10px;
      gap: 6px;
    }
  }
</style>
