use crate::{optics::HDR, visibility::MIRROR_SIZE};
use wgpu::*;

const SKY_SIZE: (u32, u32) = (MIRROR_SIZE.0 / 4, MIRROR_SIZE.1 / 4);
const PROBE_SIZE: (u32, u32) = (384, 192);
const SLOPE_SIZE: (u32, u32) = (256, 256);
const LEVELS: u32 = 6;

pub struct Radiance {
    pub base: TextureView,
    pub filtered: TextureView,
    reductions: Vec<BindGroup>,
}

impl Radiance {
    fn new(
        device: &Device,
        filter: &ComputePipeline,
        label: &str,
        (width, height): (u32, u32),
    ) -> Self {
        let map = device.create_texture(&TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: HDR,
            usage: TextureUsages::TEXTURE_BINDING
                | TextureUsages::STORAGE_BINDING
                | TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let level = |base_mip_level| {
            map.create_view(&TextureViewDescriptor {
                base_mip_level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let reductions = (1..LEVELS)
            .map(|i| {
                device.create_bind_group(&BindGroupDescriptor {
                    label: Some(label),
                    layout: &filter.get_bind_group_layout(0),
                    entries: &[
                        BindGroupEntry {
                            binding: 22,
                            resource: BindingResource::TextureView(&level(i - 1)),
                        },
                        BindGroupEntry {
                            binding: 23,
                            resource: BindingResource::TextureView(&level(i)),
                        },
                    ],
                })
            })
            .collect();
        Self {
            base: level(0),
            filtered: map.create_view(&Default::default()),
            reductions,
        }
    }

    fn prefilter(
        &self,
        pass: &mut ComputePass<'_>,
        filter: &ComputePipeline,
        mut area: (u32, u32),
    ) {
        pass.set_pipeline(filter);
        for group in &self.reductions {
            area = (area.0 / 2, area.1 / 2);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(area.0.div_ceil(8), area.1.div_ceil(8), 1);
        }
    }
}

pub struct Reflections {
    pub slopes: Radiance,
    pub mirror: Radiance,
    pub probe: Radiance,
    pub clouds: TextureView,
    sky: ComputePipeline,
    sky_inputs: BindGroup,
    capture: ComputePipeline,
    inputs: BindGroup,
    filter: ComputePipeline,
}

impl Reflections {
    pub fn new(
        device: &Device,
        module: &ShaderModule,
        inputs: &[BindGroupEntry],
        sky_inputs: &[BindGroupEntry],
    ) -> Self {
        let compute = |name| {
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let capture = compute("capture_environment");
        let filter = compute("prefilter");
        let sky = compute("reflect_clouds");
        let clouds = device
            .create_texture(&TextureDescriptor {
                label: Some("Reflected clouds"),
                size: Extent3d {
                    width: SKY_SIZE.0,
                    height: SKY_SIZE.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: HDR,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let mut entries = sky_inputs.to_vec();
        entries.push(BindGroupEntry {
            binding: 25,
            resource: BindingResource::TextureView(&clouds),
        });
        let sky_inputs = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Reflected clouds"),
            layout: &sky.get_bind_group_layout(0),
            entries: &entries,
        });
        let mirror = Radiance::new(device, &filter, "Sea reflection", MIRROR_SIZE);
        let probe = Radiance::new(device, &filter, "Aircraft surroundings", PROBE_SIZE);
        let mut entries = inputs.to_vec();
        entries.push(BindGroupEntry {
            binding: 19,
            resource: BindingResource::TextureView(&probe.base),
        });
        let inputs = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Environment capture"),
            layout: &capture.get_bind_group_layout(0),
            entries: &entries,
        });
        Self {
            slopes: Radiance::new(device, &filter, "Wave slopes", SLOPE_SIZE),
            mirror,
            probe,
            clouds,
            sky,
            sky_inputs,
            capture,
            inputs,
            filter,
        }
    }

    pub fn filter_slopes(&self, pass: &mut ComputePass<'_>) {
        self.slopes.prefilter(pass, &self.filter, SLOPE_SIZE);
    }

    pub fn reflect_clouds(&self, pass: &mut ComputePass<'_>, area: (u32, u32)) {
        pass.set_pipeline(&self.sky);
        pass.set_bind_group(0, &self.sky_inputs, &[]);
        pass.dispatch_workgroups(area.0 / 32, area.1 / 32, 1);
    }

    pub fn capture(&self, pass: &mut ComputePass<'_>) {
        pass.set_pipeline(&self.capture);
        pass.set_bind_group(0, &self.inputs, &[]);
        pass.dispatch_workgroups(PROBE_SIZE.0 / 8, PROBE_SIZE.1 / 8, 1);
        self.probe.prefilter(pass, &self.filter, PROBE_SIZE);
    }

    pub fn filter_mirror(&self, encoder: &mut CommandEncoder, area: (u32, u32)) {
        self.mirror.prefilter(
            &mut encoder.begin_compute_pass(&Default::default()),
            &self.filter,
            area,
        );
    }
}
