<script lang="ts">
  import { Plane, Swords } from "lucide-svelte";

  let { onstart }: { onstart: (count: number, dogfight: boolean) => void } =
    $props();

  let count = $state(2);
  let mode = $state<"flyby" | "dogfight">("flyby");
</script>

<section class="airshow" aria-labelledby="airshow-title">
  <h3 id="airshow-title">Watch the formation</h3>
  <p>
    Sit on the carrier deck while AI fighters cross the scene through a
    rotating sequence of deck-mounted cameras. Choose a formation flyby or put
    two aircraft into a turning dogfight.
  </p>

  <h3 id="count-title">Aircraft</h3>
  <div class="choice" role="group" aria-labelledby="count-title">
    {#each [1, 2, 3] as option}
      <button
        aria-pressed={count === option}
        onclick={() => (count = option)}
      >
        {option}
      </button>
    {/each}
  </div>

  <h3 id="mode-title">Show</h3>
  <div class="modes" role="group" aria-labelledby="mode-title">
    <button
      class={{ active: mode === "flyby" }}
      aria-pressed={mode === "flyby"}
      onclick={() => (mode = "flyby")}
    >
      <Plane />Flybys
      <small>Formation passes</small>
    </button>
    <button
      class={{ active: mode === "dogfight" }}
      aria-pressed={mode === "dogfight"}
      onclick={() => {
        mode = "dogfight";
        count = 2;
      }}
    >
      <Swords />Dogfight
      <small>Two fighters</small>
    </button>
  </div>

  <button
    class="primary launch"
    onclick={() => onstart(mode === "dogfight" ? 2 : count, mode === "dogfight")}
  >
    <Plane />Start airshow
  </button>
</section>

<style>
  .airshow {
    display: grid;
    gap: 12px;
  }
  p {
    margin: 0 0 10px;
    line-height: 1.5;
  }
  .choice,
  .modes {
    display: grid;
    gap: 8px;
  }
  .choice {
    grid-template-columns: repeat(3, 1fr);
  }
  .choice button,
  .modes button {
    background: var(--panel);
  }
  [aria-pressed="true"],
  .active {
    background: #6fcbff1f !important;
    border-color: #6fcbff80 !important;
    color: var(--accent);
  }
  .modes {
    grid-template-columns: 1fr 1fr;
  }
  .modes button {
    min-height: 62px;
    display: grid;
    grid-template-columns: auto 1fr;
    justify-content: start;
    text-align: left;
  }
  small {
    color: var(--muted);
  }
  .launch {
    width: 100%;
    height: 46px;
    margin-top: 8px;
  }
  @media (max-width: 460px) {
    .modes {
      grid-template-columns: 1fr;
    }
  }
</style>
