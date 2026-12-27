<script lang="ts">
  import { onMount } from "svelte";
  import {
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ChevronsDown,
    ChevronsUp,
    Pause,
    RotateCcw,
    RotateCw,
    X,
  } from "lucide-svelte";
  import { label, pressed, readAxes, type Action } from "./controls";
  import { flightConfig } from "./flight";

  let {
    keys,
    invertPitch,
    onclose,
  }: {
    keys: ReadonlySet<string>;
    invertPitch: boolean;
    onclose: () => void;
  } = $props();

  const layout = $derived([
    ["morePower", "Throttle up", ChevronsUp],
    ["rollLeft", "Roll left", RotateCcw],
    [
      "pitchForward",
      invertPitch ? "Pitch up" : "Pitch down",
      invertPitch ? ArrowUp : ArrowDown,
    ],
    ["rollRight", "Roll right", RotateCw],
    ["lessPower", "Throttle down", ChevronsDown],
    ["steerLeft", "Steer left", ArrowLeft],
    [
      "pitchBack",
      invertPitch ? "Pitch down" : "Pitch up",
      invertPitch ? ArrowDown : ArrowUp,
    ],
    ["steerRight", "Steer right", ArrowRight],
  ] as const);
  const axes = $derived.by(() => {
    const values = new Float32Array(5);
    readAxes(keys, invertPitch, flightConfig.precisionScale, values);
    return values;
  });
  const groups = [
    [
      "Aircraft",
      [
        ["gear", "Landing gear"],
        ["flaps", "Cycle flaps"],
        ["airBrake", "Air brake"],
        ["brakes", "Wheel brakes", "Hold"],
        ["fine", "Fine control", "Hold"],
        ["cannon", "Cannon", "Hold"],
        ["flares", "Flares · fighter missiles"],
        ["chaff", "Chaff · ship missiles"],
        ["lock", "Lock / release target"],
        ["nextSection", "Carrier aim point"],
        ["fire", "Fire missile"],
        ["missileCamera", "Follow missile / watch launch"],
      ],
    ],
    [
      "View & sound",
      [
        ["camera", "Cycle camera"],
        ["photo", "Photo mode", "Shift + P"],
        ["telemetry", "Telemetry"],
        ["interface", "Hide HUD"],
        ["sound", "Mute sound"],
        ["settings", "Settings"],
      ],
    ],
    [
      "Flight starts",
      [
        ["carrier", "Carrier launch"],
        ["southFinal", "South carrier final"],
        ["northFinal", "North carrier final"],
        ["dogfight", "Dogfight · 3 fighters"],
        ["runway", "Restart on runway"],
        ["final", "Short final"],
        ["coast", "Coastal flight"],
        ["low", "Low pass"],
        ["cruise", "Cruise at 36,000 ft"],
      ],
    ],
  ] as const satisfies readonly [
    string,
    readonly [Action, string, string?][],
  ][];

  let dialog: HTMLDialogElement;
  onMount(() => dialog.showModal());
</script>

<dialog
  class="glass"
  bind:this={dialog}
  aria-labelledby="controls-title"
  closedby="any"
  oncancel={onclose}
>
  <header>
    <h2 id="controls-title">Flight controls</h2>
    <span><Pause size={11} fill="currentColor" />Paused</span>
    <button class="close" title="Close controls (Esc)" onclick={onclose}>
      <X />
    </button>
  </header>
  <p>Try the keys here without moving the jet.</p>
  <div class="practice">
    <div class="keyboard">
      {#each layout as [action, name, Icon]}
        <div
          class={[
            "key",
            {
              power: action === "morePower" || action === "lessPower",
              held: pressed(keys, action),
            },
          ]}
        >
          <kbd>{label(action)}</kbd><Icon size={18} strokeWidth={1.8} />
          <span>{name}</span>
        </div>
      {/each}
    </div>
    <svg
      class="stick"
      viewBox="-60 -60 120 136"
      role="img"
      aria-label="Stick and rudder position"
    >
      <path class="guide" d="M-54 -54H54V54H-54ZM0 -54V54M-54 0H54M-54 68H54" />
      <path class="rod" d="M0 0L{axes[1] * 44} {axes[0] * 44}" />
      <circle cx={axes[1] * 44} cy={axes[0] * 44} r="8" />
      <rect x={axes[2] * 48 - 4} y="61" width="8" height="14" rx="1" />
    </svg>
  </div>
  <p class="tip">
    Click the scene to steer the white ring. If capture fails, drag to steer.
    Sweep sideways or hold A/D for tight turns. W/S adjusts pitch. Hold Z for
    fine aim. Guide the amber cross to the blue lead circle and hold left click
    when it turns green. Right click or N locks a target. Enter launches a
    missile. Esc frees the mouse.
  </p>
  <div class="groups">
    {#each groups as [title, items]}
      <div>
        <h3>{title}</h3>
        {#each items as [action, name, mode]}
          <div class="binding">
            <kbd class={{ held: pressed(keys, action) }}>{label(action)}</kbd>
            {name}
            {#if mode}<small>{mode}</small>{/if}
          </div>
        {/each}
      </div>
    {/each}
  </div>
  <div class="bottom">
    <span><kbd>Space</kbd> Pause / resume</span>
    <span><kbd>H</kbd> Controls</span>
    <span><kbd>Esc</kbd> Close</span>
  </div>
</dialog>

<style>
  dialog.glass {
    box-sizing: border-box;
    width: 760px;
    max-width: calc(100vw - 24px);
    max-height: calc(100dvh - 24px);
    padding: 26px 30px 0;
    color: white;
  }
  dialog::backdrop {
    background: #060d1373;
  }
  header,
  header span,
  .binding,
  .bottom,
  .bottom span {
    display: flex;
    align-items: center;
  }
  header span {
    color: var(--amber);
    font-size: 12px;
    gap: 6px;
    margin-left: 16px;
  }
  p {
    margin: 6px 0 20px;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.5;
  }
  .practice {
    display: grid;
    grid-template-columns: 1fr 142px;
    gap: 18px;
    align-items: center;
  }
  .stick {
    width: 100%;
    fill: var(--amber);
  }
  .guide {
    fill: none;
    stroke: #ffffff4d;
  }
  .rod {
    stroke: var(--amber);
    stroke-width: 3;
  }
  .stick circle,
  .stick rect,
  .rod {
    transition: all 0.08s;
  }
  .keyboard {
    display: grid;
    grid-template-columns: 1.16fr repeat(3, 1fr);
    gap: 9px;
  }
  .key {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    gap: 10px 2px;
    padding: 12px 14px 14px;
    background: #ffffff12;
    border: var(--border);
    border-radius: 4px;
    box-shadow: inset 0 -3px #0000004d;
    color: #d6e6f4;
    font-size: 13px;
    transition:
      background-color 0.1s,
      transform 0.1s;
  }
  .key kbd {
    padding: 0;
    border: 0;
    color: white;
    font-size: 20px;
  }
  .key :global(svg) {
    color: var(--muted);
  }
  .key span {
    grid-column: 1 / -1;
  }
  .power {
    background: #ffb23e14;
    border-color: #ffb23e66;
  }
  .power :global(svg),
  .power kbd {
    color: var(--amber);
  }
  .held {
    background: var(--amber);
    border-color: var(--amber);
    color: #1c1203;
    transform: translateY(2px);
  }
  .held kbd,
  .held :global(svg) {
    color: inherit;
  }
  .tip {
    margin: 12px 0 20px;
    font-size: 12px;
  }
  .groups {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 24px;
    border-block: var(--border);
    padding: 20px 0 16px;
  }
  h3 {
    margin: 0 0 10px;
  }
  .binding {
    min-height: 34px;
    font-size: 13px;
    gap: 9px;
    color: #edf5fc;
  }
  .binding kbd {
    box-sizing: border-box;
    min-width: 26px;
    text-align: center;
    padding: 2px 4px 3px;
  }
  small {
    font-size: 11px;
    color: var(--muted);
  }
  .bottom {
    gap: 24px;
    padding: 16px 0 19px;
    font-size: 12px;
    color: var(--muted);
  }
  .bottom span {
    gap: 8px;
  }
  .bottom span:last-child {
    margin-left: auto;
  }
  @media (max-width: 625px) {
    dialog.glass {
      padding: 20px 16px 0;
    }
    h2 {
      font-size: 20px;
    }
    .practice {
      grid-template-columns: 1fr;
    }
    .stick {
      display: none;
    }
    .keyboard,
    .bottom {
      gap: 5px;
    }
    .key {
      padding: 9px 6px 11px;
      font-size: 11px;
      gap: 6px 0;
    }
    .key kbd {
      font-size: 14px;
    }
    .key :global(svg) {
      width: 14px;
    }
    .groups {
      grid-template-columns: repeat(auto-fit, minmax(142px, 1fr));
      gap: 16px 8px;
    }
    .binding {
      font-size: 12px;
      gap: 6px;
    }
    .bottom span:nth-child(2) {
      display: none;
    }
  }
  @media (max-width: 380px) {
    .key :global(svg),
    header span {
      display: none;
    }
    .key {
      text-align: center;
    }
  }
</style>
