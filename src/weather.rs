use wgpu::{util::DeviceExt, *};

const NOISE: u32 = 128;
const LIGHT: u32 = 256;
pub const VIEW: (u32, u32) = (960, 540);

pub struct Weather {
    bake: (ComputePipeline, BindGroup),
    march: ComputePipeline,
    reproject: ComputePipeline,
    inputs: [[BindGroup; 2]; 2],
    pub sunlight: TextureView,
    pub scattering: [TextureView; 2],
    pub field: TextureView,
}

impl Weather {
    pub fn new(
        device: &Device,
        queue: &Queue,
        module: &ShaderModule,
        uniform: &Buffer,
        sampler: &Sampler,
        relief: &TextureView,
    ) -> Self {
        let volume = |label, width, height, depth_or_array_layers, format| {
            device
                .create_texture(&TextureDescriptor {
                    label: Some(label),
                    size: Extent3d {
                        width,
                        height,
                        depth_or_array_layers,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D3,
                    format,
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
                    view_formats: &[],
                })
                .create_view(&TextureViewDescriptor::default())
        };
        let field = volume(
            "Cloud noise",
            NOISE,
            NOISE,
            NOISE,
            TextureFormat::Rgba8Unorm,
        );
        let sunlight = volume(
            "Sun transmittance",
            LIGHT,
            LIGHT,
            48,
            TextureFormat::Rgba8Unorm,
        );
        let scattering = [0, 1].map(|_| {
            volume(
                "View scattering",
                VIEW.0,
                VIEW.1,
                16,
                TextureFormat::Rgba16Float,
            )
        });
        let compute = |name, entries: &[BindGroupEntry]| {
            let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            });
            let group = device.create_bind_group(&BindGroupDescriptor {
                label: Some(name),
                layout: &pipeline.get_bind_group_layout(0),
                entries,
            });
            (pipeline, group)
        };
        let texture = |binding, view| BindGroupEntry {
            binding,
            resource: BindingResource::TextureView(view),
        };
        let linear = BindGroupEntry {
            binding: 3,
            resource: BindingResource::Sampler(sampler),
        };
        let (noise, output) = compute("weather_noise", &[texture(7, &field)]);
        let (light, density) = compute(
            "sunlight_volume",
            &[
                BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                linear.clone(),
                texture(8, &field),
                texture(9, &sunlight),
            ],
        );
        let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor::default());
            pass.set_pipeline(&noise);
            pass.set_bind_group(0, &output, &[]);
            pass.dispatch_workgroups(NOISE / 4, NOISE / 4, NOISE / 4);
            pass.set_pipeline(&light);
            pass.set_bind_group(0, &density, &[]);
            pass.dispatch_workgroups(LIGHT / 8, LIGHT / 8, 1);
        }
        queue.submit([encoder.finish()]);
        let rainbow = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Raindrop scattering phase"),
            contents: bytemuck::cast_slice(&crate::rainbow::phase_table()),
            usage: BufferUsages::STORAGE,
        });
        let [march, reproject] = ["integrate_sky", "reproject_sky"].map(|name| {
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        });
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
                texture(27, &scattering[1 - i]),
            ];
            [&march, &reproject].map(|pipeline| {
                let count = entries.len() - usize::from(std::ptr::eq(pipeline, &march));
                device.create_bind_group(&BindGroupDescriptor {
                    label: Some("View scattering"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &entries[..count],
                })
            })
        });
        Self {
            bake: (light, density),
            march,
            reproject,
            inputs,
            sunlight,
            scattering,
            field,
        }
    }

    /// Rebuild rows of the sunlight volume for the current cloud cover, from
    /// the row in the uniforms.
    pub fn rebuild(&self, pass: &mut ComputePass<'_>, rows: u32) {
        pass.set_pipeline(&self.bake.0);
        pass.set_bind_group(0, &self.bake.1, &[]);
        pass.dispatch_workgroups(LIGHT / 8, rows, 1);
    }

    pub fn integrate(
        &self,
        pass: &mut ComputePass<'_>,
        (width, height): (u32, u32),
        target: usize,
    ) {
        let [march, reproject] = &self.inputs[target];
        pass.set_pipeline(&self.march);
        pass.set_bind_group(0, march, &[]);
        pass.dispatch_workgroups(width.div_ceil(16), height.div_ceil(16), 1);
        pass.set_pipeline(&self.reproject);
        pass.set_bind_group(0, reproject, &[]);
        pass.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
    }
}
