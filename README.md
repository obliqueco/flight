# Vector

A browser flight simulator built with WebGPU and JSBSim. Launch from a carrier, dogfight three AI jets, and try to land back on deck.

**It’s incredibly hard to play.** Choose **Free roam** with enemies off to explore, or turn them on and take on two hostile carriers. Pick the weather too, from clear skies to a full thunderstorm, and the time of day. Press **O** to practise over open water, or **4** to jump straight into a dogfight.

## Controls

- **Mouse** to steer, **A / D** for tight turns, **W / S** to pitch down or up. Hold **Z** for fine aim.
- Hold **Shift** to launch. **Shift / Ctrl** increase or decrease throttle.
- Aim the amber cross at the blue lead circle. Hold **left click** when it turns green. **Right click** locks a target; **Enter** fires a missile.
- **H** opens the controls. **Space** pauses.
- **Shift + P** or **F8** opens [Photo mode](FLIGHT_MANUAL.md#photo-mode). Drag your jet or add fighters, freeze their cannon fire and render a full-quality PNG.

## Run locally

Use Node.js 24, stable Rust and a browser with WebGPU enabled.

Flight automatically enables HDR when the display reports high dynamic range and the browser supports extended WebGPU tone mapping. Moving the window to an SDR display restores standard output. Photo mode previews follow the display; PNG exports remain SDR.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
npm ci
npm run dev
```

Open the localhost URL printed by Vite. See the [flight manual](FLIGHT_MANUAL.md) for landings, [Vercel deployment](FLIGHT_MANUAL.md#vercel) and credits.

## Engine and game

Vector uses [Strata](https://github.com/obliqueco/strata), a separate MIT-licensed Rust and WebGPU game engine. A normal build downloads the pinned public revision; a sibling checkout is not required.

- [vector-game](crates/vector) owns the flight world, aircraft, rules, missions, asset data and game-specific WGSL. Its only direct Rust dependency, at build time and runtime, is `strata-engine`. `Game<R: Renderer>` submits its scene through the engine API and also runs against a headless recorder.
- [vector-web](crates/web) binds the game to WebAssembly. [src/game.ts](src/game.ts) loads it and the aircraft model. Svelte handles UI and input. The browser uses `@strata/engine` for the frame loop, fixed stepping, JSBSim memory access, audio paths, texture packing and streaming.
- Strata owns the wgpu renderer, camera and temporal state, spatial queries, terrain, weather, sea, reflection and audio systems. Its [standalone example](https://github.com/obliqueco/strata/blob/main/examples/orbit.rs) does not depend on Vector.

To upgrade Strata, put the same full Git SHA in the workspace dependency in `Cargo.toml` and the archive URL in `package.json`. Run `cargo check`, `npm install`, then `npm run check:engine`. Commit both lockfiles with the manifest changes. The check rejects extra game dependencies or mismatched engine revisions.

```sh
npm run check:engine
cargo test --locked
npm test
npm run build
```

**Rendering:** Medium and higher support software triangle ray tracing for nearby glossy reflections and the jet reflected on wet surfaces. Toggle it in Settings (**G**). Primary visibility still uses rasterization, with a separate sea mirror and an environment probe for distant light. Damaged geometry can fall back to the probe. This is not full-scene path tracing and does not require a hardware ray-tracing extension.

## Reference flight

Open `/?reference=procedural` or `/?reference=kalalau` at the same viewport size. Both fly the same seeded coastal approach in clear daylight on High, SDR, stepping at 1/60 s. The view freezes after 480 steps. Add `&frame=120` for a two-second still; reload to replay. The browser console logs median and p95 frame intervals and available GPU timings in milliseconds after excluding 60 warm-up frames. Simulation time is fixed, not wall time.

`&scene=runway&weather=Rain`, `&scene=carrier&weather=Storm`, `&scene=carrier&launch=1` and `&scene=dogfight&weather=Overcast` select other workloads. Use `&adaptive=1` for normal frame pacing or `&rays=0` to disable triangle reflections. Reference mode suppresses the HUD and sound and waits for available detail textures before starting.

For close water, open `/?reference=procedural&water=river&adaptive=1`. The `lake`, `river`, `ocean` and `shower` routes move a photo camera across the surface. `river` and `shower` include heavy rain. `skim` holds a jet at 5.8 m and 175 m/s with the Wake camera. These routes use prescribed motion rather than JSBSim controls, so the same water and spray workload can run beyond the normal low-pass crash. They still use the flight clock, collisions, renderer and frame counters; an unexpected impact fails the run.

After `npm run build`, run these from the project root with Chrome installed, or set `CHROME_BIN` to a WebGPU-capable Chromium executable:

```sh
npm run benchmark -- --scenes coast,runway,storm,launch,dogfight,kalalau,sunset,cruise,low --frames 660
npm run benchmark -- --scenes lake,river,ocean,shower,skim --frames 660 --out target/water
npm run benchmark -- --scenes runway --fixed --out target/fixed
npm run benchmark -- --scenes runway --fixed --no-rays --out target/no-rays
```

The benchmark defaults to High, adaptive resolution and a 1920 × 1080 viewport. Use `--size 1280x720` or `--quality Medium` to change them. Each run saves screenshots and `results.json` in `target/benchmark` or `--out`. Compare equal routes and lengths. The low pass ends in a crash; use `--frames 112` for the approach only. FPS uses elapsed frame intervals, not the physics tick rate. A gap over 25 ms counts as a missed 60 Hz interval. The report includes actual GPU submissions, frames with ray tracing enabled, wet-plane dispatches, GPU timestamps when supported, and internal scale relative to the preset. Adaptive resolution targets the display cadence, not a guaranteed minimum.

Only the Kalalau route blends a rotated, resampled elevation patch into the eastern mountains. This is a terrain experiment, not a geographic reproduction. `public/terrain/kalalau.u16` is a 512 × 512 little-endian grid in metres, from [Mapzen Terrain Tiles](https://registry.opendata.aws/terrain-tiles/) (Terrarium, zoom 13, x 462–463, y 3578–3579, north up). Decode each RGB pixel as `max(0, 256*R + G - 32768 + floor(B/128))`.

United States 3DEP (formerly NED) and global GMTED2010 and SRTM terrain data courtesy of the U.S. Geological Survey. Global ETOPO1 terrain data U.S. National Oceanic and Atmospheric Administration. [Source credits](https://github.com/tilezen/joerd/blob/master/docs/attribution.md).

## License

Vector’s original work is [MIT licensed](LICENSE). Third-party components and assets retain their own terms, including [JSBSim (LGPL)](public/jsbsim/COPYING.txt) and the [F-16 model (GPL)](public/jsbsim/GPL.txt).

The sea spectrum, wave crests, buoyancy, drag, cloud density, atmospheric scattering, altitude-dependent sunlight and camera metering are adapted from [Overclock.js](https://github.com/Cookiebubba/Overclock.js/tree/e2c84df5ef2264b46ee386291780b9ebbe94620a/engine/src) ([MIT](public/Overclock-LICENSE.txt)). The generated wave spectrum, sky radiance table and their [generators](https://github.com/obliqueco/strata/tree/main/tools) now live in Strata.
