<script lang="ts">
  import {
    Aperture,
    Box,
    ArrowLeft,
    Eye,
    Keyboard,
    Plane,
    Settings as Gear,
    SlidersHorizontal,
    Target,
  } from "lucide-svelte";
  import type { Start } from "./controls";
  import { timeModes, type TimeMode } from "./daytime";
  import { weatherModes, type WeatherMode } from "./weather";
  import Scenarios from "./Scenarios.svelte";
  import Airshow from "./Airshow.svelte";

  let {
    page = $bindable(),
    enemies = $bindable(),
    weather = $bindable(),
    time = $bindable(),
    onroam,
    onstart,
    onphoto,
    oncontrols,
    onsettings,
    onjet,
    onairshow,
    onsandbox,
  }: {
    page: "home" | "roam" | "scenarios" | "airshow";
    enemies: boolean;
    weather: WeatherMode;
    time: TimeMode;
    onroam: () => void;
    onstart: (start: Start) => void;
    onphoto: () => void;
    oncontrols: () => void;
    onsettings: () => void;
    onjet: () => void;
    onairshow: (count: number, dogfight: boolean) => void;
    onsandbox: () => void;
  } = $props();
</script>

<main class={page}>
  <div class="panel">
    {#if page === "home"}
      <h1><img src="./vector.svg" alt="" />Vector</h1>
      <nav class="menu" aria-label="Main menu">
        <button class="primary" onclick={() => (page = "roam")}>
          <Plane />Free roam
        </button>
        <button onclick={() => (page = "scenarios")}>
          <Target />Scenarios
        </button>
        <button onclick={() => (page = "airshow")}>
          <Eye />Airshow
        </button>
        <button onclick={onsandbox}><Box />Sandbox</button>
        <button onclick={onphoto}><Aperture />Photo mode</button>
        <button onclick={oncontrols}><Keyboard />Controls</button>
        <button onclick={onsettings}><Gear />Settings</button>
        <button onclick={onjet}><SlidersHorizontal />Jet performance · Dev</button>
      </nav>
    {:else}
      <header>
        <button class="back" title="Back (Esc)" onclick={() => (page = "home")}>
          <ArrowLeft />
        </button>
        <h2>
          {page === "roam"
            ? "Free roam"
            : page === "airshow"
              ? "Airshow"
              : "Scenarios"}
        </h2>
      </header>
      {#if page === "roam"}
        <h3 id="enemies-label">Enemies</h3>
        <div class="choice" role="group" aria-labelledby="enemies-label">
          <button aria-pressed={enemies} onclick={() => (enemies = true)}>
            On
          </button>
          <button aria-pressed={!enemies} onclick={() => (enemies = false)}>
            Off
          </button>
        </div>
        <p>
          {#if enemies}
            Two hostile carriers defend the airspace around them. Cross into it
            and they fire on you and launch fighters. Two missile hits put a
            carrier out of action.
          {:else}
            Open skies. Both of our carriers and the airfield are yours to use.
          {/if}
        </p>
        <ul aria-label="Map colors">
          <li class="friendly">Friendly carrier</li>
          {#if enemies}<li class="hostile">Hostile carrier</li>{/if}
        </ul>
        <h3 id="weather-label">Weather</h3>
        <div class="choice sky" role="group" aria-labelledby="weather-label">
          {#each weatherModes as mode (mode)}
            <button
              aria-pressed={weather === mode}
              onclick={() => (weather = mode)}
            >
              {mode}
            </button>
          {/each}
        </div>
        {#if weather === "Storm"}
          <p class="forecast">
            Fly north from the carrier to reach the first storm.
          </p>
        {/if}
        <h3 id="time-label">Time of day</h3>
        <div class="choice sky" role="group" aria-labelledby="time-label">
          {#each timeModes as mode (mode)}
            <button aria-pressed={time === mode} onclick={() => (time = mode)}>
              {mode}
            </button>
          {/each}
        </div>
        <button class="primary launch" onclick={onroam}><Plane />Start</button>
      {:else if page === "airshow"}
        <Airshow onstart={onairshow} />
      {:else}
        <Scenarios {onstart} />
      {/if}
    {/if}
  </div>
</main>

<style>
  main {
    position: fixed;
    inset: 0;
    box-sizing: border-box;
    display: grid;
    align-items: center;
    padding: 24px clamp(16px, 7vw, 110px);
    overflow: auto;
    background: linear-gradient(90deg, #060d13e0, #060d1399 38%, #060d1300 75%);
  }
  .panel {
    width: min(320px, 100%);
  }
  .roam .panel {
    width: min(400px, 100%);
  }
  .scenarios .panel {
    width: min(720px, 100%);
  }
  .airshow .panel {
    width: min(420px, 100%);
  }
  .scenarios {
    background: #060d13b3;
  }
  h1 {
    display: flex;
    align-items: center;
    gap: 16px;
    margin: 0 0 32px;
    font: 52px/1 var(--instrument);
  }
  img {
    width: 52px;
  }
  nav.menu {
    position: static;
    display: grid;
    gap: 8px;
    background: none;
  }
  nav.menu button {
    width: 100%;
    height: 46px;
    padding: 0 16px;
    justify-content: flex-start;
    border: var(--border);
    background: var(--panel);
    font-size: 15px;
  }
  nav.menu button:hover {
    background: #1c2a36e6;
  }
  nav.menu .primary,
  .launch {
    border-color: transparent;
    background: var(--amber);
  }
  nav.menu .primary:hover {
    background: #ffc873;
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 24px;
  }
  .back {
    width: 38px;
    height: 38px;
    padding: 0;
  }
  h3 {
    margin-bottom: 8px;
  }
  .choice {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .sky {
    grid-template-columns: repeat(5, 1fr);
    gap: 6px;
    margin-bottom: 24px;
  }
  .sky button {
    padding: 0;
    font-size: 13px;
  }
  .choice button {
    background: var(--panel);
  }
  .choice [aria-pressed="true"] {
    background: #6fcbff1f;
    border-color: #6fcbff80;
    color: var(--accent);
  }
  p {
    min-height: 4.5em;
    margin: 16px 0;
    line-height: 1.5;
  }
  .forecast {
    min-height: 0;
    margin: -15px 0 20px;
    font-size: 13px;
  }
  ul {
    display: flex;
    gap: 20px;
    margin: 0 0 24px;
    padding: 0;
    list-style: none;
    font-size: 13px;
  }
  li::before {
    content: "";
    display: inline-block;
    width: 9px;
    height: 9px;
    margin-right: 8px;
    background: currentColor;
  }
  .friendly {
    color: var(--accent);
  }
  .hostile {
    color: var(--danger);
  }
  .hostile::before {
    rotate: 45deg;
  }
  .launch {
    width: 100%;
    height: 46px;
    font-size: 15px;
  }
  @media (max-height: 560px) {
    main {
      align-items: start;
    }
  }
</style>
