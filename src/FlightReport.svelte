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
  import { House, Plane, RotateCcw } from "lucide-svelte";
  import type { Start } from "./controls";

  let {
    report,
    onstart,
    onmenu,
  }: {
    report: Report;
    onstart: (start: Start) => void;
    onmenu: () => void;
  } = $props();

  const whole = (value: number) => Math.round(value).toLocaleString("en-US");
  const time = $derived(
    Math.floor(report.seconds / 60) +
      ":" +
      String(Math.floor(report.seconds % 60)).padStart(2, "0"),
  );
  const rows = $derived([
    ["Impact speed", whole(report.speed), "kt"],
    ["Descent rate", whole(Math.max(0, report.sink)), "fpm"],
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

<section class="glass" aria-labelledby="report-title">
  <div role="status">
    <h2 id="report-title">
      {report.shotDown ? "Shot down · " : ""}{report.surface} impact
    </h2>
  </div>
  <dl>
    {#each rows as [name, value, unit]}
      <div>
        <dt>{name}</dt>
        <dd>{value} <small>{unit}</small></dd>
      </div>
    {/each}
  </dl>
  <div class="actions">
    <button
      class={{ primary: report.roam || !report.bandits }}
      onclick={() => onstart("carrier")}
    >
      <RotateCcw />Carrier launch <kbd>1</kbd>
    </button>
    {#if !report.roam}
      <button onclick={() => onstart("runway")}>Runway <kbd>R</kbd></button>
      {#if !report.bandits}
        <button onclick={() => onstart("coast")}>Coast <kbd>O</kbd></button>
      {/if}
      <button
        class={{ primary: !!report.bandits }}
        onclick={() => onstart("dogfight")}
      >
        <Plane />Dogfight <kbd>4</kbd>
      </button>
    {/if}
    <button onclick={onmenu}><House />Main menu</button>
  </div>
</section>

<style>
  section {
    position: fixed;
    box-sizing: border-box;
    left: 50%;
    bottom: max(24px, env(safe-area-inset-bottom));
    width: min(620px, 100vw - 24px);
    transform: translateX(-50%);
    padding: 20px 24px 24px;
    border-top: 3px solid var(--danger);
    animation: reveal 0.45s 1.2s backwards;
  }
  h2 {
    margin: 0 0 14px;
  }
  dl {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 14px 20px;
    margin: 0 0 20px;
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
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .actions button {
    flex: 1 1 auto;
  }
  @media (max-height: 500px) {
    section {
      padding-block: 12px;
    }
    dl {
      grid-template-columns: repeat(6, auto);
      margin-bottom: 12px;
    }
    dd {
      font-size: 18px;
    }
  }
</style>
