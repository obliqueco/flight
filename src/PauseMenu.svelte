<script lang="ts">
  import {
    Aperture,
    EyeOff,
    House,
    Keyboard,
    Play,
    RotateCcw,
    Settings as Gear,
  } from "lucide-svelte";

  let {
    onresume,
    oncontrols,
    onsettings,
    onhide,
    onphoto,
    onrestart,
    onmenu,
    armed,
    onloadout,
  }: {
    onresume: () => void;
    oncontrols: () => void;
    onsettings: () => void;
    onhide: () => void;
    onphoto: () => void;
    onrestart: () => void;
    onmenu: () => void;
    armed: boolean;
    onloadout: (armed: boolean) => void;
  } = $props();
</script>

<div class="shade">
  <section class="glass" aria-labelledby="pause-title">
    <h2 id="pause-title">Flight paused</h2>
    <div class="actions">
      <button class="primary" onclick={onresume}>
        <Play fill="currentColor" />Resume <kbd>Space</kbd>
      </button>
      <button onclick={onphoto}><Aperture />Photo mode <kbd>F8</kbd></button>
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
    </div>
    <div class="leave">
      <button onclick={onrestart}><RotateCcw />Restart flight</button>
      <button onclick={onmenu}><House />Main menu</button>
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
  .actions {
    display: grid;
    gap: 8px;
  }
  .actions {
    grid-template-columns: repeat(3, 1fr);
  }
  .primary {
    grid-column: span 2;
  }
  .leave {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    margin-top: 12px;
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
  }
</style>
