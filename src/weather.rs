use crate::storm::{BLEND, ROWS};
use wgpu::{util::DeviceExt, *};

const NOISE: u32 = 128;
const DETAIL_LEVELS: u32 = 6;
const LIGHT: u32 = ROWS * 8;
const LAYERS: u32 = 48;
pub const VIEW: (u32, u32) = (1152, 648);

pub struct Weather {
    snapshot: (ComputePipeline, BindGroup),
    bake: (ComputePipeline, BindGroup),
    blend: (ComputePipeline, BindGroup),
    march: ComputePipeline,
    reproject: ComputePipeline,
    inputs: [[BindGroup; 2]; 2],
    pub sunlight: TextureView,
    pub scattering: [TextureView; 2],
    pub field: TextureView,
    pub detail: TextureView,
}

impl Weather {
    pub fn new(
        device: &Device,
        queue: &Queue,
        module: &ShaderModule,
        uniform: &Buffer,
        sampler: &Sampler,
        relief: &TextureView,
        coverage: &TextureView,
        elevation: &TextureView,
    ) -> Self {
        let volume = |label, width, height, depth_or_array_layers, format, mip_level_count| {
            device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers,
                },
                mip_level_count,
                sample_count: 1,
                dimension: TextureDimension::D3,
                format,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
                view_formats: &[],
            })
        };
        let field = volume(
            "Cloud noise",
            NOISE,
            NOISE,
            NOISE,
            TextureFormat::Rgba8Unorm,
            1,
        )
        .create_view(&Default::default());
        let detail_map = volume(
            "Cloud billows and fibres",
            NOISE,
            NOISE,
            NOISE,
            TextureFormat::Rgba8Unorm,
            DETAIL_LEVELS,
        );
        let detail = detail_map.create_view(&Default::default());
        let sunlight = volume(
            "Sun transmittance",
            LIGHT,
            LIGHT,
            LAYERS,
            TextureFormat::Rgba8Unorm,
            1,
        )
        .create_view(&Default::default());
        let scattering = [0, 1].map(|_| {
            volume(
                "View scattering",
                VIEW.0,
                VIEW.1,
                16,
                TextureFormat::Rgba16Float,
                1,
            )
            .create_view(&Default::default())
        });
        let pipeline = |name| {
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let bind = |name, pipeline: &ComputePipeline, entries: &[BindGroupEntry]| {
            device.create_bind_group(&BindGroupDescriptor {
                label: Some(name),
                layout: &pipeline.get_bind_group_layout(0),
                entries,
            })
        };
        let compute = |name, entries: &[BindGroupEntry]| {
            let pipeline = pipeline(name);
            let group = bind(name, &pipeline, entries);
            (pipeline, group)
        };
        fn texture(binding: u32, view: &TextureView) -> BindGroupEntry<'_> {
            BindGroupEntry {
                binding,
                resource: BindingResource::TextureView(view),
            }
        }
        let linear = BindGroupEntry {
            binding: 3,
            resource: BindingResource::Sampler(sampler),
        };
        let (noise, output) = compute("weather_noise", &[texture(7, &field)]);
        let level = |base_mip_level| {
            detail_map.create_view(&TextureViewDescriptor {
                base_mip_level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let (billows, first) = compute("cloud_noise", &[texture(7, &level(0))]);
        let filter = pipeline("filter_noise");
        let strips = device.create_buffer(&BufferDescriptor {
            label: Some("Cloud strip transitions"),
            size: u64::from(LIGHT * 8 * BLEND * LAYERS * 8),
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let frame = BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        };
        let history = BindGroupEntry {
            binding: 44,
            resource: strips.as_entire_binding(),
        };
        let snapshot = compute(
            "snapshot_clouds",
            &[frame.clone(), texture(10, &sunlight), history.clone()],
        );
        let bake = compute(
            "sunlight_volume",
            &[
                frame.clone(),
                linear.clone(),
                texture(8, &field),
                texture(9, &sunlight),
                texture(40, coverage),
                history.clone(),
            ],
        );
        let blend = compute("blend_clouds", &[frame, texture(9, &sunlight), history]);
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
            pass.set_pipeline(&noise);
            pass.set_bind_group(0, &output, &[]);
            pass.dispatch_workgroups(NOISE / 4, NOISE / 4, NOISE / 4);
            pass.set_pipeline(&billows);
            pass.set_bind_group(0, &first, &[]);
            pass.dispatch_workgroups(NOISE / 4, NOISE / 4, NOISE / 4);
            pass.set_pipeline(&filter);
            for i in 1..DETAIL_LEVELS {
                let group = bind(
                    "Cloud mip",
                    &filter,
                    &[texture(8, &level(i - 1)), texture(7, &level(i))],
                );
                let n = (NOISE >> i).div_ceil(4);
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(n, n, n);
            }
        }
        queue.submit([encoder.finish()]);
        let rainbow = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Raindrop scattering phase"),
            contents: bytemuck::cast_slice(&crate::rainbow::phase_table()),
            usage: BufferUsages::STORAGE,
        });
        let [march, reproject] = ["integrate_sky", "reproject_sky"].map(pipeline);
        let inputs = [0, 1].map(|i| {
            let entries = [
                BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                linear.clone(),
                texture(6, relief),
                texture(8, &field),
                texture(10, &sunlight),
                texture(11, &scattering[i]),
                BindGroupEntry {
                    binding: 39,
                    resource: rainbow.as_entire_binding(),
                },
                texture(40, coverage),
                texture(20, elevation),
                texture(27, &scattering[1 - i]),
                texture(47, &detail),
            ];
            [&march, &reproject].map(|pipeline| {
                device.create_bind_group(&BindGroupDescriptor {
                    label: Some("View scattering"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &entries,
                })
            })
        });
        Self {
            snapshot,
            bake,
            blend,
            march,
            reproject,
            inputs,
            sunlight,
            scattering,
            field,
            detail,
        }
    }

    /// Rebuild rows of the sunlight volume for the current cloud cover, from
    /// the row in the uniforms.
    pub fn rebuild(&self, pass: &mut ComputePass<'_>, rows: u32, blending: u32) {
        let mut dispatch = |(pipeline, group): &(ComputePipeline, BindGroup), count, layers| {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(LIGHT / 8, count, layers);
        };
        if rows == 1 {
            dispatch(&self.snapshot, 1, LAYERS);
        }
        if rows > 0 {
            dispatch(&self.bake, rows, 1);
        }
        if blending != 0 {
            dispatch(&self.blend, BLEND, LAYERS);
        }
    }

    pub fn integrate(
        &self,
        pass: &mut ComputePass<'_>,
        (width, height): (u32, u32),
        target: usize,
        stride: u32,
    ) {
        let [march, reproject] = &self.inputs[target];
        pass.set_pipeline(&self.march);
        pass.set_bind_group(0, march, &[]);
        pass.dispatch_workgroups(width.div_ceil(8 * stride), height.div_ceil(16), 1);
        pass.set_pipeline(&self.reproject);
        pass.set_bind_group(0, reproject, &[]);
        pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
    }
}
