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

## License

Vector’s original work is [MIT licensed](LICENSE). Third-party components and assets retain their own terms, including [JSBSim (LGPL)](public/jsbsim/COPYING.txt) and the [F-16 model (GPL)](public/jsbsim/GPL.txt).
