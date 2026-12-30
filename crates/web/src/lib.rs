#![cfg(target_arch = "wasm32")]
use strata_engine::{
    math::Vec2,
    render::{Display, GpuRenderer},
};
use vector_game::{Game, Textures};
use wasm_bindgen::prelude::*;
use web_sys::{
    HtmlCanvasElement,
    js_sys::{self, Uint8Array},
};

#[wasm_bindgen]
pub struct Engine(Game<GpuRenderer>);

#[wasm_bindgen]
pub fn jet_maps() -> Vec<Uint8Array> {
    vector_game::jet_maps(|bytes| Uint8Array::from(bytes))
}
#[wasm_bindgen]
pub fn carrier_maps() -> Vec<Uint8Array> {
    vector_game::carrier_maps(|bytes| Uint8Array::from(bytes))
}

#[expect(
    clippy::too_many_arguments,
    reason = "The web ABI borrows each texture array directly"
)]
#[wasm_bindgen]
pub async fn start(
    canvas: HtmlCanvasElement,
    hdr: bool,
    materials: &[u8],
    jet_materials: &[u8],
    deck_paint: &[u8],
    deck_materials: &[u8],
    hull_materials: &[u8],
    fittings: &[u8],
    reference: Option<Vec<u8>>,
) -> Result<Engine, JsValue> {
    console_error_panic_hook::set_once();

    let display = Display::open(canvas, hdr).await?;
    let viewport = display.viewport();
    let seed = if reference.is_some() {
        Vec2::splat(0.312)
    } else {
        Vec2::new(js_sys::Math::random() as f32, js_sys::Math::random() as f32)
    };

    let textures = Textures {
        materials,
        jet_materials,
        deck_paint,
        deck_materials,
        hull_materials,
        fittings,
    };
    let game = Game::new(
        viewport,
        seed,
        reference.as_deref().unwrap_or_default(),
        textures,
        |scene| GpuRenderer::new(display, scene),
    )?;
    Ok(Engine(game))
}
#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(js_name = supportsDetail)]
    pub fn supports_detail(&self) -> bool {
        self.0.renderer.supports_detail()
    }
    #[wasm_bindgen(js_name = uploadDetail)]
    pub fn upload_detail(
        &self,
        layer: u32,
        mip: u32,
        row: u32,
        bytes: &[u8],
    ) -> Result<(), JsValue> {
        Ok(self.0.renderer.upload_detail(layer, mip, row, bytes)?)
    }
    #[wasm_bindgen(js_name = activateDetail)]
    pub fn activate_detail(&mut self, layers: u32) {
        self.0.renderer.activate_detail(layers)
    }
    #[wasm_bindgen(js_name = firstFrameReady)]
    pub fn first_frame_ready(&self) -> js_sys::Promise {
        self.0.renderer.first_frame_ready()
    }
    #[wasm_bindgen(js_name = setQuality)]
    pub fn set_quality(
        &mut self,
        cloud_width: u32,
        reflection_steps: u32,
        probe_hz: u32,
        raindrops: u32,
        epic: bool,
        ray_tracing: bool,
    ) {
        self.0.set_quality(strata_engine::render::Quality {
            cloud_width,
            reflection_steps,
            probe_hz,
            raindrops,
            epic,
            ray_tracing,
        })
    }
    pub fn resize(&mut self, width: u32, height: u32, hdr: bool) {
        self.0.resize(width, height, hdr)
    }
    #[wasm_bindgen(js_name = setRenderScale)]
    pub fn set_render_scale(&mut self, scale: f32, high_refresh: bool) {
        self.0.set_render_scale(scale, high_refresh)
    }
    #[wasm_bindgen(js_name = gpuBusy)]
    pub fn gpu_busy(&self) -> bool {
        self.0.renderer.gpu_busy()
    }
    #[wasm_bindgen(js_name = gpuTime)]
    pub fn gpu_time(&self) -> f32 {
        self.0.renderer.gpu_time()
    }
    #[wasm_bindgen(js_name = frameCounts)]
    pub fn frame_counts(&self) -> Vec<u32> {
        let counts = self.0.renderer.frame_counts();
        vec![
            counts.submitted,
            counts.tracing_enabled,
            counts.traced_planes,
        ]
    }
    pub fn reset(&mut self, wind_east: f32, wind_north: f32) {
        self.0.reset(wind_east, wind_north)
    }
    #[wasm_bindgen(js_name = stormCell)]
    pub fn storm_cell(&self) -> Vec<f32> {
        self.0.storm_cell()
    }
    #[wasm_bindgen(js_name = setFront)]
    pub fn set_front(
        &mut self,
        convection: f32,
        peak_rain: f32,
        drift_east: f32,
        drift_north: f32,
        cell_share: f32,
    ) {
        self.0
            .set_front(convection, peak_rain, drift_east, drift_north, cell_share)
    }
    #[wasm_bindgen(js_name = setWeather)]
    pub fn set_weather(
        &mut self,
        cover: f32,
        rain: f32,
        wet: f32,
        wind_east: f32,
        wind_north: f32,
        cut: bool,
    ) {
        self.0
            .set_weather(cover, rain, wet, wind_east, wind_north, cut)
    }
    #[wasm_bindgen(js_name = setTime)]
    pub fn set_time(&mut self, phase: f32, cut: bool) {
        self.0.set_time(phase, cut)
    }
    pub fn strike(&mut self, offset: f32, distance: f32, audio: bool) -> Vec<f32> {
        self.0.strike(offset, distance, audio)
    }
    #[wasm_bindgen(js_name = setArmed)]
    pub fn set_armed(&mut self, armed: bool) {
        self.0.set_armed(armed)
    }
    #[wasm_bindgen(js_name = freeRoam)]
    pub fn free_roam(&mut self, enemies: bool) {
        self.0.free_roam(enemies)
    }
    pub fn scramble(&mut self) {
        self.0.scramble()
    }
    #[wasm_bindgen(js_name = showcase)]
    pub fn showcase(&mut self, count: usize, dogfight: bool) {
        self.0.showcase(count, dogfight)
    }
    #[wasm_bindgen(js_name = showcaseFrame)]
    pub fn showcase_frame(&mut self, elapsed: f64, audio: bool) -> Vec<f32> {
        self.0.showcase_frame(elapsed, audio)
    }
    #[wasm_bindgen(js_name = nextStation)]
    pub fn next_station(&self) -> usize {
        self.0.next_station()
    }
    pub fn sandbox(&mut self, yaw: f32, pitch: f32, distance: f32, stages: u32) {
        self.0.sandbox(yaw, pitch, distance, stages);
    }
    #[wasm_bindgen(js_name = componentPins)]
    pub fn component_pins(&self) -> Vec<f32> {
        self.0.component_pins()
    }
    #[wasm_bindgen(js_name = pickComponent)]
    pub fn pick_component(&self, x: f32, y: f32) -> i32 {
        self.0.pick_component(x, y)
    }
    #[wasm_bindgen(js_name = setFailures)]
    pub fn set_failures(&mut self, stages: u32) {
        self.0.set_failures(stages);
    }
    pub fn damage(&self) -> u32 {
        self.0.damage()
    }
    pub fn integrity(&self) -> f32 {
        self.0.integrity()
    }
    pub fn trigger(&mut self, down: bool) {
        self.0.trigger(down)
    }
    #[wasm_bindgen(js_name = mouseAim)]
    pub fn mouse_aim(&mut self, x: f32, y: f32, relative: bool) -> Vec<f32> {
        self.0.mouse_aim(x, y, relative)
    }
    #[wasm_bindgen(js_name = setAim)]
    pub fn set_aim(&mut self, heading: f32, pitch: f32) {
        self.0.set_aim(heading, pitch)
    }
    #[wasm_bindgen(js_name = releaseAim)]
    pub fn release_aim(&mut self) {
        self.0.release_aim()
    }
    #[wasm_bindgen(js_name = toggleLock)]
    pub fn toggle_lock(&mut self) {
        self.0.toggle_lock()
    }
    #[wasm_bindgen(js_name = nextSection)]
    pub fn next_section(&mut self) {
        self.0.next_section()
    }
    pub fn fire(&mut self) -> bool {
        self.0.fire()
    }
    pub fn release(&mut self, chaff: bool) -> bool {
        self.0.release(chaff)
    }
    pub fn relaunch(&mut self) -> Option<f32> {
        self.0.relaunch()
    }
    #[wasm_bindgen(js_name = startAirfield)]
    pub fn start_airfield(&mut self, approach: bool) -> f32 {
        self.0.start_airfield(approach)
    }
    #[wasm_bindgen(js_name = startCarrier)]
    pub fn start_carrier(&mut self, north: bool, approach: bool) -> f32 {
        self.0.start_carrier(north, approach)
    }
    #[wasm_bindgen(js_name = caughtWire)]
    pub fn caught_wire(&self) -> u8 {
        self.0.caught_wire()
    }
    #[wasm_bindgen(js_name = nearNorthDeck)]
    pub fn near_north_deck(&self) -> bool {
        self.0.near_north_deck()
    }
    #[wasm_bindgen(js_name = carrierFix)]
    pub fn carrier_fix(&self) -> Vec<f32> {
        self.0.carrier_fix()
    }
    #[wasm_bindgen(js_name = carrierImpact)]
    pub fn carrier_impact(&self) -> bool {
        self.0.carrier_impact()
    }
    #[wasm_bindgen(js_name = ridgeWind)]
    pub fn ridge_wind(&self, east: f32, north: f32) -> f32 {
        self.0.ridge_wind(east, north)
    }
    #[wasm_bindgen(js_name = groundAlert)]
    pub fn ground_alert(&self) -> u8 {
        self.0.ground_alert()
    }
    #[wasm_bindgen(js_name = trafficAlert)]
    pub fn traffic_alert(&self) -> Option<f32> {
        self.0.traffic_alert()
    }
    #[wasm_bindgen(js_name = groundHeight)]
    pub fn ground_height(&self) -> f32 {
        self.0.ground_height()
    }
    pub fn track(&mut self, dt: f64, east: f64, north: f64, altitude: f32, pose: &[f32]) -> bool {
        self.0.track(dt, east, north, altitude, pose)
    }
    #[wasm_bindgen(js_name = fatalImpact)]
    pub fn fatal_impact(&self) -> bool {
        self.0.fatal_impact()
    }
    #[wasm_bindgen(js_name = waterImpact)]
    pub fn water_impact(&self) -> bool {
        self.0.water_impact()
    }
    #[wasm_bindgen(js_name = advanceCrash)]
    pub fn advance_crash(&mut self, dt: f32) -> f32 {
        self.0.advance_crash(dt)
    }
    pub fn frame(&mut self, view: u32, surfaces: &[f32], fraction: f32, audio: bool) -> Vec<f32> {
        self.0.frame(view, surfaces, fraction, audio)
    }
    #[wasm_bindgen(js_name = photoView)]
    pub fn photo_view(&self, fraction: f32) -> Vec<f32> {
        self.0.photo_view(fraction)
    }
    #[wasm_bindgen(js_name = photoFloor)]
    pub fn photo_floor(&self, fraction: f32, x: f32, z: f32) -> f32 {
        self.0.photo_floor(fraction, x, z)
    }
    #[wasm_bindgen(js_name = photoFrame)]
    pub fn photo_frame(
        &mut self,
        surfaces: &[f32],
        fraction: f32,
        lens: &[f32],
        scene: &[f32],
        effects: &[f32],
    ) -> bool {
        self.0.photo_frame(surfaces, fraction, lens, scene, effects)
    }
}
