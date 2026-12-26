<script lang="ts">
  let {
    steps,
    error,
  }: { steps: { name: string; done: boolean }[]; error: string } = $props();
  const progress = $derived(steps.filter(({ done }) => done).length);
</script>

<main>
  <div>
    <h1><img src="./vector.svg" alt="" />Vector</h1>
    {#if error}
      <p role="alert">{error}</p>
      <button class="primary" onclick={() => location.reload()}>Reload</button>
    {:else}
      <progress max={steps.length} value={progress} aria-label="Loading flight"
      ></progress>
      <ul>
        {#each steps as { name, done } (name)}
          <li class={{ done }}>{name}</li>
        {/each}
      </ul>
    {/if}
  </div>
</main>

<style>
  main {
    position: fixed;
    inset: 0;
    display: grid;
    align-items: end;
    padding: 9vh clamp(24px, 7vw, 110px);
    background: linear-gradient(#17456f, #4c8fc2 62%, #80502b 62.2%, #2e1b0e);
  }
  div {
    width: min(460px, 100%);
  }
  h1 {
    display: flex;
    align-items: center;
    gap: 16px;
    margin: 0 0 24px;
    font: 52px/1 var(--instrument);
  }
  img {
    width: 52px;
  }
  progress {
    appearance: none;
    display: block;
    width: 100%;
    height: 4px;
    border: 0;
    background: #00000059;
  }
  progress::-webkit-progress-bar {
    background: #00000059;
  }
  progress::-webkit-progress-value {
    background: var(--amber);
    transition: width 0.25s;
  }
  progress::-moz-progress-bar {
    background: var(--amber);
  }
  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 20px;
    margin: 14px 0 0;
    padding: 0;
    list-style: none;
    color: #ffffffb3;
    font-size: 13px;
  }
  .done {
    color: white;
  }
  .done::after {
    content: " ✓";
    color: var(--amber);
  }
  p {
    margin: 0 0 18px;
    font-size: 16px;
    line-height: 1.5;
  }
</style>
