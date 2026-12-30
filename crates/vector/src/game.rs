use crate::terrain::Terrain;
use crate::{
    acoustics::{
        self,
        propagation::{self, Air, Jet},
    },
    carrier,
    crash::{self, Crash},
    daylight::{Daylight, Shades},
    ecology, forest,
    heat::Heat,
    lens::Lens,
    mesh::{Mesh, Models},
    rocks,
    runoff::{self, Runoff},
    sea::Sea,
    spray::{MAX_SPRAY, Spray},
    storm::Storm,
    view::{Pose, Rig, View},
    visibility::Frustum,
    wake::{Billboard, Emission, MAX_PARTICLES, Wake},
    water::Field,
    weapons::{self, Weapons},
    world::{Track, orientation},
};
use strata_engine::math::{EulerRot, Mat3, Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use strata_engine::world::terrain::Terrain as _;

use strata_engine::render::{
    Renderer, Scene, Viewport,
    scene::{Blend, Draws, Effects, Frame as RenderFrame, Layer, Materials, Scatter, TextureData},
    view::{Camera, Lighting, Quality, View as RenderView, ViewState},
};
mod scene;
pub use scene::shader;
const IMPACT: usize = 12;
const WHEELS: usize = IMPACT + crash::UNIFORMS;
const STORES: usize = WHEELS + 16;
const FIRES: usize = STORES + weapons::UNIFORMS;
const FIGHTERS: usize = FIRES + 8;
const STAGED: usize = FIGHTERS + weapons::BANDITS * 16;
const HOSTILE: usize = STAGED + weapons::STAGED * 16;
const CATAPULT: usize = HOSTILE + weapons::BANDITS * 16;
const SHIP_LIGHT: usize = CATAPULT + 4;
const SCARS: usize = SHIP_LIGHT + 12;
const REFLECTORS: usize = SCARS + crash::SCAR_UNIFORMS;
const WATER: usize = REFLECTORS + 4 + 4 * weapons::STATIONS;
const UNIFORMS: usize = WATER + crate::water::UNIFORMS;

struct Photo<'a> {
    actors: &'a [f32],
    effects: &'a [f32],
    wake_rotation: Quat,
    detached: bool,
}

pub struct Game<R> {
    pub renderer: R,
    viewport: Viewport,
    draws: Draws,
    shore: rocks::shore::Shore,
    ripples: Field,
    view_state: ViewState,
    terrain: Terrain,
    scatterers: crate::acoustics::Objects,
    mesh: Mesh,
    trace_roots: [f32; 4],
    rig: Rig,
    track: Track,
    wheels: [f32; 7],
    deck_part: f32,
    pendant: [f32; 4],
    crash: Option<Crash>,
    weapons: Weapons,
    airshow: Option<weapons::Airshow>,
    show_ticks: f64,
    show_seed: u32,
    wake: Wake,
    spray: Spray,
    runoff: Runoff,
    lens: Lens,
    storm: Storm,
    daylight: Daylight,
    shades: Shades,
    /// Light direction in the current carrier shadow.
    ship_light: Vec3,
    /// Redo every shadow at once in the next frame.
    relight: bool,
    view_mode: u32,
    sandbox: Option<Vec3>,
    particles: Vec<Billboard>,
    engine: [f32; 4],
    sound_speed: f32,
    engines: [propagation::History; weapons::BANDITS + 1],
    flyby_eye: Option<Vec3>,
    heat: Heat,
    wind: Vec2,
    time: f32,
}

pub struct Textures<'a> {
    pub materials: &'a [u8],
    pub jet_materials: &'a [u8],
    pub deck_paint: &'a [u8],
    pub deck_materials: &'a [u8],
    pub hull_materials: &'a [u8],
    pub fittings: &'a [u8],
}

impl<R: Renderer> Game<R> {
    pub fn new(
        viewport: Viewport,
        seed: Vec2,
        elevation: &[u8],
        textures: Textures<'_>,
        create: impl FnOnce(Scene<'_>) -> Result<R, String>,
    ) -> Result<Self, String> {
        if !elevation.is_empty() && elevation.len() != 512 * 512 * 2 {
            return Err("Expected a 512 x 512 elevation tile".into());
        }
        let (terrain, coast) = Terrain::with_elevation(seed * crate::world::PERIOD, elevation);
        let daylight = Daylight::default();
        let mut track = Track::default();
        track.sea = Sea::new(0., Vec2::ZERO);
        track.sea.set_coast(&coast);
        let shades = Shades::new(&terrain, coast, daylight.key);

        let storm = Storm::new(seed);
        let trees = forest::plant(&terrain);
        let rocks = rocks::scatter(&terrain);
        let scatterers = crate::acoustics::Objects::new(&trees.0, &rocks.0);
        let (mesh, runoff, geometry) = Mesh::create(&terrain);
        let (acceleration, trace_roots) = mesh.reflector(&geometry);
        let anchors = carrier::FLEET
            .iter()
            .map(|ship| ship.position().extend(0.).extend(0.).to_array())
            .chain([[
                carrier::shuttle().y,
                carrier::NOSE_WHEEL,
                carrier::HOOK,
                carrier::WIRE_SPACING,
            ]])
            .collect();
        let renderer = create(Scene {
            shader: shader(),
            acceleration,
            geometry,
            materials: Materials {
                terrain: TextureData::rgba(textures.materials, 1024, 1024, 23),
                model: TextureData::rgba(textures.jet_materials, 2048, 2048, 3),
                extra: vec![
                    (
                        34,
                        TextureData::rgba(textures.deck_materials, 4096, 1024, 2),
                    ),
                    (35, TextureData::rgba(textures.hull_materials, 2048, 512, 3)),
                    (36, TextureData::rgba(textures.fittings, 1024, 1024, 3)),
                    (
                        42,
                        TextureData {
                            srgb: true,
                            ..TextureData::rgba(textures.deck_paint, 4096, 1024, 1)
                        },
                    ),
                ],
                detail_layers: 5,
            },
            anchors,
            layers: &[
                Layer {
                    vertex: "billboard",
                    fragment: "condensate",
                    blend: Blend::Alpha,
                    billboards: true,
                    reflected: false,
                },
                Layer {
                    vertex: "bolt_bounds",
                    fragment: "bolt",
                    blend: Blend::Additive,
                    billboards: false,
                    reflected: false,
                },
                Layer {
                    vertex: "fire_bounds",
                    fragment: "combustion",
                    blend: Blend::Alpha,
                    billboards: false,
                    reflected: true,
                },
                Layer {
                    vertex: "fragment_bounds",
                    fragment: "burst",
                    blend: Blend::Alpha,
                    billboards: true,
                    reflected: true,
                },
                Layer {
                    vertex: "plume_bounds",
                    fragment: "plume",
                    blend: Blend::Additive,
                    billboards: false,
                    reflected: true,
                },
                Layer {
                    vertex: "rain_contact_bounds",
                    fragment: "rain_contact",
                    blend: Blend::Alpha,
                    billboards: false,
                    reflected: false,
                },
            ],
            material_floats: UNIFORMS,
            particle_capacity: MAX_PARTICLES
                + MAX_SPRAY
                + weapons::MAX_EFFECTS
                + weapons::STAGED_EFFECTS,
            surface_bytes: runoff::BUFFER_SIZE,
            relief: &shades.texels,
            elevation: terrain.elevation_map(),
            habitat: ecology::habitat_map(&terrain),
            coverage: &storm.coverage,
            canopy: forest::canopy_map(&trees.0, &terrain),
            canopy_size: forest::CANOPY_SIZE,
            trees: Scatter::new(trees, forest::density),
            rocks: Scatter::new(rocks, rocks::density),
        })?;
        Ok(Self {
            renderer,
            viewport,
            draws: Default::default(),
            shore: Default::default(),
            ripples: Default::default(),
            daylight,
            shades,
            ship_light: Vec3::ZERO,
            relight: false,
            view_state: ViewState::default(),
            terrain,
            scatterers,
            mesh,
            trace_roots,
            rig: Rig::default(),
            track,
            wheels: [0.; 7],
            deck_part: 0.,
            pendant: [0.; 4],
            crash: None,
            weapons: Weapons::default(),
            airshow: None,
            show_ticks: 0.,
            show_seed: seed.x.to_bits() ^ seed.y.to_bits().rotate_left(13),
            wake: Wake::default(),
            spray: Spray::default(),
            runoff,
            lens: Lens::default(),
            storm,
            view_mode: 0,
            sandbox: None,
            particles: Vec::new(),
            engine: [0.; 4],
            sound_speed: 340.,
            engines: Default::default(),
            flyby_eye: None,
            heat: Heat::default(),
            wind: Vec2::ZERO,
            time: 0.,
        })
    }
    pub fn set_quality(&mut self, quality: Quality) {
        self.view_state.quality = quality;
        self.storm.raindrops = quality.raindrops.min(40_000);
        self.view_state.invalidate();
    }

    pub fn resize(&mut self, width: u32, height: u32, hdr: bool) {
        if (width, height, hdr) == (self.viewport.width, self.viewport.height, self.viewport.hdr) {
            return;
        }
        self.viewport = Viewport::new(width, height, hdr);
        self.renderer
            .resize(self.viewport.width, self.viewport.height, hdr);
        self.view_state.invalidate();
    }
    pub fn set_render_scale(&mut self, scale: f32, high_refresh: bool) {
        self.viewport.set_scale(scale, high_refresh);
    }
    pub fn reset(&mut self, wind_east: f32, wind_north: f32) {
        self.sandbox = None;
        self.sound_speed = 340.;
        self.engines = Default::default();
        self.flyby_eye = None;
        self.wind = Vec2::new(wind_east, -wind_north);
        self.rig = Rig::default();
        self.track.restart(Track::default());
        self.track.sea.time = 0.;
        self.track.sea.set_wind(self.wind);
        self.wheels = [0.; 7];
        self.deck_part = 0.;
        self.crash = None;
        self.terrain.hostiles = false;
        self.weapons = Weapons::default();
        self.airshow = None;
        self.show_ticks = 0.;
        self.wake = Wake::default();
        self.spray = Spray::default();
        self.runoff.clear();
        self.lens = Lens::default();
        self.storm.restart();
        self.view_mode = 0;
        self.view_state.invalidate();
        self.ripples = Default::default();
        self.time = 0.;
    }
    pub fn storm_cell(&self) -> Vec<f32> {
        let position = self.track.pos.xz() + weapons::origin(&self.track).xz();
        let [east, north, radius, top] = self.storm.cell(position);
        let rain = self.storm.precipitation(position);
        vec![east, north, radius, top, rain.x, rain.y]
    }

    pub fn set_front(
        &mut self,
        convection: f32,
        peak_rain: f32,
        drift_east: f32,
        drift_north: f32,
        cell_share: f32,
    ) {
        self.storm.convection = convection;
        self.storm.peak_rain = peak_rain;
        self.storm.cell_share = cell_share;
        self.storm.steering = Vec2::new(drift_east, -drift_north);
    }

    pub fn set_weather(
        &mut self,
        cover: f32,
        rain: f32,
        wet: f32,
        wind_east: f32,
        wind_north: f32,
        cut: bool,
    ) {
        self.storm.set(cover, rain, wet, cut);
        self.wind = Vec2::new(wind_east, -wind_north);
        self.track.sea.set_wind(self.wind);
        if cut {
            self.runoff.clear();
            self.storm
                .soak(self.track.pos.y, self.rig.pose().airspeed, 0.);
            self.view_state.invalidate();
        }
    }

    /// Set the time of day, from 0 at sunrise through 0.5 at sunset. A cut
    /// redraws every shadow at once.
    pub fn set_time(&mut self, phase: f32, cut: bool) {
        let before = self.daylight.key;
        self.daylight = Daylight::at(phase);
        // The moon replaces the sun while neither is bright enough to notice.
        self.relight |=
            (cut && before != self.daylight.key) || before.dot(self.daylight.key) < 0.99;
        if cut {
            self.view_state.invalidate();
        }
    }

    /// Lightning, in radians clockwise from the direction of flight.
    pub fn strike(&mut self, offset: f32, distance: f32, audio: bool) -> Vec<f32> {
        let ahead = self.rig.pose().body * Vec3::NEG_Z;
        let bearing = ahead.x.atan2(-ahead.z) + offset;
        let source = self.storm.strike(
            self.track.pos,
            Vec2::new(bearing.sin(), -bearing.cos()) * distance,
            &self.terrain,
            self.track.sector,
        );
        if !audio {
            return Vec::new();
        }
        let aspect = self.viewport.aspect();
        self.scatterers
            .point(
                &self.camera(aspect, 1.),
                &self.terrain,
                weapons::origin(&self.track),
                Some(source),
            )
            .to_vec()
    }

    pub fn set_armed(&mut self, armed: bool) {
        self.weapons.loadout(armed);
        self.view_state.invalidate();
    }

    /// Turn a fresh flight into free roam, with or without the hostile fleet.
    pub fn free_roam(&mut self, enemies: bool) {
        self.terrain.hostiles = enemies;
        self.weapons.combat.fleet.begin(if enemies {
            weapons::Session::War
        } else {
            weapons::Session::Peace
        });
    }

    pub fn scramble(&mut self) {
        self.weapons.combat.scramble(&self.terrain);
    }

    pub fn showcase(&mut self, count: usize, dogfight: bool) {
        self.reset(self.wind.x, -self.wind.y);
        self.show_seed = self.show_seed.wrapping_add(0x9e3779b9);
        let show = if dogfight {
            weapons::Airshow::duel(&mut self.weapons.combat, self.show_seed)
        } else {
            weapons::Airshow::display(&mut self.weapons.combat, count, 0)
        };
        self.track.pos = show.eye;
        self.airshow = Some(show);
        self.view_mode = 8;
        self.advance_lens(0.);
    }

    pub fn showcase_frame(&mut self, elapsed: f64, audio: bool) -> Vec<f32> {
        const DT: f32 = 1. / 120.;
        self.show_ticks += elapsed * 120.;
        let wind = Vec3::new(self.wind.x, 0., self.wind.y);
        while self.show_ticks >= 1. {
            self.show_ticks -= 1.;
            self.time += DT;
            self.track.sea.time = self.time;
            let show = self.airshow.as_mut().unwrap();
            if show.step(&mut self.weapons.combat, DT, &self.terrain, wind) {
                self.track.pos = show.eye;
                self.lens = Lens::default();
                self.view_state.invalidate();
                self.spray = Spray::default();
                self.ripples = Default::default();
            }
            show.ordnance(
                &mut self.weapons,
                self.mesh.stations[0],
                DT,
                &self.terrain,
                wind,
            );
            self.advance_lens(DT);
            let (pos, velocity) = weapons::Airshow::jets(&self.weapons.combat)
                .min_by_key(|(p, _)| {
                    let dry = p.y >= 48. || self.terrain.surface_in(p.xz(), self.track.sector) > 0.;
                    (dry, (p.y * 100.) as i32)
                })
                .unwrap();
            let clearance = self.spray.over_water(pos, &self.track, &self.terrain);
            let pressure = self
                .ripples
                .flyby(DT, clearance, velocity, 90000., &self.terrain);
            if pressure > 0. {
                self.spray.flyby(pos, velocity, pressure);
                for (other, airspeed) in weapons::Airshow::jets(&self.weapons.combat) {
                    if other != pos && other.y < 48. {
                        let clearance = self.spray.over_water(other, &self.track, &self.terrain);
                        let pressure =
                            self.ripples
                                .downwash(clearance, airspeed, 90000., &self.terrain);
                        self.spray.flyby(other, airspeed, pressure);
                    }
                }
            }
        }
        let aspect = self.viewport.aspect();
        let fraction = self.show_ticks as f32;
        let camera = self.camera(aspect, fraction);
        let show = self.airshow.as_ref().unwrap();
        let (events, sources) = self.weapons.showcase_audio(show);
        let gun = show
            .gun_report
            .filter(|(_, t)| events[1] - t < 0.5)
            .map(|(p, _)| p);
        let mut cues = self.camera_frame(&camera, aspect, audio, sources, events.len());
        if audio {
            let origin = weapons::origin(&self.track);
            if gun.is_some() {
                let path = self.scatterers.point(&camera, &self.terrain, origin, gun);
                let start = cues.len() - path.len();
                cues[start..].copy_from_slice(&path);
            }
            cues.extend(events);
        }
        self.draw(camera, &[0.; 6], fraction, None);
        cues
    }

    pub fn next_station(&self) -> usize {
        self.weapons.next_station()
    }

    pub fn sandbox(&mut self, yaw: f32, pitch: f32, distance: f32, stages: u32) {
        self.sandbox = Some(Vec3::new(yaw, pitch, distance));
        self.set_failures(stages);
    }

    pub fn set_failures(&mut self, stages: u32) {
        let [left, right, engines, faults] = stages.to_le_bytes();
        let [a, b] = if engines < 4 {
            [engines; 2]
        } else {
            [(engines >> 2) & 3, (engines >> 4) & 3]
        };
        self.weapons.combat.preview_damage([left, right, a, b]);
        self.weapons.combat.damage.faults = faults & 15;
    }

    pub fn pick_component(&self, x: f32, y: f32) -> i32 {
        let aspect = self.viewport.aspect();
        let view = self.camera(aspect, 1.);
        let ray = view.look + view.tan * (view.right * ((2. * x - 1.) * aspect)
            + view.up * (1. - 2. * y));
        self.weapons.combat.pick_component(view.eye + weapons::origin(&self.track), ray)
    }

    pub fn component_pins(&self) -> Vec<f32> {
        let aspect = self.viewport.aspect();
        let view = self.camera(aspect, 1.);
        let nose = if self.weapons.combat.damage.nose_failed() { 0. } else { self.track.gear };
        [
            [-3.65, 0.2, 1.15], [3.65, 0.2, 1.15],
            [-1.04, 0.1, 6.8], [1.04, 0.1, 6.8],
            [-5.15, 0., 3.05], [5.15, 0., 3.05],
            [0., 0.65, -0.65], [0., -0.5 - 1.8 * nose, -4.9],
        ].into_iter().flat_map(|local| {
            let point = view.position + view.body * Vec3::from_array(local);
            view.project(point - view.eye, aspect).to_array()
        }).collect()
    }

    pub fn damage(&self) -> u32 {
        self.weapons.combat.damage.detailed()
    }
    pub fn integrity(&self) -> f32 {
        self.weapons.combat.health
    }

    pub fn trigger(&mut self, down: bool) {
        self.weapons.combat.trigger = down && self.weapons.armed && self.crash.is_none();
    }

    pub fn mouse_aim(&mut self, x: f32, y: f32, relative: bool) -> Vec<f32> {
        let aspect = self.viewport.aspect();
        let camera = self
            .rig
            .view(self.track.pos, aspect, u32::from(self.view_mode == 1), 1.);
        let cursor = self
            .weapons
            .combat
            .sight
            .unwrap_or(camera.body * Vec3::NEG_Z);
        let movement = Vec2::new(x, y);
        let direction = if relative && self.view_mode != 1 {
            camera.sweep(aspect, cursor, movement)
        } else {
            camera.aim(aspect, relative.then_some(cursor), movement)
        };
        self.weapons.combat.sight = Some(direction);
        vec![
            direction.x.atan2(-direction.z),
            direction.y.clamp(-1., 1.).asin(),
        ]
    }

    pub fn set_aim(&mut self, heading: f32, pitch: f32) {
        self.weapons.combat.sight = Some(orientation(heading, pitch, 0.) * Vec3::NEG_Z);
    }

    pub fn release_aim(&mut self) {
        self.weapons.combat.sight = None;
    }

    pub fn toggle_lock(&mut self) {
        if self.crash.is_none() {
            self.weapons.toggle_lock();
        }
    }

    pub fn next_section(&mut self) {
        self.weapons.next_section();
    }

    pub fn fire(&mut self) -> bool {
        self.crash.is_none()
            && self.weapons.launch(
                &self.track,
                self.rig.pose(),
                self.rig.angular_velocity(),
                &self.mesh.stations,
            )
    }

    /// Release flares or chaff.
    pub fn release(&mut self, chaff: bool) -> bool {
        let kind = if chaff {
            weapons::Kind::Chaff
        } else {
            weapons::Kind::Flare
        };
        self.crash.is_none() && self.weapons.release(kind, &self.track, &self.terrain)
    }

    /// Tow a jet stopped on a friendly deck back to the catapult without
    /// restarting the flight. Returns the deck height, or nothing elsewhere.
    pub fn relaunch(&mut self) -> Option<f32> {
        if self.crash.is_some() || !self.weapons.on_deck() {
            return None;
        }
        let north = self.near_north_deck();
        self.weapons.loadout(self.weapons.armed);
        self.weapons.combat.sight = None;
        self.rig = Rig::default();
        self.wheels = [0.; 7];
        self.deck_part = 0.;
        self.wake = Wake::default();
        self.view_state.invalidate();
        Some(self.start_carrier(north, false))
    }

    fn advance_combat(&mut self, dt: f32) {
        let wind = Vec3::new(self.wind.x, 0., self.wind.y);
        self.weapons.step(
            dt,
            &self.track,
            self.rig.pose(),
            wind,
            &self.terrain,
            |point, velocity| {
                self.ripples.strike(point, velocity, &self.track);
            },
        );
        if self.sandbox.is_some() {
            self.weapons.combat.ventilate_preview(dt, wind);
        }
    }

    pub fn start_airfield(&mut self, approach: bool) -> f32 {
        self.track.restart(Track::at_airfield(approach));
        crate::terrain::FIELD_HEIGHT
    }
    pub fn start_carrier(&mut self, north: bool, approach: bool) -> f32 {
        self.track.restart(Track::at_carrier(north, approach));
        carrier::DECK
    }
    pub fn caught_wire(&self) -> u8 {
        self.track.wire
    }
    pub fn near_north_deck(&self) -> bool {
        carrier::nearest(self.track.pos.xz()) == 1
    }
    pub fn carrier_fix(&self) -> Vec<f32> {
        if !self.track.sites() {
            return Vec::new();
        }
        let p = self.track.pos;
        for (i, site) in carrier::SITES.into_iter().enumerate() {
            let d = carrier::relative(p.xz(), site);
            if (0. ..6000.).contains(&d.y) && d.x.abs() < 450. {
                return vec![i as f32, d.x, d.y, p.y - carrier::DECK];
            }
        }
        Vec::new()
    }
    pub fn carrier_impact(&self) -> bool {
        self.track.contact.is_some_and(|p| {
            carrier::ship_at(p.xz(), self.track.sector, self.terrain.hostiles).is_some()
        })
    }
    pub fn ridge_wind(&self, east: f32, north: f32) -> f32 {
        let pos = self.track.pos;
        self.terrain
            .ridge_wind(pos.xz(), pos.y, Vec2::new(east, -north))
    }

    pub fn ground_alert(&self) -> u8 {
        self.track
            .ground_alert(self.rig.pose().velocity, &self.terrain) as u8
    }

    pub fn traffic_alert(&self) -> Option<f32> {
        self.weapons.combat.traffic_alert()
    }

    pub fn ground_height(&self) -> f32 {
        self.terrain
            .surface_in(self.track.pos.xz(), self.track.sector)
    }

    pub fn track(&mut self, dt: f64, east: f64, north: f64, altitude: f32, pose: &[f32]) -> bool {
        self.time += dt as f32;
        self.track.sea.time = self.time;
        let body = orientation(pose[0], pose[1], pose[2]);
        let velocity = Vec3::new(east as f32, pose[3], -north as f32);
        self.engine = [pose[10], pose[11], pose[6] / 101325., pose[7]];
        self.sound_speed = (1.4 * 287.05 * pose[5].max(200.)).sqrt();
        if dt == 0. {
            self.heat.settle(pose[10], pose[11], pose[8]);
        } else {
            self.heat.advance(dt as f32, pose[10], pose[11]);
        }
        self.weapons.combat.burner = pose[11];
        self.track.lift_newtons = pose[9];
        self.track.gear = pose[13];
        self.track.nose_failed = self.weapons.combat.damage.nose_failed();
        self.wheels.copy_from_slice(&pose[14..21]);
        if (1. ..=4.).contains(&pose[21]) {
            if self.deck_part != pose[21] {
                self.pendant = [0., -velocity.z, 0., 0.];
            }
            self.pendant[0] += dt as f32;
            self.pendant[2] = -velocity.z;
        }
        self.deck_part = pose[21];
        self.wake.advance(
            dt as f32,
            Emission {
                body,
                velocity: velocity - Vec3::new(self.wind.x, 0., self.wind.y),
                altitude,
                speed: pose[4],
                kelvin: pose[5],
                pascals: pose[6],
                fuel: pose[7],
                thrust: pose[8],
                lift: pose[9],
                updraft: pose[12],
            },
        );
        let aircraft = Pose {
            body,
            velocity,
            airspeed: pose[4],
        };
        let previous = self.rig.pose().velocity;
        self.rig.sight = self.weapons.combat.sight.filter(|_| self.view_mode == 0);
        self.rig.advance(dt as f32, aircraft);
        self.track
            .update(dt, east, north, altitude, body, &self.terrain);
        self.advance_combat(dt as f32);
        self.advance_lens(dt as f32);
        if let Some(origin) = self.track.contact {
            let mut crash = Crash::on_surface(
                origin,
                self.track.pos,
                body,
                velocity,
                &self.terrain,
                self.track.sea.clone(),
                self.track.sector,
            );
            crash.inherit_rotation(self.rig.angular_velocity());
            if crash.water() {
                self.ripples.impact(origin.xz(), velocity);
            }
            self.spray.strike(origin, velocity, crash.water());
            self.crash = Some(crash);
            self.advance_lens(0.);
            self.engine = [0.; 4];
            self.view_state.invalidate();
        } else {
            self.runoff.advance(
                dt as f32,
                aircraft,
                (velocity - previous) / (dt as f32).max(1e-6),
                Vec3::new(self.wind.x, pose[12], self.wind.y),
                self.storm.airframe_rain(altitude),
                |offset, speed, radius| self.spray.drip(self.track.pos + offset, speed, radius),
            );
            let clearance = self
                .spray
                .over_water(self.track.pos, &self.track, &self.terrain);
            let (pressure, jets) =
                self.ripples
                    .powered_flyby(dt as f32, clearance, aircraft, pose[8], &self.terrain);
            self.spray.sea(self.track.pos, velocity, pressure);
            self.spray.exhaust(self.track.pos, velocity, pressure, jets);
            self.spray.roll(
                dt as f32,
                &self.track,
                aircraft,
                &self.wheels,
                &self.terrain,
            );
        }
        self.crash.is_some()
    }

    pub fn fatal_impact(&self) -> bool {
        self.crash.as_ref().is_some_and(Crash::fatal)
    }

    pub fn water_impact(&self) -> bool {
        self.crash.as_ref().is_some_and(Crash::water)
    }

    pub fn advance_crash(&mut self, dt: f32) -> f32 {
        if let Some(crash) = &mut self.crash {
            self.time += dt;
            self.track.sea.time = self.time;
            self.heat.shut_down(dt);
            let previous = crash.contacts().len();
            let age = crash.advance(dt, &self.terrain);
            if crash.water() {
                for (point, velocity) in crash.contacts().skip(previous) {
                    let bed = self.terrain.surface_in(point.xz(), self.track.sector);
                    if bed == 0. || point.y > bed + 0.001 {
                        self.spray.skip(point, velocity);
                    }
                }
            }
            self.ripples.wreck(age, crash);
            let steps = (dt * 120.).ceil() as u32;
            for _ in 0..steps {
                self.advance_combat(dt / steps as f32);
            }
            self.advance_lens(dt);
            return age;
        }
        0.
    }

    fn camera(&self, aspect: f32, fraction: f32) -> View {
        let mut camera = self
            .rig
            .view(self.track.pos, aspect, self.view_mode, fraction);
        if let Some(orbit) = self.sandbox {
            let (s, c) = orbit.y.sin_cos();
            camera.look = -Vec3::new(c * orbit.x.sin(), s, c * orbit.x.cos());
            camera.right = camera.look.cross(Vec3::Y).normalize();
            camera.up = camera.right.cross(camera.look);
            camera.tan = 0.39;
            let offset = if aspect > 1.2 { -0.16 } else { 0. };
            camera.eye = camera.position - camera.look * orbit.z
                + camera.right * (offset * orbit.z);
            if aspect <= 1.2 {
                camera.eye -= camera.up * (0.13 * orbit.z);
            }
        } else if let Some(show) = &self.airshow {
            show.aim(&self.weapons.combat, &mut camera, aspect, fraction);
        } else if self.view_mode == 2
            && let Some(eye) = self.flyby_eye
        {
            camera.eye = eye - weapons::origin(&self.track);
            let target = camera.position - camera.eye;
            camera.look = target.normalize_or(camera.look);
            camera.right = camera.look.cross(Vec3::Y).normalize_or(camera.right);
            camera.up = camera.right.cross(camera.look);
            camera.tan = (32. / target.length().max(1.)).clamp(0.09, 0.58);
        } else if self.view_mode == 7 {
            let player = camera.position;
            let t = self.time;
            let radius = 29. + 9. * (t * 0.23).sin();
            let angle = t * 0.25;
            camera.eye = player
                + Vec3::new(
                    angle.sin() * radius,
                    6. + 4. * (t * 0.31).sin(),
                    angle.cos() * radius,
                );
            let focus = player + camera.body * Vec3::new(0., 1.2, -2.);
            camera.look = (focus - camera.eye).normalize();
            camera.right = camera.look.cross(Vec3::Y).normalize_or(Vec3::X);
            camera.up = camera.right.cross(camera.look);
            camera.tan = 0.42 + 0.05 * (t * 0.22).sin();
        }
        if let Some(crash) = &self.crash {
            crash.camera(&mut camera, aspect, &self.terrain);
        } else if self.view_mode == 6 {
            self.weapons.follow(
                &mut camera,
                weapons::origin(&self.track),
                fraction,
                &self.terrain,
            );
        }
        self.clear_water(&mut camera.eye);
        camera
    }

    fn clear_water(&self, eye: &mut Vec3) {
        if eye.y < 16. {
            let p = eye.xz();
            let sector = self.track.sector;
            let ground = self.terrain.surface_in(p, sector);
            if let Some(water) =
                crate::water::above(&self.track.sea, p, &self.terrain, sector, ground)
            {
                eye.y = eye.y.max(water.level + 0.65);
            }
        }
    }

    fn advance_lens(&mut self, dt: f32) {
        let aspect = self.viewport.aspect();
        let camera = self.camera(aspect, 1.);
        let wind = Vec3::new(self.wind.x, 0., self.wind.y);
        let eye = camera.eye;
        self.lens.advance(dt, camera, aspect, wind);
        self.storm.advance(dt, self.wind);
        self.storm.evolve(dt);
        self.ripples.advance(dt, self.wind, self.track.sector);
        if dt > 0. {
            self.storm
                .soak(self.track.pos.y, self.rig.pose().airspeed, dt);
            self.storm
                .focus(eye.xz() + weapons::origin(&self.track).xz());
            let speed = self.lens.velocity.length();
            for _ in 0..self.storm.beads(dt, eye.y, speed) {
                let [x, y, seed] = [(); 3].map(|()| self.spray.random());
                self.lens.bead(x, y, seed);
            }
            self.spray.advance_over(
                dt,
                wind,
                &self.terrain,
                &mut self.lens,
                &self.track,
                &mut self.ripples,
            );
        }
    }

    fn camera_frame(
        &mut self,
        camera: &View,
        aspect: f32,
        audio: bool,
        sources: [Option<Vec3>; 3],
        extra: usize,
    ) -> Vec<f32> {
        let mut cues = Vec::with_capacity(
            extra
                + if audio {
                    acoustics::WORLD_FRAME_SIZE
                        + 4 * acoustics::POINT_SIZE
                        + 5
                        + self.engines.len() * propagation::VOICE * propagation::CHANNELS
                } else {
                    5
                },
        );
        cues.extend(camera.cues(aspect));
        if !audio {
            return cues;
        }
        let origin = weapons::origin(&self.track);
        let air = Air {
            time: self.time,
            eye: camera.eye + origin,
            listener: self.lens.velocity,
            speed: self.sound_speed,
            wind: Vec3::new(self.wind.x, 0., self.wind.y),
        };
        self.scatterers.append_world(
            &mut cues,
            camera,
            &self.wheels,
            &self.terrain,
            self.crash.is_some(),
            &air,
        );
        for source in sources {
            cues.extend(self.scatterers.point(camera, &self.terrain, origin, source));
        }
        let player = (self.airshow.is_none() && self.crash.is_none()).then_some(Jet {
            position: self.track.pos + origin,
            velocity: self.rig.pose().velocity,
            power: (self.engine[0].powi(3) * 0.68 + self.engine[1] * 0.32).clamp(0., 1.),
        });
        let near = if self.flyby_eye.is_some() {
            0.
        } else {
            acoustics::mounted_gain(camera)
        };
        let engine_damage = self.weapons.combat.damage.engines.iter()
            .filter(|&&stage| stage < 3).copied().sum::<u8>() as f32 / 6.;
        let mut actors = self.weapons.combat.engines();
        for (i, history) in self.engines.iter_mut().enumerate() {
            let jet = if i == 0 { player } else { actors.next() };
            history.condition(air.time, if i == 0 { engine_damage } else { self.weapons.combat.engine_distress(i - 1) });
            cues.extend(history.render(
                &air,
                jet,
                &self.scatterers,
                camera,
                &self.terrain,
                i != 0 || near < 1.,
            ));
        }
        let water = self.terrain.sample_region(camera.eye.xz(), self.track.sector) <= 0.;
        cues.extend([air.speed, air.listener.length(), air.eye.y, near, f32::from(water)]);
        cues.extend([0.; acoustics::POINT_SIZE]);
        cues
    }

    pub fn frame(&mut self, view: u32, surfaces: &[f32], fraction: f32, audio: bool) -> Vec<f32> {
        let origin = weapons::origin(&self.track);
        let pos = self.track.pos + origin;
        let velocity = self.rig.pose().velocity;
        let old = self.flyby_eye;
        if view != 2 || velocity.length() < 55. || self.crash.is_some() {
            self.flyby_eye = None;
        } else if old.is_none_or(|eye| {
            (pos - eye).dot(velocity.normalize()) > 580. || pos.distance(eye) > 1700.
        }) {
            let side = velocity.cross(Vec3::Y).normalize_or(Vec3::X);
            let mut eye = pos + velocity * 2.3 + side * 65. + Vec3::Y * 9.;
            let ground = self
                .terrain
                .surface_in((eye - origin).xz(), self.track.sector);
            eye.y = eye.y.max(ground + 5.);
            self.flyby_eye = Some(eye);
        }
        if self.view_mode != view || old != self.flyby_eye {
            self.view_mode = view;
            self.lens = Lens::default();
            self.advance_lens(0.);
        }
        let aspect = self.viewport.aspect();
        let camera = self.camera(aspect, fraction);
        let (stores, mut sources) = self.weapons.signals(&camera, aspect, origin);
        if let Some(position) = self.weapons.combat.cannon_kill.take() {
            sources[2] = Some(position);
        }
        let extra = stores.len() + 17 + weapons::BANDITS * 8 + weapons::FLEET_CUES;
        let mut cues = self.camera_frame(&camera, aspect, audio, sources, extra);
        let gun_end = cues.len();
        cues.extend(self.weapons.support_cues());
        let gun = self.weapons.combat.cues(
            &camera,
            aspect,
            origin,
            &self.terrain,
            Vec3::new(self.wind.x, 0., self.wind.y),
            &mut cues,
        );
        if audio && gun.is_some() {
            let path = self.scatterers.point(&camera, &self.terrain, origin, gun);
            cues[gun_end - path.len()..gun_end].copy_from_slice(&path);
        }
        cues.extend(self.weapons.threat_cues());
        cues.extend(stores);
        self.draw(camera, surfaces, fraction, None);
        cues
    }

    pub fn photo_view(&self, fraction: f32) -> Vec<f32> {
        let aspect = self.viewport.aspect();
        let view = self.camera(aspect, fraction);
        let offset = view.eye - view.position;
        let axes = Mat3::from_cols(view.right, view.up, -view.look);
        let (yaw, pitch, roll) = Quat::from_mat3(&axes).to_euler(EulerRot::YXZ);
        let (heading, elevation, bank) = view.body.to_euler(EulerRot::YXZ);
        vec![
            offset.x,
            offset.y,
            offset.z,
            -yaw.to_degrees(),
            pitch.to_degrees(),
            -roll.to_degrees(),
            2. * view.tan.atan().to_degrees(),
            -heading.to_degrees(),
            elevation.to_degrees(),
            -bank.to_degrees(),
        ]
    }

    pub fn photo_floor(&self, fraction: f32, x: f32, z: f32) -> f32 {
        let pos = self.rig.position(self.track.pos, fraction);
        crate::water::height(
            &self.track.sea,
            pos.xz() + Vec2::new(x, z),
            &self.terrain,
            self.track.sector,
        ) - pos.y
    }

    pub fn photo_frame(
        &mut self,
        surfaces: &[f32],
        fraction: f32,
        lens: &[f32],
        scene: &[f32],
        effects: &[f32],
    ) -> bool {
        let aspect = self.viewport.aspect();
        let mut view = self.camera(aspect, fraction);
        let camera = view.eye;
        view.eye = view.position + Vec3::from_slice(lens);
        self.clear_water(&mut view.eye);
        view.look = Vec3::from_slice(&lens[3..]);
        view.right = Vec3::from_slice(&lens[6..]);
        view.up = Vec3::from_slice(&lens[9..]);
        view.tan = lens[12];
        let (player, actors) = scene.split_at(6);
        let body = orientation(player[3], player[4], player[5]);
        let photo = Photo {
            actors,
            effects,
            wake_rotation: body * view.body.conjugate(),
            detached: camera.distance_squared(view.eye) > 0.25,
        };
        view.position += Vec3::from_slice(player);
        view.body = body;
        self.draw(view, surfaces, fraction, Some(photo))
    }
}
