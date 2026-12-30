use super::*;
pub fn shader() -> strata_engine::render::shaders::Shader {
    strata_engine::render::include_scene!()
}
impl<R: Renderer> Game<R> {
    pub(super) fn draw(
        &mut self,
        camera: View,
        surfaces: &[f32],
        fraction: f32,
        photo: Option<Photo<'_>>,
    ) -> bool {
        let view = if photo.is_some() {
            u32::MAX
        } else {
            self.view_mode
        };

        let mut data = [0_f32; UNIFORMS];
        data[..6].copy_from_slice(surfaces);
        data[6] = self.track.gear;
        data[7] = self.heat.0;
        data[8..12].copy_from_slice(&self.engine);
        data[WHEELS..WHEELS + 7].copy_from_slice(&self.wheels);
        let sandbox = self.sandbox.is_some();
        data[WHEELS + 7] = if sandbox { -1. } else { self.deck_part };
        data[WHEELS + 8] = crate::terrain::FIELD_X;
        data[WHEELS + 9] = crate::terrain::RUNWAY_END;

        data[WHEELS + 10] = self.weapons.tracked() as f32;
        let damage = self.damage();
        let wing_damage = if self.crash.is_none() {
            damage & 0x707
        } else {
            0
        };
        let wind = Vec3::new(self.wind.x, 0., self.wind.y);
        data[WHEELS + 11] = ((damage & 0xffffff) | ((damage >> 24) << 4)) as f32;
        data[WHEELS + 12..STORES].copy_from_slice(&self.pendant);
        if let Some(crash) = &self.crash {
            crash.uniforms(&mut data[IMPACT..WHEELS]);
            crash.scar_uniforms(&mut data[SCARS..REFLECTORS]);
        } else {
            self.weapons
                .combat
                .wing_transforms(&mut data[IMPACT + 8..IMPACT + 56]);
            data[IMPACT + 12..IMPACT + 16].copy_from_slice(&self.weapons.combat.damage.skin_flow(
                self.rig.pose(),
                wind,
                sandbox,
            ));
        }
        let origin = weapons::origin(&self.track);
        let View {
            body: rotation,
            position: pos,
            eye,
            look,
            right,
            up,
            tan,
            ..
        } = camera;

        let region = origin.xz();
        let relight = std::mem::take(&mut self.relight);
        let mode = if view == 6 {
            view + self.weapons.fired() as u32
        } else {
            view
        };
        let mut plan = self.view_state.prepare(
            RenderView {
                viewport: self.viewport,
                camera: Camera {
                    mode,
                    eye,
                    forward: look,
                    right,
                    up,
                    tan_half_fov: tan,
                },
                subject: Mat4::from_rotation_translation(rotation, pos),
                time: self.time,
                grade: photo
                    .as_ref()
                    .map(|shot| shot.effects.try_into().expect("photo controls")),
                detail_layers: self.renderer.detail_layers(),
            },
            Lighting {
                sun: &self.daylight,
                sky: &mut self.storm,
                ocean: &self.track.sea,
                velocity: self.lens.velocity,
                wind: self.wind,
                region,
                cut: relight,
            },
        );
        let patch = self.ripples.placement(eye.xz(), &plan.frustum);
        plan.set_water_patch(patch);
        let main = &plan.frustum;
        let reflected = &plan.reflected;
        self.ripples.uniforms(&mut data[WATER..], eye, main);
        let missiles = self
            .weapons
            .uniforms(&mut data[STORES..FIRES], origin, fraction);
        let fires = self
            .weapons
            .fire_groups(&mut data[FIRES..FIGHTERS], self.wind, look);
        let fighters = self
            .weapons
            .combat
            .models(&mut data[FIGHTERS..STAGED], origin, fraction);
        for (i, engine) in self.weapons.combat.engines().enumerate() {
            data[FIGHTERS + 16 * i + 7] = engine.power;
        }
        let hostile = self
            .weapons
            .hostile_models(&mut data[HOSTILE..CATAPULT], origin, fraction);
        let redraw_ship = relight
            || self.ship_light.distance_squared(self.daylight.key) > 0.00025_f32.powi(2)
            || (photo.is_some() && self.ship_light != self.daylight.key);
        if redraw_ship {
            self.ship_light = self.daylight.key;
        }
        let x = self.ship_light.cross(Vec3::Y).normalize();
        let y = x.cross(self.ship_light);
        let reach = Vec3::new(62., 25., 190.);
        for (row, axis) in data[SHIP_LIGHT..].as_chunks_mut::<4>().0.iter_mut().zip([
            x / x.abs().dot(reach),
            y / y.abs().dot(reach),
            self.ship_light / 420.,
        ]) {
            row[..3].copy_from_slice(&axis.to_array());
        }
        let lines = self
            .shades
            .follow(&self.terrain, self.daylight.key, relight);
        data[CATAPULT..SHIP_LIGHT].copy_from_slice(&self.weapons.combat.catapult());
        let mounted = self.weapons.mounted();
        let hostiles = self.terrain.hostiles;
        let flying = self.crash.is_none() && self.airshow.is_none();
        let aircraft = self.airshow.is_none()
            && self
                .crash
                .as_ref()
                .map_or_else(|| view != 1 && main.sphere(pos, 12.), Crash::visible_wreck);
        let plume = pos + rotation * Vec3::Z * 14.;
        if let Some(crash) = &self.crash {
            crash.particles(&camera, self.wind, &self.terrain, &mut self.particles);
        } else {
            self.wake.visible_particles(
                fraction,
                eye - pos,
                look,
                Some(&Frustum::new(
                    plan.view_projection * Mat4::from_translation(pos),
                )),
                photo.as_ref().map(|shot| shot.wake_rotation),
                &mut self.particles,
            );
        }
        let vapor_count = if flying {
            self.particles.len() as u32
        } else {
            0
        };
        self.weapons
            .particles(&camera, origin, fraction, wind, &mut self.particles);
        let detached = photo.as_ref().is_some_and(|shot| shot.detached);
        let staged = photo.map(|shot| {
            weapons::stage(
                shot.actors,
                &camera,
                wind,
                &mut data[STAGED..HOSTILE],
                &mut self.particles,
            )
        });
        let models = |visible: bool| Models {
            region,
            deck_camera: self.airshow.is_some(),
            fired: self.airshow.as_ref().map_or([false; 2], |show| show.fired),
            hostiles,
            aircraft: visible.then_some(pos),
            gear: self.track.gear,
            wing_damage,
            mounted,
            missiles,
            hostile,
            fighters,
            staged,
        };
        let reflected_count =
            self.spray
                .particles(&camera, self.lens.velocity, fraction, &mut self.particles);
        let reflected_aircraft = plan.mirror_size.0 > 0
            && if flying {
                reflected.sphere(pos, 12.)
            } else {
                aircraft
            };

        self.draws.clear();
        if !sandbox {
            self.mesh.landscape.submit(&plan, &mut self.draws);
        }
        if redraw_ship {
            self.mesh.carrier_shadow(&mut self.draws.static_shadow);
        }
        if flying || (aircraft && !self.water_impact()) {
            self.mesh.aircraft(
                &mut self.draws.shadow,
                self.track.gear,
                true,
                mounted,
                wing_damage,
            );
        }
        if sandbox {
            self.mesh.aircraft(
                &mut self.draws.opaque,
                self.track.gear,
                true,
                mounted,
                wing_damage,
            );
        } else {
            if plan.redraw_mirror {
                self.mesh.draw(
                    &mut self.draws.reflected,
                    reflected,
                    Vec3::new(eye.x, -eye.y, eye.z),
                    plan.reflected_pixels,
                    models(reflected_aircraft),
                );
            }
            self.mesh.draw(
                &mut self.draws.opaque,
                main,
                eye,
                plan.detail_pixels,
                models(aircraft),
            );
            self.shore.update(
                &self.terrain,
                &self.shades.texels,
                region,
                eye,
                plan.scenery_scale,
                main,
            );
        }

        let last_engine = fighters
            .iter()
            .chain(staged.iter().flatten())
            .enumerate()
            .filter_map(|(i, jet)| jet.map(|_| i))
            .last();
        let plume_end = last_engine.map_or(2 + missiles, |i| {
            2 + weapons::STATIONS as u32 + 2 * (i as u32 + 1)
        });
        let plumes = [
            main.sphere(plume, 8.) && view != 1,
            eye.y < 160. && reflected.sphere(plume, 8.),
        ]
        .map(|visible| (if flying && visible { 0 } else { 2 })..plume_end);
        if self.crash.is_none()
            && (aircraft
                || reflected_aircraft
                || self.storm.wet()
                || staged.is_some()
                || self.airshow.is_some())
        {
            self.view_state.update_probe(&mut plan);
        }
        let traceable = flying && self.damage() & 0xffff == 0;
        plan.set_ray_tracing(traceable && self.view_state.quality.ray_tracing);
        if plan.ray_tracing() && self.storm.wet() {
            let height = self.terrain.surface_in(pos.xz(), self.track.sector);
            if height > 0. && (pos.y - height).abs() < 48. {
                plan.trace_plane(height, Vec3::new(6.2, 3.6, 9.5));
                data[REFLECTORS..REFLECTORS + 4].copy_from_slice(&self.trace_roots);
                for (i, (row, station)) in data[REFLECTORS + 4..WATER]
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(self.mesh.stations)
                    .enumerate()
                {
                    let attached =
                        mounted.map_or(-1., |count| f32::from(i + count >= weapons::STATIONS));
                    *row = station.extend(attached).to_array();
                }
            }
        }
        let tracks = if flying && (aircraft || reflected_aircraft) && self.storm.skin > 0. {
            self.runoff.tracks()
        } else {
            &[]
        };
        let particles = self.particles.len() as u32;
        let reflected_end = if flying { reflected_count } else { particles };
        let empty_shore = Default::default();
        let rain = self.storm.drops(eye.y);
        let contacts = if !sandbox && rain > 0 && eye.y < 16. && plan.water {
            2048
        } else {
            0
        };
        let rendered = self.renderer.render(RenderFrame {
            plan: &plan,
            materials: &data,
            draws: &self.draws,
            shore: if sandbox {
                &empty_shore
            } else {
                &self.shore.levels
            },
            grass: !sandbox
                && (self.view_state.quality.epic || self.renderer.detail_layers() >= 4)
                && eye.y < 660.
                && self.terrain.grass_in_reach(eye),
            mountains: !sandbox && (plan.lowest_ray < 0. || eye.y < 2400.),
            draw_water: !sandbox
                && plan.water
                && (patch[2] > 0. || eye.y < 16. + 1400. * (-plan.lowest_ray).clamp(0., 1.)),
            relief: &self.shades.texels,
            changed_rows: lines,
            effects: Effects {
                particles: &self.particles,
                layers: &[
                    [0..vapor_count, 0..0],
                    [0..if self.storm.striking() { 96 } else { 0 }, 0..0],
                    [0..fires, 0..fires],
                    [vapor_count..particles, vapor_count..reflected_end],
                    plumes,
                    [0..contacts, 0..0],
                ],
                raindrops: rain,
                lens: if detached { &() } else { &self.lens },
                tracks,
                water_steps: &mut self.ripples.steps,
            },
        });
        if !rendered {
            self.view_state.invalidate();
            self.relight = true;
        }
        rendered
    }
}
