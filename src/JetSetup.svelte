<script lang="ts">
  import { applySetup, defaults, groups, restore } from "./jetSetup";
  let { start }: { start: () => void } = $props();
  const saved = restore();
  let open = $state(!saved);
  let values = $state<Record<string, number>>({ ...defaults });

  function launch(setup: Record<string, number>) {
    applySetup(setup);
    open = false;
    start();
  }
  if (saved) launch(saved);
</script>

{#if open}
  <main>
    <form
      onsubmit={(event) => {
        event.preventDefault();
        launch({ ...values });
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
      <footer>
        <button type="button" onclick={() => (values = { ...defaults })}>
          Reset defaults
        </button>
        <button type="submit">Continue to flight</button>
      </footer>
    </form>
  </main>
{/if}

<style>
  main {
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
