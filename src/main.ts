import { mount } from "svelte";
import App from "./App.svelte";
const target = document.getElementById("app")!;
function start() {
  mount(App, { target });
}

if (import.meta.env.DEV) {
  import("./JetSetup.svelte").then(({ default: JetSetup }) =>
    mount(JetSetup, { target, props: { start } }),
  );
} else start();
