use crate::{crash::Crash, terrain::Terrain, view::Pose, visibility::Frustum, world::wrap};
use glam::{Vec2, Vec3, Vec3Swizzles};

const SIZE: usize = 256;
const HALF: f32 = SIZE as f32 * 0.5;
const DT: f32 = 1. / 60.;
const BATCH: usize = 8;
const LIFETIME: u32 = 600;

fn relative(delta: Vec2) -> Vec2 {
    Vec2::new(wrap(delta.x), wrap(delta.y))
}

pub fn pressure(pos: Vec3, velocity: Vec3, thrust: f32, terrain: &Terrain) -> f32 {
    let speed = velocity.xz().length();
    let low = (1. - pos.y / 32.).clamp(0., 1.);
    if low > 0. && speed > 20. && terrain.surface(pos.xz()) == 0. {
        let power = (thrust / 130000.).clamp(0., 1.);
        low.powi(3) * ((speed - 20.) / 190.).min(1.6) * (4.3 + 1.6 * power)
    } else {
        0.
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(target_arch = "wasm32", derive(bytemuck::Pod, bytemuck::Zeroable))]
pub struct Wash {
    pub point: [f32; 2],
    pub strength: f32,
    pub width: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(target_arch = "wasm32", derive(bytemuck::Pod, bytemuck::Zeroable))]
struct Step {
    origin: [f32; 2],
    shift: [f32; 2],
    end: [f32; 2],
    motion: [f32; 2],
    pressure: f32,
    radius: f32,
    impact: f32,
    dt: f32,
    jets: [Wash; 2],
}

#[derive(Default)]
pub struct Field {
    origin: Vec2,
    wash: f32,
    remaining: u32,
    elapsed: f32,
    wreck_step: u32,
    contact: Vec2,
    steps: Vec<Step>,
}

impl Field {
    pub fn placement(&self, eye: Vec2, view: &Frustum) -> [f32; 4] {
        if self.remaining == 0 {
            return [0.; 4];
        }
        let center = eye + relative(self.origin + HALF - eye);
        if !view.intersects(Vec3::new(center.x, 0., center.y), Vec3::new(HALF, 6., HALF)) {
            return [0.; 4];
        }
        let corner = center - HALF;
        let fade = (self.remaining as f32 / 60.).min(1.);
        [corner.x, corner.y, fade, self.wash]
    }

    fn step(
        &mut self,
        center: Vec2,
        end: Vec2,
        motion: Vec2,
        pressure: f32,
        radius: f32,
        hit: f32,
    ) {
        let old = self.origin;
        self.wash = 0.;
        let mut reset = self.remaining == 0;
        if pressure > 0. || hit > 0. {
            self.origin = center.round() - HALF;
            self.remaining = LIFETIME;
        } else {
            self.remaining = self.remaining.saturating_sub(1);
            if self.remaining == 0 {
                self.steps.clear();
                return;
            }
        }
        if self.steps.len() == BATCH {
            self.steps.clear();
            reset = true;
        }
        let shift = if reset {
            Vec2::splat(SIZE as f32)
        } else {
            relative(self.origin - old)
        };
        self.steps.push(Step {
            origin: self.origin.to_array(),
            shift: shift.to_array(),
            end: relative(end - self.origin).to_array(),
            motion: motion.to_array(),
            pressure,
            radius,
            impact: hit,
            dt: DT,
            jets: [Wash::default(); 2],
        });
    }

    pub fn flyby(
        &mut self,
        dt: f32,
        pos: Vec3,
        velocity: Vec3,
        thrust: f32,
        terrain: &Terrain,
    ) -> f32 {
        self.elapsed += dt;
        if self.elapsed < DT {
            return 0.;
        }
        self.elapsed -= DT;
        let pressure = pressure(pos, velocity, thrust, terrain);
        if pressure == 0. && self.remaining == 0 {
            return 0.;
        }
        let direction = velocity.xz().normalize_or_zero();
        self.step(
            pos.xz() - 44. * direction,
            pos.xz() - 3. * direction,
            velocity.xz() * DT,
            pressure,
            2.8 + 0.1 * pos.y,
            0.,
        );
        pressure
    }

    pub fn powered_flyby(
        &mut self,
        dt: f32,
        pos: Vec3,
        pose: Pose,
        thrust: f32,
        terrain: &Terrain,
    ) -> (f32, [Wash; 2]) {
        let pressure = self.flyby(dt, pos, pose.velocity, thrust, terrain);
        if pressure <= 0. || thrust <= 0. {
            return (pressure, [Wash::default(); 2]);
        }
        let power = (thrust / 130000.).min(1.3);
        let jets = [-1.04, 1.04].map(|x| {
            let nozzle = pos + pose.body * Vec3::new(x, 0., 6.97);
            let reach = (nozzle.y * 0.57).clamp(1., 10.);
            let target = nozzle + pose.body * Vec3::Z * reach;
            let coupling = (1. - target.y / 19.).clamp(0., 1.);
            if coupling == 0. || terrain.surface(target.xz()) > 0. {
                return Wash::default();
            }
            Wash {
                point: target.xz().to_array(),
                strength: pressure.sqrt() * power * coupling * coupling,
                width: 0.95 + reach * 0.14,
            }
        });
        self.wash = (0.5 * (jets[0].strength + jets[1].strength)).min(1.);
        self.steps.last_mut().unwrap().jets = jets.map(|jet| Wash {
            point: relative(Vec2::from(jet.point) - self.origin).to_array(),
            ..jet
        });
        (pressure, jets)
    }

    pub fn impact(&mut self, point: Vec2, velocity: Vec3) {
        self.contact = point;
        let hit = ((velocity.xz().length() + 2. * (-velocity.y).max(0.)) / 220.).clamp(0.12, 1.6);
        self.step(point, point, Vec2::ZERO, 0., 3. + 2.4 * hit, hit);
    }

    pub fn wreck(&mut self, age: f32, crash: &Crash) {
        let target = (age / DT + 0.0001) as u32;
        while self.wreck_step < target && self.remaining > 0 {
            self.wreck_step += 1;
            let (end, speed) = crash.water_contact(self.wreck_step as f32 * DT);
            let motion = relative(end - self.contact);
            self.contact = end;
            let pressure = if motion.length_squared() > 0.01 {
                12. * (speed / 210.).min(1.5)
            } else {
                0.
            };
            let center = self.origin + HALF;
            let follow = relative(end - center).clamp_length_max(70.);
            self.step(end - follow, end, motion, pressure, 3.1, 0.);
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod gpu {
    use super::*;
    use wgpu::{util::DeviceExt, *};

    const GRID: usize = SIZE + 64;

    pub struct Water {
        pub field: Field,
        pub state: [TextureView; 2],
        pipeline: ComputePipeline,
        input: Buffer,
        groups: [BindGroup; BATCH],
        slot: usize,
        indices: Buffer,
        patches: Vec<crate::visibility::GridPatch>,
    }

    impl Water {
        pub fn new(
            device: &Device,
            module: &ShaderModule,
            sampler: &Sampler,
            relief: &TextureView,
        ) -> Self {
            let state = [0, 1].map(|_| {
                device
                    .create_texture(&TextureDescriptor {
                        label: Some("Water height and velocity"),
                        size: Extent3d {
                            width: SIZE as u32,
                            height: SIZE as u32,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: TextureDimension::D2,
                        format: TextureFormat::Rgba16Float,
                        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
                        view_formats: &[],
                    })
                    .create_view(&Default::default())
            });
            let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some("Interactive water"),
                layout: None,
                module,
                entry_point: Some("simulate_water"),
                compilation_options: Default::default(),
                cache: None,
            });
            let input = device.create_buffer(&BufferDescriptor {
                label: Some("Water steps"),
                size: BATCH as u64 * 256,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let layout = pipeline.get_bind_group_layout(0);
            let groups = std::array::from_fn(|i| {
                device.create_bind_group(&BindGroupDescriptor {
                    label: Some("Water step"),
                    layout: &layout,
                    entries: &[
                        BindGroupEntry {
                            binding: 3,
                            resource: BindingResource::Sampler(sampler),
                        },
                        BindGroupEntry {
                            binding: 6,
                            resource: BindingResource::TextureView(relief),
                        },
                        BindGroupEntry {
                            binding: 28,
                            resource: BindingResource::TextureView(&state[i % 2]),
                        },
                        BindGroupEntry {
                            binding: 29,
                            resource: BindingResource::TextureView(&state[1 - i % 2]),
                        },
                        BindGroupEntry {
                            binding: 30,
                            resource: BindingResource::Buffer(BufferBinding {
                                buffer: &input,
                                offset: i as u64 * 256,
                                size: BufferSize::new(size_of::<Step>() as u64),
                            }),
                        },
                    ],
                })
            });
            let mut cells = Vec::with_capacity((GRID - 1).pow(2) * 6);
            for z in 0..GRID - 1 {
                for x in 0..GRID - 1 {
                    let a = (z * GRID + x) as u32;
                    let b = a + GRID as u32;
                    cells.extend([a, b, a + 1, a + 1, b, b + 1]);
                }
            }
            let patches = crate::visibility::grid_patches(
                &mut cells,
                GRID as u32,
                |cell| {
                    let grid = cell - GRID as f32 * 0.5;
                    let outer = (grid.abs() - 48.).max(0.);
                    grid + grid.signum() * ((0.035 * outer).exp_m1() / 0.035 - outer)
                },
                (-32., 32.),
            );
            let indices = device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Water grid"),
                contents: bytemuck::cast_slice(&cells),
                usage: BufferUsages::INDEX,
            });
            Self {
                field: Field::default(),
                state,
                pipeline,
                input,
                groups,
                slot: 0,
                indices,
                patches,
            }
        }

        pub fn integrate(&mut self, queue: &Queue, pass: &mut ComputePass) {
            if self.field.steps.is_empty() {
                return;
            }
            pass.set_pipeline(&self.pipeline);
            for step in self.field.steps.drain(..) {
                queue.write_buffer(
                    &self.input,
                    self.slot as u64 * 256,
                    bytemuck::bytes_of(&step),
                );
                pass.set_bind_group(0, &self.groups[self.slot], &[]);
                pass.dispatch_workgroups(SIZE as u32 / 8, SIZE as u32 / 8, 1);
                self.slot = (self.slot + 1) % BATCH;
            }
        }

        pub fn draw(
            &self,
            pass: &mut RenderPass,
            pipeline: &RenderPipeline,
            groups: &[BindGroup; 2],
            frustum: &Frustum,
            eye: Vec2,
        ) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &groups[self.slot % 2], &[]);
            pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint32);
            crate::visibility::visible_ranges(&self.patches, frustum, eye.round(), |range| {
                pass.draw_indexed(range, 0, 0..1);
            });
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use gpu::Water;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{terrain::FIELD_X, view::Rig, world::PERIOD};
    use glam::{Mat4, Quat};
    use std::sync::LazyLock;

    static SEA: LazyLock<Terrain> = LazyLock::new(Terrain::generate);

    #[test]
    fn exhaust_tracks_both_nozzles_and_stops_when_power_or_coupling_is_lost() {
        let mut field = Field::default();
        let mut pose = Pose {
            velocity: Vec3::NEG_Z * 180.,
            ..Default::default()
        };
        let pos = Vec3::Y * 5.;
        let (_, jets) = field.powered_flyby(DT, pos, pose, 110000., &SEA);
        assert!(jets[0].point[0] < 0. && jets[1].point[0] > 0.);
        assert!(jets[0].point[1] > 6.97 && jets[0].strength > 0.);
        for (jet, cell) in jets.iter().zip(field.steps[0].jets) {
            assert!((Vec2::from(cell.point) + field.origin).abs_diff_eq(jet.point.into(), 1e-5));
        }
        pose.body = Quat::from_rotation_z(0.6);
        let (_, banked) = field.powered_flyby(DT, pos, pose, 110000., &SEA);
        assert!(banked[0].strength > banked[1].strength);
        let (pressure, idle) = field.powered_flyby(DT, pos, pose, 0., &SEA);
        assert!(pressure > 0. && field.wash == 0.);
        assert_eq!(idle, [Wash::default(); 2]);
        let (_, high) = field.powered_flyby(DT, pos.with_y(24.), pose, 110000., &SEA);
        assert_eq!(high, [Wash::default(); 2]);
    }

    #[test]
    fn flyby_sweeps_two_flight_ticks_and_fades_with_altitude() {
        let mut field = Field::default();
        let v = Vec3::NEG_Z * 210.;
        let p = Vec3::Y * 5.;
        field.flyby(DT, p.with_y(32.), v, 100000., &SEA);
        field.flyby(DT, p.with_x(FIELD_X), v, 100000., &SEA);
        field.flyby(DT, p, -Vec3::Z, 100000., &SEA);
        field.flyby(0., p, v, 100000., &SEA);
        field.flyby(DT * 0.5, p, v, 100000., &SEA);
        assert!(field.steps.is_empty());
        field.flyby(DT * 0.5, p + v * (DT * 0.5), v, 100000., &SEA);
        assert_eq!(field.steps.len(), 1);
        let low = field.steps[0];
        assert_eq!(low.shift, [SIZE as f32; 2]);
        assert!(Vec2::from(low.motion).abs_diff_eq(Vec2::new(0., -3.5), 1e-5));
        field.flyby(DT, p.with_y(16.), v, 100000., &SEA);
        assert!(field.steps[1].pressure > 0. && field.steps[1].pressure < low.pressure);
        field.flyby(DT, p, v, 0., &SEA);
        assert!(field.steps[2].pressure < low.pressure);
    }

    #[test]
    fn shifting_at_the_seam_preserves_world_space_and_expiry_clears_history() {
        let mut field = Field::default();
        let a = Vec2::X * (PERIOD * 0.5 - 1.);
        let b = -a;
        field.impact(a, Vec3::NEG_Y * 100.);
        let view = Frustum::new(Mat4::from_translation(Vec3::X * a.x));
        assert_eq!(field.placement(b, &view)[0], b.x - 2. - HALF);
        field.step(b, b, Vec2::X * 2., 1., 4., 0.);
        assert_eq!(field.steps[1].shift, [2., 0.]);
        assert_eq!(
            field.placement(Vec2::ZERO, &Frustum::new(Mat4::IDENTITY))[2],
            0.
        );
        for _ in 0..LIFETIME {
            field.steps.clear();
            field.step(b, b, Vec2::ZERO, 0., 4., 0.);
        }
        assert!(field.steps.is_empty());
        assert_eq!(field.placement(b, &view)[2], 0.);
        field.impact(b, Vec3::NEG_Y * 10.);
        assert_eq!(field.steps[0].shift, [SIZE as f32; 2]);
    }

    #[test]
    fn impact_and_subsequent_contacts_are_independent_of_render_rate() {
        let point = Vec3::new(3.25, 0., 2.5);
        let velocity = Vec3::new(0., -6., -210.);
        let trace = |hz| {
            let mut crash = Crash::new(point, Vec3::Y * 2., Quat::IDENTITY, velocity, &SEA);
            let mut field = Field::default();
            field.impact(point.xz(), velocity);
            let mut steps = Vec::new();
            for _ in 0..hz {
                let age = crash.advance(1. / hz as f32, &SEA);
                field.wreck(age, &crash);
                steps.append(&mut field.steps);
            }
            let mut view = Rig::default().view(point, 1.6, 1, 1.);
            crash.camera(&mut view, 1.6, &SEA);
            let mut debris = Vec::new();
            crash.particles(&view, Vec2::ZERO, &SEA, &mut debris);
            assert!(debris.iter().all(|piece| piece[10] == 2.));
            steps
        };
        let steps = trace(30);
        assert_eq!(steps, trace(120));
        assert_eq!(steps.len(), 61);
        let first = steps[0];
        assert_eq!(Vec2::from(first.origin) + Vec2::from(first.end), point.xz());
        assert!(first.impact > 0. && steps[1..].iter().all(|s| s.impact == 0.));
        assert!(steps.iter().any(|s| s.pressure > 0. && s.motion[1] < -1.));
    }
}
