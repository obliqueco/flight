<script lang="ts">
  import { defaults, groups, restore } from "./jetSetup";
  let {
    close,
    apply,
  }: {
    close: () => void;
    apply: (values: Record<string, number>) => Promise<void>;
  } = $props();
  let values = $state<Record<string, number>>({ ...(restore() ?? defaults) });
  let busy = $state(false);
  let failed = $state(false);

  async function launch() {
    if (busy) return;
    busy = true;
    failed = false;
    try {
      await apply({ ...values });
    } catch {
      failed = true;
      busy = false;
    }
  }
</script>

<svelte:window
  onkeydown={(event) => {
    if (!busy && event.key === "Escape") {
      event.preventDefault();
      close();
    }
  }}
/>
<main>
  <form
    onsubmit={(event) => {
      event.preventDefault();
      launch();
    }}
  >
    <strong>VECTOR / DEV</strong>
    <h1>Jet performance</h1>
    <p>Applies until you close this tab. Reloads keep these settings.</p>
    <div>
      {#each Object.entries(groups) as [title, fields]}
        <section>
          <h2>{title}</h2>
          {#each fields as [key, label, , min, max]}
            <label>
              {label}
              <input
                type="number"
                disabled={busy}
                required
                min={key === "maxthrust" ? values.milthrust : min}
                {max}
                step="any"
                bind:value={values[key]}
              />
            </label>
          {/each}
        </section>
      {/each}
    </div>
    <p>
      Speed limit: 0 keeps stock protection. A custom limit reduces throttle
      over the last 5% and replaces pressure protection. Dives can exceed it.
    </p>
    {#if failed}<p role="alert">
        Could not load this setup. Check your connection or try default values.
      </p>{/if}
    <footer>
      <button type="button" disabled={busy} onclick={close}>Back</button>
      <button
        type="button"
        disabled={busy}
        onclick={() => (values = { ...defaults })}
      >
        Reset defaults
      </button>
      <button type="submit" disabled={busy}>
        {busy ? "Applying…" : "Apply to session"}
      </button>
    </footer>
  </form>
</main>

<style>
  main {
    position: fixed;
    inset: 0;
    height: 100dvh;
    overflow: auto;
    display: grid;
    background: radial-gradient(ellipse at top, #23445c, #07121c);
  }
  form {
    margin: auto;
    width: min(960px, 90vw);
    padding: 32px 0;
  }
  strong,
  h2 {
    color: var(--accent);
    letter-spacing: 0.12em;
    font-size: 12px;
    text-transform: uppercase;
  }
  h1 {
    margin: 8px 0;
  }
  p {
    color: var(--muted);
    line-height: 1.5;
  }
  div {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(280px, 100%), 1fr));
    gap: 12px;
    margin: 24px 0;
  }
  section {
    background: var(--panel);
    border: var(--border);
    padding: 16px;
    border-radius: 8px;
  }
  label,
  footer {
    flex-wrap: wrap;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }
  label {
    margin-top: 10px;
    font-size: 13px;
  }
  input {
    width: 84px;
    background: #ffffff0c;
    border: var(--border);
    color: white;
    font: inherit;
    padding: 7px;
    border-radius: 4px;
  }
  footer {
    margin-top: 22px;
  }
  button {
    padding: 12px;
  }
  button[type="submit"] {
    background: var(--accent);
    color: #07121c;
    font-weight: 650;
  }
</style>
