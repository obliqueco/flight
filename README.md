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

## Reference flight

Open `/?reference=procedural` or `/?reference=kalalau` at the same viewport size. Both fly the same seeded coastal approach in clear daylight on High, SDR, stepping at 1/60 s. The view freezes after 480 steps. Add `&frame=120` for a two-second still; reload to replay. The browser console logs median and p95 frame intervals and available GPU timings in milliseconds after excluding 60 warm-up frames. Simulation time is fixed, not wall time.

Only the Kalalau route blends a rotated, resampled elevation patch into the eastern mountains. This is a terrain experiment, not a geographic reproduction. `public/terrain/kalalau.u16` is a 512 × 512 little-endian grid in metres, from [Mapzen Terrain Tiles](https://registry.opendata.aws/terrain-tiles/) (Terrarium, zoom 13, x 462–463, y 3578–3579, north up). Decode each RGB pixel as `max(0, 256*R + G - 32768 + floor(B/128))`.

United States 3DEP (formerly NED) and global GMTED2010 and SRTM terrain data courtesy of the U.S. Geological Survey. Global ETOPO1 terrain data U.S. National Oceanic and Atmospheric Administration. [Source credits](https://github.com/tilezen/joerd/blob/master/docs/attribution.md).

## License

Vector’s original work is [MIT licensed](LICENSE). Third-party components and assets retain their own terms, including [JSBSim (LGPL)](public/jsbsim/COPYING.txt) and the [F-16 model (GPL)](public/jsbsim/GPL.txt).

The sea spectrum, wave crests, buoyancy, drag, cloud density, atmospheric scattering, altitude-dependent sunlight and camera metering are adapted from [Overclock.js](https://github.com/Cookiebubba/Overclock.js/tree/e2c84df5ef2264b46ee386291780b9ebbe94620a/engine/src) ([MIT](public/Overclock-LICENSE.txt)). Flight includes the generated wave spectrum and sky radiance table. To regenerate them, clone that revision alongside Flight as `../Overclock.js` and run `node tools/sea.mjs` and `node tools/daylight.mjs`. No sibling checkout is needed to build or play.
