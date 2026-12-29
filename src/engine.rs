use crate::terrain::{SIZE, Terrain};
use crate::{
    acoustics::{
        self,
        propagation::{self, Air, Jet},
    },
    canopy, carrier,
    crash::{self, Crash},
    daylight::{self, Daylight, Shades},
    ecology::{self, Grove},
    forest,
    heat::Heat,
    lens::Lens,
    mesh::{Mesh, Models, Vertex},
    optics::{HDR, Optics},
    reflections::Reflections,
    rocks,
    runoff::{self, Runoff},
    sea::{self, Sea},
    spray::{MAX_SPRAY, Spray},
    storm::{self, Storm},
    temporal::{Frame, History},
    timing::Timer,
    view::{Pose, Rig, View},
    visibility::{Frustum, MIRROR_SIZE, mirror_extent},
    wake::{Billboard, Emission, MAX_PARTICLES, Wake},
    water::Water,
    weapons::{self, Weapons},
    weather::{self, Weather},
    world::{Track, orientation},
};
use glam::{EulerRot, Mat3, Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use wasm_bindgen::prelude::*;
use web_sys::js_sys;
use wgpu::{
    util::{DeviceExt, TextureDataOrder},
    *,
};
pub const SAMPLES: u32 = 4;
const MIRROR_SCALE: f32 = 0.88;
const WHEELS: usize = 100 + crash::UNIFORMS;
const STORES: usize = WHEELS + 28;
const FIRES: usize = STORES + weapons::UNIFORMS;
const FIGHTERS: usize = FIRES + 8;
const STAGED: usize = FIGHTERS + weapons::BANDITS * 16;
const HOSTILE: usize = STAGED + weapons::STAGED * 16;
const CATAPULT: usize = HOSTILE + weapons::BANDITS * 16;
const WEATHER: usize = CATAPULT + 4;
const DAYLIGHT: usize = WEATHER + storm::UNIFORMS;
const GRADING: usize = DAYLIGHT + daylight::UNIFORMS;
const SHIP_LIGHT: usize = GRADING + 12;
const SCARS: usize = SHIP_LIGHT + 12;
const SWELL: usize = SCARS + crash::SCAR_UNIFORMS;
const UNIFORMS: usize = SWELL + sea::UNIFORMS;

struct MirrorFrame {
    eye: Vec3,
    projection: Mat4,
    area: (u32, u32),
    time: f32,
    shift: Vec2,
}

struct Photo<'a> {
    actors: &'a [f32],
    effects: &'a [f32],
    wake_rotation: Quat,
}

struct Scenery {
    pipeline: RenderPipeline,
    bindings: [BindGroup; 2],
    instances: Buffer,
    patches: Vec<Grove>,
    density: fn(f32) -> f32,
}

struct Shoreline {
    scatter: rocks::shore::Shore,
    pipeline: RenderPipeline,
    bindings: [BindGroup; 2],
    contact: RenderPipeline,
    light: BindGroup,
    instances: Buffer,
}

impl Shoreline {
    fn draw(
        &mut self,
        pass: &mut RenderPass,
        device: &Device,
        queue: &Queue,
        volume: usize,
        outlines: &Outlines,
    ) {
        let count = self.scatter.levels.iter().map(Vec::len).sum::<usize>();
        if count == 0 {
            return;
        }
        let stride = size_of::<rocks::shore::Stone>() as u64;
        let bytes = count as u64 * stride;
        if bytes > self.instances.size() {
            self.instances = device.create_buffer(&BufferDescriptor {
                label: Some("Shoreline stones"),
                size: bytes.next_power_of_two(),
                usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        let mut first = 0;
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bindings[volume], &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        for (stones, indices) in self.scatter.levels.iter().zip(&outlines.shore) {
            if stones.is_empty() {
                continue;
            }
            queue.write_buffer(
                &self.instances,
                first as u64 * stride,
                bytemuck::cast_slice(stones),
            );
            let end = first + stones.len() as u32;
            pass.draw_indexed(indices.clone(), 0, first..end);
            first = end;
        }
        pass.set_pipeline(&self.contact);
        pass.set_bind_group(0, &self.light, &[]);
        pass.draw_indexed(0..6, 0, 0..first);
    }
}

struct Outlines {
    indices: Buffer,
    levels: [[std::ops::Range<u32>; 3]; 2],
    shore: [std::ops::Range<u32>; 4],
}

impl Outlines {
    fn new(device: &Device) -> Self {
        let mut indices = Vec::new();
        for i in [0u16, 4, 8] {
            indices.extend([i, i + 2, i + 1, i + 1, i + 2, i + 3]);
        }
        let trees = [0..18, 0..12, 0..6];
        let mut shell = |size: u16, rows, sides| {
            let first = indices.len() as u32;
            for ring in (0..size).step_by(rows) {
                for side in (0..size).step_by(sides) {
                    let a = ring * size + side;
                    let b = ring * size + (side + sides as u16) % size;
                    let step = size * rows as u16;
                    indices.extend([a, a + step, b, b, a + step, b + step]);
                }
            }
            first..indices.len() as u32
        };
        let rocks = [shell(8, 1, 1), shell(8, 2, 2), shell(8, 4, 2)];
        let shore = [
            shell(32, 2, 1),
            shell(32, 2, 2),
            shell(32, 4, 4),
            shell(32, 8, 4),
        ];
        Self {
            indices: device.create_buffer_init(&util::BufferInitDescriptor {
                label: Some("Scenery LODs"),
                contents: bytemuck::cast_slice(&indices),
                usage: BufferUsages::INDEX,
            }),
            levels: [trees, rocks],
            shore,
        }
    }
}

fn map_texture(
    device: &Device,
    queue: &Queue,
    bytes: &[u8],
    (width, height): (u32, u32),
    layers: u32,
    levels: u32,
    format: TextureFormat,
) -> TextureView {
    device
        .create_texture_with_data(
            queue,
            &TextureDescriptor {
                label: None,
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: layers,
                },
                mip_level_count: levels,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            TextureDataOrder::LayerMajor,
            bytes,
        )
        .create_view(&Default::default())
}

#[wasm_bindgen]
pub struct Engine {
    canvas: web_sys::HtmlCanvasElement,
    sdr_format: TextureFormat,
    hdr_requested: bool,
    module: ShaderModule,
    surface: Surface<'static>,
    device: Device,
    queue: Queue,
    config: SurfaceConfiguration,
    color: TextureView,
    depth: TextureView,
    history: History,
    optics: Optics,
    timer: Option<Timer>,
    rendered: (u32, u32),
    detail_pixels: f32,
    sweep: usize,
    high_refresh: bool,
    waves: ComputePipeline,
    wave_time: Option<f32>,
    ripples: Water,
    water_grid: RenderPipeline,
    water_bindings: [[BindGroup; 2]; 2],
    weather: Weather,
    cloud_width: u32,
    previous_cloud_width: u32,
    reflection_steps: u32,
    epic: bool,
    probe_interval: f32,
    sky: RenderPipeline,
    mountains: RenderPipeline,
    mountain_bindings: [BindGroup; 2],
    mountain_grid: Buffer,
    mountain_patches: Vec<crate::visibility::GridPatch>,
    solid: RenderPipeline,
    reflection: RenderPipeline,
    mirror_sky: RenderPipeline,
    mirror_jet: RenderPipeline,
    mirror_bindings: [[BindGroup; 2]; 2],
    reflections: Reflections,
    shadow: RenderPipeline,
    occlusion: TextureView,
    exhaust: RenderPipeline,
    vapor: RenderPipeline,
    lightning: RenderPipeline,
    burst: [(RenderPipeline, BindGroup); 2],
    fire: [(RenderPipeline, BindGroup); 2],
    bindings: [[BindGroup; 8]; 2],
    detail: Option<Texture>,
    detail_bindings: Option<[[BindGroup; 8]; 2]>,
    detail_layers: u32,
    scenery: [Scenery; 2],
    shore: Shoreline,
    grass: RenderPipeline,
    grass_bindings: [BindGroup; 2],
    outlines: Outlines,
    mirror_depth: TextureView,
    reflected: Buffer,
    terrain: Terrain,
    scatterers: crate::acoustics::Objects,
    uniform: Buffer,
    mesh: Mesh,
    rig: Rig,
    track: Track,
    wheels: [f32; 7],
    deck_part: f32,
    pendant: [f32; 4],
    crash: Option<Crash>,
    weapons: Weapons,
    airshow: Option<weapons::Airshow>,
    show_ticks: f64,
    wake: Wake,
    spray: Spray,
    runoff: Runoff,
    water_tracks: Buffer,
    lens: Lens,
    storm: Storm,
    daylight: Daylight,
    shades: Shades,
    relief: Texture,
    ship_shadow: RenderPipeline,
    ship_bindings: BindGroup,
    ship_depth: TextureView,
    /// Light direction in the current carrier shadow.
    ship_light: Vec3,
    /// Redo every shadow at once in the next frame.
    relight: bool,
    view_mode: u32,
    particles: Vec<Billboard>,
    instances: Buffer,
    engine: [f32; 4],
    sound_speed: f32,
    engines: [propagation::History; weapons::BANDITS + 1],
    flyby_eye: Option<Vec3>,
    heat: Heat,
    wind: Vec2,
    time: f32,
    next_probe: f32,
    mirror_frame: Option<MirrorFrame>,
}
fn attachment(
    device: &Device,
    c: &SurfaceConfiguration,
    format: TextureFormat,
    sample_count: u32,
) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d {
                width: c.width,
                height: c.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT
                | if sample_count == 1 {
                    TextureUsages::TEXTURE_BINDING
                } else {
                    TextureUsages::empty()
                },
            view_formats: &[],
        })
        .create_view(&Default::default())
}
#[wasm_bindgen(module = "/src/display.js")]
extern "C" {
    #[wasm_bindgen(js_name = extendRange)]
    fn extend_range(canvas: &web_sys::HtmlCanvasElement) -> bool;
}

fn configure_display(
    surface: &Surface<'_>,
    device: &Device,
    canvas: &web_sys::HtmlCanvasElement,
    config: &mut SurfaceConfiguration,
    sdr_format: TextureFormat,
    hdr: bool,
) {
    if hdr {
        config.format = HDR;
        surface.configure(device, config);
        if extend_range(canvas) {
            return;
        }
    }
    config.format = sdr_format;
    surface.configure(device, config);
}

#[wasm_bindgen]
pub async fn start(
    canvas: web_sys::HtmlCanvasElement,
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
    let instance = Instance::default();
    let surface = instance
        .create_surface(SurfaceTarget::Canvas(canvas.clone()))
        .map_err(|e| e.to_string())?;
    let adapter = instance
        .request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        })
        .await
        .ok_or("WebGPU adapter unavailable")?;
    let (device, queue) = adapter
        .request_device(
            &DeviceDescriptor {
                required_features: adapter.features()
                    & (Features::TIMESTAMP_QUERY | Features::TEXTURE_COMPRESSION_BC),
                ..Default::default()
            },
            None,
        )
        .await
        .map_err(|e| e.to_string())?;
    let mut config = surface
        .get_default_config(&adapter, canvas.width(), canvas.height())
        .ok_or("Unsupported display")?;
    let sdr_format = config.format.remove_srgb_suffix();
    configure_display(&surface, &device, &canvas, &mut config, sdr_format, hdr);
    let seed = if reference.is_some() {
        Vec2::splat(0.312)
    } else {
        Vec2::new(js_sys::Math::random() as f32, js_sys::Math::random() as f32)
    };
    let (terrain, coast) = Terrain::with_elevation(
        seed * crate::world::PERIOD,
        reference.as_deref().unwrap_or_default(),
    );
    let daylight = Daylight::default();
    let mut track = Track::default();
    track.sea = Sea::new(0., Vec2::ZERO);
    track.sea.set_coast(&coast);
    let shades = Shades::new(&terrain, coast, daylight.key);
    let relief_map = device.create_texture_with_data(
        &queue,
        &TextureDescriptor {
            label: Some("Coast and hill shadows"),
            size: Extent3d {
                width: SIZE as u32,
                height: SIZE as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        },
        TextureDataOrder::LayerMajor,
        bytemuck::cast_slice(&shades.texels),
    );
    let relief = relief_map.create_view(&Default::default());
    let habitat = map_texture(
        &device,
        &queue,
        bytemuck::cast_slice(&ecology::habitat_map(&terrain)),
        (SIZE as u32, SIZE as u32),
        1,
        1,
        TextureFormat::Rgba8Unorm,
    );
    let maps = map_texture(
        &device,
        &queue,
        materials,
        (1024, 1024),
        22,
        11,
        TextureFormat::Rgba8Unorm,
    );
    let pbr = |bytes, width, height: u32| {
        map_texture(
            &device,
            &queue,
            bytes,
            (width, height),
            3,
            height.ilog2() + 1,
            TextureFormat::Rgba8Unorm,
        )
    };
    let skin = pbr(jet_materials, 2048, 2048);
    let markings = map_texture(
        &device,
        &queue,
        deck_paint,
        (4096, 1024),
        1,
        11,
        TextureFormat::Rgba8UnormSrgb,
    );
    let deck = map_texture(
        &device,
        &queue,
        deck_materials,
        (4096, 1024),
        2,
        11,
        TextureFormat::Rgba8Unorm,
    );
    let hull = pbr(hull_materials, 2048, 512);
    let equipment = pbr(fittings, 1024, 1024);
    let mut offscreen = config.clone();
    (offscreen.width, offscreen.height) = MIRROR_SIZE;
    let mirror_depth = attachment(&device, &offscreen, TextureFormat::Depth24Plus, 1);
    (offscreen.width, offscreen.height) = (1024, 1024);
    let occlusion = attachment(&device, &offscreen, TextureFormat::Depth24Plus, 1);
    (offscreen.width, offscreen.height) = (2048, 1024);
    let ship_depth = attachment(&device, &offscreen, TextureFormat::Depth24Plus, 1);
    let compare = device.create_sampler(&SamplerDescriptor {
        compare: Some(CompareFunction::LessEqual),
        min_filter: FilterMode::Linear,
        mag_filter: FilterMode::Linear,
        ..Default::default()
    });
    let depth = attachment(&device, &config, TextureFormat::Depth24Plus, SAMPLES);
    let color = attachment(&device, &config, HDR, SAMPLES);
    let make_uniform = || {
        device.create_buffer(&BufferDescriptor {
            label: None,
            size: (UNIFORMS * size_of::<f32>()) as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    };
    let uniform = make_uniform();
    let reflected = make_uniform();
    let sampler = device.create_sampler(&SamplerDescriptor {
        address_mode_u: AddressMode::Repeat,
        address_mode_v: AddressMode::Repeat,
        address_mode_w: AddressMode::Repeat,
        mipmap_filter: FilterMode::Linear,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        anisotropy_clamp: 8,
        ..Default::default()
    });
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("Flight"),
        source: ShaderSource::Wgsl(
            concat!(
                include_str!("scene.wgsl"),
                "\n",
                include_str!("surf.wgsl"),
                "\n",
                include_str!("water.wgsl"),
                "\n",
                include_str!("carrier.wgsl"),
                "\n",
                include_str!("airfield.wgsl"),
                "\n",
                include_str!("weather.wgsl"),
                "\n",
                include_str!("cloud_noise.wgsl"),
                "\n",
                include_str!("storm.wgsl"),
                include_str!("lamps.wgsl"),
                "\n",
                include_str!("effects.wgsl"),
                "\n",
                include_str!("crash.wgsl"),
                "\n",
                include_str!("fire.wgsl"),
                "\n",
                include_str!("forest.wgsl"),
                "\n",
                include_str!("rocks.wgsl"),
                "\n",
                include_str!("reflections.wgsl"),
                "\n",
                include_str!("optics.wgsl"),
                "\n",
                include_str!("lens.wgsl")
            )
            .into(),
        ),
    });
    let storm = Storm::new(seed);
    let coverage = map_texture(
        &device,
        &queue,
        &storm.coverage,
        (storm::SIZE as u32, storm::SIZE as u32),
        1,
        1,
        TextureFormat::Rg8Unorm,
    );
    let elevation = map_texture(
        &device,
        &queue,
        bytemuck::cast_slice(&terrain.elevation_map()),
        (SIZE as u32, SIZE as u32),
        1,
        1,
        TextureFormat::Rgba8Unorm,
    );
    let weather = Weather::new(
        &device, &queue, &module, &uniform, &sampler, &relief, &coverage, &elevation,
    );
    let precipitation = BindGroupEntry {
        binding: 40,
        resource: BindingResource::TextureView(&coverage),
    };
    let ripples = Water::new(&device, &module, &sampler, &relief);
    let optics = Optics::new(&device, &config, &module, &uniform, &weather.sunlight);
    let waves = device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("waves"),
        compilation_options: Default::default(),
        cache: None,
    });
    let layout = VertexBufferLayout {
        array_stride: size_of::<Vertex>() as u64,
        step_mode: VertexStepMode::Vertex,
        attributes: &vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Unorm8x4,3=>Unorm16x2,4=>Snorm8x4,5=>Uint8x4],
    };
    let pipeline = |vs, fs: Option<&str>, buffers, write, mirror_pass, blend| {
        let targets = [
            Some(ColorTargetState {
                format: HDR,
                blend,
                write_mask: ColorWrites::ALL,
            }),
            Some(ColorTargetState {
                format: TextureFormat::R16Float,
                blend: None,
                write_mask: if blend.is_some() {
                    ColorWrites::empty()
                } else {
                    ColorWrites::ALL
                },
            }),
        ];
        let outputs = if mirror_pass { 1 } else { 2 };
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(vs),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some(vs),
                buffers,
                compilation_options: Default::default(),
            },
            fragment: fs.map(|entry| FragmentState {
                module: &module,
                entry_point: Some(entry),
                targets: &targets[..outputs],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            multisample: MultisampleState {
                count: if fs.is_none() || mirror_pass {
                    1
                } else {
                    SAMPLES
                },
                ..Default::default()
            },
            multiview: None,
            cache: None,
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth24Plus,
                depth_write_enabled: write,
                depth_compare: CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
        })
    };
    let sky = pipeline("screen", Some("atmosphere"), &[], false, false, None);
    let mountains = pipeline(
        "mountain_grid",
        Some("mountain_surface"),
        &[],
        true,
        false,
        None,
    );
    let mut mountain_indices = crate::visibility::mountain_mesh();
    let mountain_patches = crate::visibility::grid_patches(
        &mut mountain_indices,
        497,
        |cell| (cell - 248.) * 128.,
        (-640., 4096.),
    );
    let mountain_grid = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Distant terrain"),
        contents: bytemuck::cast_slice(&mountain_indices),
        usage: BufferUsages::INDEX,
    });
    let water_grid = pipeline("water_grid", Some("water_fragment"), &[], true, false, None);
    let geometry = [layout];
    let solid = pipeline("geometry", Some("surface"), &geometry, true, false, None);
    let reflection = pipeline("geometry", Some("reflection"), &geometry, true, true, None);
    let mirror_sky = pipeline("screen", Some("reflection_sky"), &[], false, true, None);
    let shadow = pipeline("cast_shadow", None, &geometry, true, false, None);
    let ship_shadow = pipeline("cast_carrier", None, &geometry, true, false, None);
    let add = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    };
    let exhaust = pipeline(
        "jet_bounds",
        Some("plume"),
        &[],
        false,
        false,
        Some(BlendState {
            color: add,
            alpha: add,
        }),
    );
    let lightning = pipeline(
        "bolt_bounds",
        Some("bolt"),
        &[],
        false,
        false,
        Some(BlendState {
            color: add,
            alpha: add,
        }),
    );
    let preserve = BlendComponent {
        src_factor: BlendFactor::Zero,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    };
    let mirror_jet = pipeline(
        "jet_bounds",
        Some("plume"),
        &[],
        false,
        true,
        Some(BlendState {
            color: add,
            alpha: preserve,
        }),
    );
    let instances = device.create_buffer(&BufferDescriptor {
        label: Some("Flight particles"),
        size: ((MAX_PARTICLES + MAX_SPRAY + weapons::MAX_EFFECTS + weapons::STAGED_EFFECTS)
            * size_of::<Billboard>()) as u64,
        usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let billboards = [VertexBufferLayout {
        array_stride: size_of::<Billboard>() as u64,
        step_mode: VertexStepMode::Instance,
        attributes: &vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4],
    }];
    let alpha_blend = Some(BlendState {
        color: BlendState::ALPHA_BLENDING.color,
        alpha: preserve,
    });
    let vapor = pipeline(
        "billboard",
        Some("condensate"),
        &billboards,
        false,
        false,
        alpha_blend,
    );
    let bind = |layout, entries: &[BindGroupEntry]| {
        device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries,
        })
    };
    let u = BindGroupEntry {
        binding: 0,
        resource: uniform.as_entire_binding(),
    };
    let sample = BindGroupEntry {
        binding: 3,
        resource: BindingResource::Sampler(&sampler),
    };
    let textures = BindGroupEntry {
        binding: 5,
        resource: BindingResource::TextureView(&maps),
    };
    let water_tracks = device.create_buffer(&BufferDescriptor {
        label: Some("Airframe runoff"),
        size: runoff::BUFFER_SIZE as u64,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let tracks = BindGroupEntry {
        binding: 41,
        resource: water_tracks.as_entire_binding(),
    };
    let sites = device.create_buffer_init(&util::BufferInitDescriptor {
        label: Some("Carrier landing points"),
        contents: bytemuck::cast_slice(
            &carrier::FLEET
                .iter()
                .map(|ship| ship.position().extend(0.).extend(0.).to_array())
                .chain([[
                    carrier::shuttle().y,
                    carrier::NOSE_WHEEL,
                    carrier::HOOK,
                    carrier::WIRE_SPACING,
                ]])
                .collect::<Vec<_>>(),
        ),
        usage: BufferUsages::UNIFORM,
    });
    let locations = BindGroupEntry {
        binding: 32,
        resource: sites.as_entire_binding(),
    };
    let ship_textures = [
        (&ship_depth, 33),
        (&deck, 34),
        (&hull, 35),
        (&equipment, 36),
        (&markings, 42),
    ]
    .map(|(view, binding)| BindGroupEntry {
        binding,
        resource: BindingResource::TextureView(view),
    });
    let sunlight = BindGroupEntry {
        binding: 10,
        resource: BindingResource::TextureView(&weather.sunlight),
    };
    let relief = BindGroupEntry {
        binding: 6,
        resource: BindingResource::TextureView(&relief),
    };
    let scattering = [0, 1].map(|i| BindGroupEntry {
        binding: 12,
        resource: BindingResource::TextureView(&weather.scattering[i]),
    });
    let field = BindGroupEntry {
        binding: 8,
        resource: BindingResource::TextureView(&weather.field),
    };
    let shadow_map = BindGroupEntry {
        binding: 13,
        resource: BindingResource::TextureView(&occlusion),
    };
    let comparison = BindGroupEntry {
        binding: 14,
        resource: BindingResource::Sampler(&compare),
    };
    let reflected_view = BindGroupEntry {
        binding: 0,
        resource: reflected.as_entire_binding(),
    };
    let burst = [false, true].map(|mirror| {
        let program = pipeline(
            "fragment_bounds",
            Some("burst"),
            &billboards,
            false,
            mirror,
            alpha_blend,
        );
        let view = if mirror { &reflected_view } else { &u };
        let group = bind(
            program.get_bind_group_layout(0),
            &[
                view.clone(),
                sample.clone(),
                field.clone(),
                textures.clone(),
                relief.clone(),
            ],
        );
        (program, group)
    });
    let fire = [false, true].map(|mirror| {
        let program = pipeline(
            "fire_bounds",
            Some("combustion"),
            &[],
            false,
            mirror,
            alpha_blend,
        );
        let view = if mirror { &reflected_view } else { &u };
        let group = bind(
            program.get_bind_group_layout(0),
            &[
                view.clone(),
                sample.clone(),
                field.clone(),
                textures.clone(),
            ],
        );
        (program, group)
    });
    let habitat = BindGroupEntry {
        binding: 37,
        resource: BindingResource::TextureView(&habitat),
    };
    let heights = BindGroupEntry {
        binding: 20,
        resource: BindingResource::TextureView(&elevation),
    };
    let mountain_bindings = scattering.each_ref().map(|air| {
        bind(
            mountains.get_bind_group_layout(0),
            &[
                u.clone(),
                sample.clone(),
                textures.clone(),
                relief.clone(),
                heights.clone(),
                sunlight.clone(),
                air.clone(),
                habitat.clone(),
            ],
        )
    });
    let cloud_detail = BindGroupEntry {
        binding: 47,
        resource: BindingResource::TextureView(&weather.detail),
    };
    let reflections = Reflections::new(
        &device,
        &module,
        &[
            u.clone(),
            sample.clone(),
            relief.clone(),
            cloud_detail.clone(),
            sunlight.clone(),
            precipitation.clone(),
            habitat.clone(),
            heights.clone(),
        ],
        &[
            reflected_view.clone(),
            sample.clone(),
            cloud_detail,
            sunlight.clone(),
            heights.clone(),
        ],
    );
    let environment = BindGroupEntry {
        binding: 21,
        resource: BindingResource::TextureView(&reflections.probe.filtered),
    };
    let ocean = BindGroupEntry {
        binding: 2,
        resource: BindingResource::TextureView(&reflections.slopes.filtered),
    };
    let sea_mirror = BindGroupEntry {
        binding: 4,
        resource: BindingResource::TextureView(&reflections.mirror.filtered),
    };
    let clouds = BindGroupEntry {
        binding: 26,
        resource: BindingResource::TextureView(&reflections.clouds),
    };
    let mirror_bindings = scattering.each_ref().map(|scattering| {
        [
            bind(
                mirror_sky.get_bind_group_layout(0),
                &[reflected_view.clone(), sample.clone(), clouds.clone()],
            ),
            bind(
                mirror_jet.get_bind_group_layout(0),
                &[
                    reflected_view.clone(),
                    sample.clone(),
                    field.clone(),
                    scattering.clone(),
                ],
            ),
        ]
    });
    let sea_inputs = scattering.each_ref().map(|scattering| {
        [
            u.clone(),
            ocean.clone(),
            sample.clone(),
            sea_mirror.clone(),
            textures.clone(),
            relief.clone(),
            sunlight.clone(),
            scattering.clone(),
            shadow_map.clone(),
            comparison.clone(),
            locations.clone(),
            ship_textures[0].clone(),
            precipitation.clone(),
        ]
    });
    let water_bindings = sea_inputs.each_ref().map(|inputs| {
        ripples.state.each_ref().map(|state| {
            let mut entries = inputs.to_vec();
            entries.push(BindGroupEntry {
                binding: 28,
                resource: BindingResource::TextureView(state),
            });
            bind(water_grid.get_bind_group_layout(0), &entries)
        })
    });
    let trees = forest::plant(&terrain);
    let canopy = map_texture(
        &device,
        &queue,
        &forest::canopy_map(&trees.0, &terrain),
        (forest::CANOPY_SIZE, forest::CANOPY_SIZE),
        1,
        forest::CANOPY_SIZE.ilog2() + 1,
        TextureFormat::R8Unorm,
    );
    let cover = BindGroupEntry {
        binding: 43,
        resource: BindingResource::TextureView(&canopy),
    };
    let make_bindings = |skin: &TextureView| {
        [0, 1].map(|i| {
            let jet_textures = BindGroupEntry {
                binding: 24,
                resource: BindingResource::TextureView(skin),
            };
            let scattering = &scattering[i];
            [
                bind(
                    waves.get_bind_group_layout(0),
                    &[
                        u.clone(),
                        BindGroupEntry {
                            binding: 1,
                            resource: BindingResource::TextureView(&reflections.slopes.base),
                        },
                    ],
                ),
                bind(sky.get_bind_group_layout(0), &sea_inputs[i]),
                bind(
                    solid.get_bind_group_layout(0),
                    &[
                        u.clone(),
                        heights.clone(),
                        sample.clone(),
                        textures.clone(),
                        relief.clone(),
                        sunlight.clone(),
                        scattering.clone(),
                        shadow_map.clone(),
                        comparison.clone(),
                        environment.clone(),
                        jet_textures.clone(),
                        locations.clone(),
                        ship_textures[0].clone(),
                        ship_textures[1].clone(),
                        ship_textures[2].clone(),
                        ship_textures[3].clone(),
                        ship_textures[4].clone(),
                        habitat.clone(),
                        cover.clone(),
                        precipitation.clone(),
                        tracks.clone(),
                    ],
                ),
                bind(
                    reflection.get_bind_group_layout(0),
                    &[
                        reflected_view.clone(),
                        heights.clone(),
                        sample.clone(),
                        textures.clone(),
                        relief.clone(),
                        sunlight.clone(),
                        shadow_map.clone(),
                        comparison.clone(),
                        environment.clone(),
                        jet_textures.clone(),
                        locations.clone(),
                        ship_textures[0].clone(),
                        ship_textures[1].clone(),
                        ship_textures[2].clone(),
                        ship_textures[3].clone(),
                        ship_textures[4].clone(),
                        clouds.clone(),
                        habitat.clone(),
                        cover.clone(),
                        precipitation.clone(),
                        tracks.clone(),
                    ],
                ),
                bind(
                    shadow.get_bind_group_layout(0),
                    &[u.clone(), locations.clone()],
                ),
                bind(
                    exhaust.get_bind_group_layout(0),
                    &[u.clone(), sample.clone(), field.clone(), scattering.clone()],
                ),
                bind(
                    vapor.get_bind_group_layout(0),
                    &[
                        u.clone(),
                        sample.clone(),
                        relief.clone(),
                        field.clone(),
                        sunlight.clone(),
                        scattering.clone(),
                    ],
                ),
                bind(
                    lightning.get_bind_group_layout(0),
                    &[u.clone(), sample.clone(), scattering.clone()],
                ),
            ]
        })
    };
    let stand = [VertexBufferLayout {
        array_stride: size_of::<ecology::Instance>() as u64,
        step_mode: VertexStepMode::Instance,
        attributes: &vertex_attr_array![0=>Float32x4],
    }];
    let scenery_bindings = |pipeline: &RenderPipeline, extra: &[BindGroupEntry]| {
        scattering.each_ref().map(|scattering| {
            let mut entries = vec![
                u.clone(),
                sample.clone(),
                relief.clone(),
                sunlight.clone(),
                scattering.clone(),
            ];
            entries.extend_from_slice(extra);
            bind(pipeline.get_bind_group_layout(0), &entries)
        })
    };
    let make_scenery = |vs,
                        fs,
                        (roots, patches): (Vec<ecology::Instance>, Vec<Grove>),
                        density,
                        extra: &[BindGroupEntry]| {
        let pipeline = pipeline(vs, Some(fs), &stand, true, false, None);
        let bindings = scenery_bindings(&pipeline, extra);
        let instances = device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some(vs),
            contents: bytemuck::cast_slice(&roots),
            usage: BufferUsages::VERTEX,
        });
        Scenery {
            pipeline,
            bindings,
            instances,
            patches,
            density,
        }
    };
    let crowns = map_texture(
        &device,
        &queue,
        &canopy::atlas(),
        (canopy::SIZE, canopy::SIZE),
        canopy::VARIANTS,
        canopy::SIZE.ilog2() + 1,
        TextureFormat::Rgba8Unorm,
    );
    let foliage = BindGroupEntry {
        binding: 38,
        resource: BindingResource::TextureView(&crowns),
    };
    let grass = pipeline("grass", Some("blades"), &[], true, false, None);
    let bindings = make_bindings(&skin);
    let detail = device
        .features()
        .contains(Features::TEXTURE_COMPRESSION_BC)
        .then(|| {
            device.create_texture(&TextureDescriptor {
                label: Some("Kestrel, terrain and carrier detail"),
                size: Extent3d {
                    width: 8192,
                    height: 8192,
                    depth_or_array_layers: 5,
                },
                mip_level_count: 12,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Bc7RgbaUnorm,
                usage: TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        });
    let detail_bindings = detail
        .as_ref()
        .map(|t| make_bindings(&t.create_view(&Default::default())));
    let grass_bindings = scattering.each_ref().map(|volume| {
        bind(
            grass.get_bind_group_layout(0),
            &[
                u.clone(),
                sample.clone(),
                relief.clone(),
                sunlight.clone(),
                volume.clone(),
                textures.clone(),
                habitat.clone(),
                heights.clone(),
                cover.clone(),
                shadow_map.clone(),
                comparison.clone(),
            ],
        )
    });
    let rocks = rocks::scatter(&terrain);
    let scatterers = crate::acoustics::Objects::new(&trees.0, &rocks.0);
    let stone_layout = [VertexBufferLayout {
        array_stride: size_of::<rocks::shore::Stone>() as u64,
        step_mode: VertexStepMode::Instance,
        attributes: &vertex_attr_array![0=>Float32x4, 1=>Float32x2],
    }];
    let shore_pipeline = pipeline(
        "shore_rock",
        Some("rocks"),
        &stone_layout,
        true,
        false,
        None,
    );
    let contact = pipeline(
        "stone_footprint",
        Some("stone_contact"),
        &stone_layout,
        false,
        false,
        Some(BlendState {
            color: BlendState::ALPHA_BLENDING.color,
            alpha: BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
        }),
    );
    let rock_maps = [textures.clone(), shadow_map, comparison, precipitation];
    let shore = Shoreline {
        scatter: Default::default(),
        bindings: scenery_bindings(&shore_pipeline, &rock_maps),
        pipeline: shore_pipeline,
        light: bind(contact.get_bind_group_layout(0), &[u.clone()]),
        contact,
        instances: device.create_buffer(&BufferDescriptor {
            label: Some("Shoreline stones"),
            size: 65536,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }),
    };
    let scenery = [
        make_scenery(
            "tree",
            "foliage",
            trees,
            forest::density,
            &[habitat, foliage, textures.clone()],
        ),
        make_scenery("rock", "rocks", rocks, rocks::density, &rock_maps),
    ];
    let outlines = Outlines::new(&device);
    let (mesh, runoff) = Mesh::create(&device, &terrain);
    let ship_bindings = device.create_bind_group(&BindGroupDescriptor {
        label: Some("Carrier shadow"),
        layout: &ship_shadow.get_bind_group_layout(0),
        entries: &[BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        }],
    });
    let rendered = (config.width, config.height);
    Ok(Engine {
        daylight,
        shades,
        relief: relief_map,
        ship_shadow,
        ship_bindings,
        ship_depth,
        ship_light: Vec3::ZERO,
        relight: false,
        timer: Timer::new(&device),
        scenery,
        shore,
        grass,
        grass_bindings,
        outlines,
        rendered,
        detail_pixels: 0.,
        sweep: 0,
        high_refresh: false,
        canvas,
        sdr_format,
        hdr_requested: hdr,
        module,
        surface,
        device,
        queue,
        config,
        color,
        depth,
        history: History::default(),
        optics,
        waves,
        wave_time: None,
        ripples,
        water_grid,
        water_bindings,
        weather,
        cloud_width: weather::VIEW.0,
        previous_cloud_width: weather::VIEW.0,
        reflection_steps: 28,
        epic: false,
        probe_interval: 1. / 20.,
        sky,
        mountains,
        mountain_bindings,
        mountain_grid,
        mountain_patches,
        solid,
        reflection,
        reflections,
        mirror_bindings,
        mirror_sky,
        mirror_jet,
        shadow,
        occlusion,
        exhaust,
        vapor,
        lightning,
        burst,
        fire,
        bindings,
        detail,
        detail_bindings,
        detail_layers: 0,
        mirror_depth,
        reflected,
        terrain,
        scatterers,
        uniform,
        mesh,
        rig: Rig::default(),
        track,
        wheels: [0.; 7],
        deck_part: 0.,
        pendant: [0.; 4],
        crash: None,
        weapons: Weapons::default(),
        airshow: None,
        show_ticks: 0.,
        wake: Wake::default(),
        spray: Spray::default(),
        runoff,
        water_tracks,
        lens: Lens::default(),
        storm,
        view_mode: 0,
        particles: Vec::new(),
        instances,
        engine: [0.; 4],
        sound_speed: 340.,
        engines: Default::default(),
        flyby_eye: None,
        heat: Heat::default(),
        wind: Vec2::ZERO,
        time: 0.,
        next_probe: 0.,
        mirror_frame: None,
    })
}
#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(js_name = supportsDetail)]
    pub fn supports_detail(&self) -> bool {
        self.detail.is_some()
    }

    #[wasm_bindgen(js_name = uploadDetail)]
    pub fn upload_detail(
        &self,
        layer: u32,
        mip: u32,
        row: u32,
        bytes: &[u8],
    ) -> Result<(), JsValue> {
        let texture = self.detail.as_ref().ok_or("BC7 unavailable")?;
        if layer >= texture.depth_or_array_layers() || mip >= texture.mip_level_count() {
            return Err("Invalid detail layer".into());
        }
        let width = texture.width() >> mip;
        let height = bytes.len() as u32 / width;
        if row % 4 != 0
            || height % 4 != 0
            || height == 0
            || row > width
            || height > width - row
            || bytes.len() != (width * height) as usize
        {
            return Err("Invalid detail block".into());
        }
        self.queue.write_texture(
            TexelCopyTextureInfo {
                texture,
                mip_level: mip,
                origin: Origin3d {
                    x: 0,
                    y: row,
                    z: layer,
                },
                aspect: TextureAspect::All,
            },
            bytes,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            },
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        Ok(())
    }

    #[wasm_bindgen(js_name = activateDetail)]
    pub fn activate_detail(&mut self, layers: u32) {
        if let Some(groups) = self.detail_bindings.take() {
            self.bindings = groups;
        }
        self.detail_layers = layers;
    }

    #[wasm_bindgen(js_name = firstFrameReady)]
    pub fn first_frame_ready(&self) -> js_sys::Promise {
        let fence = self.device.create_buffer(&BufferDescriptor {
            label: Some("First frame"),
            size: 4,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.clear_buffer(&fence, 0, None);
        self.queue.submit([encoder.finish()]);
        js_sys::Promise::new(&mut |resolve, reject| {
            let buffer = fence.clone();
            fence.slice(..).map_async(MapMode::Read, move |result| {
                if result.is_ok() {
                    buffer.unmap();
                    let _ = resolve.call0(&JsValue::UNDEFINED);
                } else {
                    let _ = reject.call1(&JsValue::UNDEFINED, &"First frame failed".into());
                }
            });
        })
    }

    #[wasm_bindgen(js_name = setQuality)]
    pub fn set_quality(
        &mut self,
        cloud_width: u32,
        reflection_steps: u32,
        probe_hz: u32,
        raindrops: u32,
        epic: bool,
    ) {
        self.epic = epic;
        self.storm.raindrops = raindrops.min(40_000);
        self.cloud_width = cloud_width.clamp(16, weather::VIEW.0);
        self.reflection_steps = reflection_steps.min(64);
        self.probe_interval = 1. / probe_hz.max(1) as f32;
        self.next_probe = 0.;
        self.history = History::default();
    }

    pub fn resize(&mut self, width: u32, height: u32, hdr: bool) {
        if (width, height) == (self.config.width, self.config.height) && hdr == self.hdr_requested {
            return;
        }
        self.reconfigure(width, height, hdr);
    }

    fn reconfigure(&mut self, width: u32, height: u32, hdr: bool) {
        let previous = self.config.format;
        self.hdr_requested = hdr;
        self.config.width = width;
        self.config.height = height;
        self.rendered = (width, height);
        configure_display(
            &self.surface,
            &self.device,
            &self.canvas,
            &mut self.config,
            self.sdr_format,
            hdr,
        );
        self.depth = attachment(
            &self.device,
            &self.config,
            TextureFormat::Depth24Plus,
            SAMPLES,
        );
        self.color = attachment(&self.device, &self.config, HDR, SAMPLES);
        self.history = History::default();
        if previous == self.config.format {
            self.optics.resize(
                &self.device,
                &self.config,
                &self.uniform,
                &self.weather.sunlight,
            );
        } else {
            self.optics = Optics::new(
                &self.device,
                &self.config,
                &self.module,
                &self.uniform,
                &self.weather.sunlight,
            );
        }
    }
    /// Shade fewer pixels than the canvas holds. The temporal pass rebuilds the
    /// full image, so changing this allocates nothing and keeps the history.
    #[wasm_bindgen(js_name = setRenderScale)]
    pub fn set_render_scale(&mut self, scale: f32, high_refresh: bool) {
        self.high_refresh = high_refresh;
        let size = |pixels: u32| ((pixels as f32 * scale.clamp(0.25, 1.)).round() as u32).max(1);
        self.rendered = (size(self.config.width), size(self.config.height));
    }

    #[wasm_bindgen(js_name = gpuBusy)]
    pub fn gpu_busy(&self) -> bool {
        self.timer.as_ref().is_some_and(Timer::full)
    }

    /// GPU milliseconds for a recent frame, or zero without a new measurement.
    #[wasm_bindgen(js_name = gpuTime)]
    pub fn gpu_time(&self) -> f32 {
        self.timer.as_ref().map_or(0., Timer::take)
    }

    pub fn reset(&mut self, wind_east: f32, wind_north: f32) {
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
        self.history = History::default();
        self.ripples.field = Default::default();
        self.time = 0.;
        self.next_probe = 0.;
    }
    #[wasm_bindgen(js_name = stormCell)]
    pub fn storm_cell(&self) -> Vec<f32> {
        let position = self.track.pos.xz() + weapons::origin(&self.track).xz();
        let [east, north, radius, top] = self.storm.cell(position);
        let rain = self.storm.precipitation(position);
        vec![east, north, radius, top, rain.x, rain.y]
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
        self.storm.convection = convection;
        self.storm.peak_rain = peak_rain;
        self.storm.cell_share = cell_share;
        self.storm.steering = Vec2::new(drift_east, -drift_north);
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
        self.storm.set(cover, rain, wet, cut);
        self.wind = Vec2::new(wind_east, -wind_north);
        self.track.sea.set_wind(self.wind);
        if cut {
            self.runoff.clear();
            self.storm
                .soak(self.track.pos.y, self.rig.pose().airspeed, 0.);
            self.history = History::default();
            self.next_probe = 0.;
        }
    }

    /// Set the time of day, from 0 at sunrise through 0.5 at sunset. A cut
    /// redraws every shadow at once.
    #[wasm_bindgen(js_name = setTime)]
    pub fn set_time(&mut self, phase: f32, cut: bool) {
        let before = self.daylight.key;
        self.daylight = Daylight::at(phase);
        // The moon replaces the sun while neither is bright enough to notice.
        self.relight |=
            (cut && before != self.daylight.key) || before.dot(self.daylight.key) < 0.99;
        if cut {
            self.history = History::default();
            self.next_probe = 0.;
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
        let aspect = self.config.width as f32 / self.config.height as f32;
        self.scatterers
            .point(
                &self.camera(aspect, 1.),
                &self.terrain,
                weapons::origin(&self.track),
                Some(source),
            )
            .to_vec()
    }

    #[wasm_bindgen(js_name = setArmed)]
    pub fn set_armed(&mut self, armed: bool) {
        self.weapons.loadout(armed);
        self.history = History::default();
    }

    /// Turn a fresh flight into free roam, with or without the hostile fleet.
    #[wasm_bindgen(js_name = freeRoam)]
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

    #[wasm_bindgen(js_name = showcase)]
    pub fn showcase(&mut self, count: usize, dogfight: bool) {
        self.reset(self.wind.x, -self.wind.y);
        let show = weapons::Airshow::start(&mut self.weapons.combat, count, dogfight, 0);
        self.track.pos = show.eye;
        self.airshow = Some(show);
        self.view_mode = 8;
        self.advance_lens(0.);
    }

    #[wasm_bindgen(js_name = showcaseFrame)]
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
                self.history = History::default();
                self.spray = Spray::default();
                self.ripples.field = Default::default();
                self.next_probe = 0.;
            }
            self.advance_lens(DT);
            let mut jets = weapons::Airshow::jets(&self.weapons.combat);
            let (pos, velocity) = jets.next().unwrap();
            let clearance = self.spray.over_water(pos, &self.track, &self.terrain);
            let pressure = self
                .ripples
                .field
                .flyby(DT, clearance, velocity, 90000., &self.terrain);
            if pressure > 0. {
                self.spray.flyby(pos, velocity, pressure);
                for (pos, velocity) in jets {
                    let clearance = self.spray.over_water(pos, &self.track, &self.terrain);
                    let pressure =
                        crate::water::pressure(clearance, velocity, 90000., &self.terrain);
                    self.spray.flyby(pos, velocity, pressure);
                }
            }
        }
        let aspect = self.config.width as f32 / self.config.height as f32;
        let fraction = self.show_ticks as f32;
        let camera = self.camera(aspect, fraction);
        let cues = self.camera_frame(&camera, aspect, audio, [None; 3], 0);
        self.draw(camera, &[0.; 6], fraction, None);
        cues
    }

    #[wasm_bindgen(js_name = nextStation)]
    pub fn next_station(&self) -> usize {
        self.weapons.next_station()
    }

    pub fn damage(&self) -> u32 {
        self.weapons.combat.damage.packed()
    }
    pub fn integrity(&self) -> f32 {
        self.weapons.combat.health
    }

    pub fn trigger(&mut self, down: bool) {
        self.weapons.combat.trigger = down && self.weapons.armed && self.crash.is_none();
    }

    #[wasm_bindgen(js_name = mouseAim)]
    pub fn mouse_aim(&mut self, x: f32, y: f32, relative: bool) -> Vec<f32> {
        let aspect = self.config.width as f32 / self.config.height as f32;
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

    #[wasm_bindgen(js_name = setAim)]
    pub fn set_aim(&mut self, heading: f32, pitch: f32) {
        self.weapons.combat.sight = Some(orientation(heading, pitch, 0.) * Vec3::NEG_Z);
    }

    #[wasm_bindgen(js_name = releaseAim)]
    pub fn release_aim(&mut self) {
        self.weapons.combat.sight = None;
    }

    #[wasm_bindgen(js_name = toggleLock)]
    pub fn toggle_lock(&mut self) {
        if self.crash.is_none() {
            self.weapons.toggle_lock();
        }
    }

    #[wasm_bindgen(js_name = nextSection)]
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
        self.history = History::default();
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
                self.ripples.field.impact(point, velocity);
            },
        );
    }

    #[wasm_bindgen(js_name = startAirfield)]
    pub fn start_airfield(&mut self, approach: bool) -> f32 {
        self.track.restart(Track::at_airfield(approach));
        crate::terrain::FIELD_HEIGHT
    }
    #[wasm_bindgen(js_name = startCarrier)]
    pub fn start_carrier(&mut self, north: bool, approach: bool) -> f32 {
        self.track.restart(Track::at_carrier(north, approach));
        carrier::DECK
    }
    #[wasm_bindgen(js_name = caughtWire)]
    pub fn caught_wire(&self) -> u8 {
        self.track.wire
    }
    #[wasm_bindgen(js_name = nearNorthDeck)]
    pub fn near_north_deck(&self) -> bool {
        carrier::nearest(self.track.pos.xz()) == 1
    }
    #[wasm_bindgen(js_name = carrierFix)]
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
    #[wasm_bindgen(js_name = carrierImpact)]
    pub fn carrier_impact(&self) -> bool {
        self.track.contact.is_some_and(|p| {
            carrier::ship_at(p.xz(), self.track.sector, self.terrain.hostiles).is_some()
        })
    }
    #[wasm_bindgen(js_name = ridgeWind)]
    pub fn ridge_wind(&self, east: f32, north: f32) -> f32 {
        let pos = self.track.pos;
        self.terrain
            .ridge_wind(pos.xz(), pos.y, Vec2::new(east, -north))
    }

    #[wasm_bindgen(js_name = groundAlert)]
    pub fn ground_alert(&self) -> u8 {
        self.track
            .ground_alert(self.rig.pose().velocity, &self.terrain) as u8
    }

    #[wasm_bindgen(js_name = trafficAlert)]
    pub fn traffic_alert(&self) -> Option<f32> {
        self.weapons.combat.traffic_alert()
    }

    #[wasm_bindgen(js_name = groundHeight)]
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
                self.ripples.field.impact(origin.xz(), velocity);
            }
            self.spray.strike(origin, velocity, crash.water());
            self.crash = Some(crash);
            self.advance_lens(0.);
            self.engine = [0.; 4];
            self.history = History::default();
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
            let (pressure, jets) = self.ripples.field.powered_flyby(
                dt as f32,
                clearance,
                aircraft,
                pose[8],
                &self.terrain,
            );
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

    #[wasm_bindgen(js_name = fatalImpact)]
    pub fn fatal_impact(&self) -> bool {
        self.crash.as_ref().is_some_and(Crash::fatal)
    }

    #[wasm_bindgen(js_name = waterImpact)]
    pub fn water_impact(&self) -> bool {
        self.crash.as_ref().is_some_and(Crash::water)
    }

    #[wasm_bindgen(js_name = advanceCrash)]
    pub fn advance_crash(&mut self, dt: f32) -> f32 {
        if let Some(crash) = &mut self.crash {
            self.time += dt;
            self.track.sea.time = self.time;
            self.heat.shut_down(dt);
            let age = crash.advance(dt, &self.terrain);
            self.ripples.field.wreck(age, crash);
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
        if let Some(show) = &self.airshow {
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
        if camera.eye.y < 16. {
            let p = camera.eye.xz();
            let sector = self.track.sector;
            let ground = self.terrain.surface_in(p, sector);
            if let Some(water) = self.track.sea.water_above(p, &self.terrain, sector, ground) {
                camera.eye.y = camera.eye.y.max(water.level + 0.65);
            }
        }
        camera
    }

    fn advance_lens(&mut self, dt: f32) {
        let aspect = self.config.width as f32 / self.config.height as f32;
        let camera = self.camera(aspect, 1.);
        let wind = Vec3::new(self.wind.x, 0., self.wind.y);
        let eye = camera.eye;
        self.lens.advance(dt, camera, aspect, wind);
        self.storm.advance(dt, self.wind);
        self.storm.evolve(dt);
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
            self.spray.advance(dt, wind, &self.terrain, &mut self.lens);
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
                        + 4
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
        let mut actors = self.weapons.combat.engines();
        for (i, history) in self.engines.iter_mut().enumerate() {
            let jet = if i == 0 { player } else { actors.next() };
            cues.extend(history.render(
                &air,
                jet,
                &self.scatterers,
                camera,
                &self.terrain,
                i != 0 || near < 1.,
            ));
        }
        cues.extend([air.speed, air.listener.length(), air.eye.y, near]);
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
        let aspect = self.config.width as f32 / self.config.height as f32;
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

    #[wasm_bindgen(js_name = photoView)]
    pub fn photo_view(&self, fraction: f32) -> Vec<f32> {
        let aspect = self.config.width as f32 / self.config.height as f32;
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

    #[wasm_bindgen(js_name = photoFloor)]
    pub fn photo_floor(&self, fraction: f32, x: f32, z: f32) -> f32 {
        let pos = self.rig.position(self.track.pos, fraction);
        self.track
            .sea
            .height(pos.xz() + Vec2::new(x, z), &self.terrain, self.track.sector)
            - pos.y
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
        let aspect = self.config.width as f32 / self.config.height as f32;
        let mut view = self.camera(aspect, fraction);
        view.eye = view.position + Vec3::from_slice(lens);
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
        };
        view.position += Vec3::from_slice(player);
        view.body = body;
        self.draw(view, surfaces, fraction, Some(photo))
    }
}

impl Engine {
    fn draw(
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
        let aspect = self.config.width as f32 / self.config.height as f32;
        let mut data = [0_f32; UNIFORMS];
        self.track.sea.uniforms(&mut data[SWELL..]);
        if let Some(shot) = &photo {
            data[GRADING..GRADING + 9].copy_from_slice(shot.effects);
        }
        let scale = self.rendered.1 as f32 / self.config.height as f32;
        data[GRADING + 9] = self.epic as u8 as f32;
        data[GRADING + 11] = self.detail_layers as f32;
        data[98] = (self.reflection_steps as f32 * scale).ceil();
        data[99] = self.track.gear;
        data[WHEELS..WHEELS + 7].copy_from_slice(&self.wheels);
        data[WHEELS + 7] = self.deck_part;
        data[WHEELS + 8] = crate::terrain::FIELD_X;
        data[WHEELS + 9] = crate::terrain::RUNWAY_END;
        self.sweep = (self.sweep + 1) % 8;
        let stride = if photo.is_none() && (!self.epic || (self.high_refresh && scale < 0.8)) {
            4
        } else {
            2
        };
        let (x, y) = [
            (0, 0),
            (3, 1),
            (1, 0),
            (2, 1),
            (2, 0),
            (1, 1),
            (3, 0),
            (0, 1),
        ][self.sweep];
        data[WHEELS + 10] = (x % stride) as f32;
        data[WHEELS + 11] = y as f32;
        data[GRADING + 10] = stride as f32;
        let volume = self.sweep & 1;
        let (width, height) = (self.rendered.0 as f32, self.rendered.1 as f32);
        if let Some(crash) = &self.crash {
            crash.uniforms(&mut data[100..WHEELS]);
            crash.scar_uniforms(&mut data[SCARS..SWELL]);
        } else {
            self.weapons.combat.wing_transforms(&mut data[108..156]);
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
        let Ok(frame) = self.surface.get_current_texture() else {
            self.reconfigure(self.config.width, self.config.height, self.hdr_requested);
            return false;
        };
        let projection = Mat4::perspective_rh(2. * f32::atan(tan), aspect, 0.5, 48000.)
            * Mat4::look_to_rh(Vec3::ZERO, look, up);
        let offset = self.history.advance(
            Frame {
                mode: if view == 6 {
                    view + self.weapons.fired() as u32
                } else {
                    view
                },
                time: self.time,
                eye,
                projection,
                aircraft: Mat4::from_rotation_translation(rotation, pos - eye),
            },
            &mut data[60..],
        );
        let cloud_scale = if data[92] == 0. && photo.is_none() && self.time > 0. {
            scale * 0.56
        } else {
            scale
        };
        let blocks = ((self.cloud_width as f32 * cloud_scale / 16.).round() as u32).max(1);
        let clouds = (blocks * 16, blocks * 9);
        data[96] = clouds.0 as f32;
        data[97] = clouds.1 as f32;
        let shift = offset * Vec2::new(2. / width, -2. / height);
        data[93..95].copy_from_slice(&shift.to_array());
        data[95] = MIRROR_SCALE;
        let vp =
            Mat4::from_translation(-shift.extend(0.)) * projection * Mat4::from_translation(-eye);
        let model = Mat4::from_rotation_translation(rotation, pos);
        let main = Frustum::new(vp);
        let ray = look + tan * (right * aspect * shift.x + up * shift.y);
        let lowest = ray.y - tan * (right.y.abs() * aspect + up.y.abs());
        let water = eye.y < 16. || main.sees_water(eye, lowest);
        let patch = self.ripples.field.placement(eye.xz(), &main);
        if water {
            data[WHEELS + 12..WHEELS + 16].copy_from_slice(&patch);
        }
        let focal_pixels = height / (2. * tan);
        if data[92] == 0. {
            self.detail_pixels = focal_pixels;
        } else {
            self.detail_pixels += (focal_pixels - self.detail_pixels).clamp(-9., 9.);
        }
        let scenery_scale = if self.epic {
            (self.detail_pixels / 840.).clamp(0.72, 1.32)
        } else {
            (self.detail_pixels / 1000.).clamp(0.55, 1.)
        };
        let area = if water && self.reflection_steps > 0 {
            let mirror_pixels = if photo.is_some() || self.epic {
                focal_pixels
            } else {
                let height = ((eye.y - 12.) / 100.).clamp(0., 1.);
                focal_pixels.min(910.) * (1. - 0.3 * height)
            };
            mirror_extent(eye.y, lowest, mirror_pixels)
        } else {
            (0, 0)
        };
        let mirror = area.0 > 0;
        data[WHEELS + 20..WHEELS + 24].copy_from_slice(&self.pendant);
        let region = origin.xz();
        data[WHEELS + 24..WHEELS + 26].copy_from_slice(&region.to_array());
        data[WHEELS + 27] = self.damage() as f32;
        data[WHEELS + 26] = self.weapons.tracked() as f32;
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
        let hostile = self
            .weapons
            .hostile_models(&mut data[HOSTILE..CATAPULT], origin, fraction);
        let relight = std::mem::take(&mut self.relight);
        let reuse = mirror
            && self.high_refresh
            && photo.is_none()
            && !relight
            && data[92] != 0.
            && self.mirror_frame.as_ref().is_some_and(|old| {
                old.area == area
                    && (0.0..1. / 60.).contains(&(self.time - old.time))
                    && old.eye.distance_squared(eye) < 0.02_f32.powi(2)
                    && old.projection.abs_diff_eq(projection, 0.0002)
            });
        if !reuse {
            self.mirror_frame = mirror.then_some(MirrorFrame {
                eye,
                projection,
                area,
                time: self.time,
                shift,
            });
        }
        let redraw_mirror = mirror && !reuse;
        if let Some(last) = &self.mirror_frame {
            data[SHIP_LIGHT + 3] = last.shift.x;
            data[SHIP_LIGHT + 7] = last.shift.y;
        }
        if relight {
            self.storm.redraw();
        }
        self.daylight
            .atmosphere(eye.y, &mut data[DAYLIGHT..GRADING]);
        let redraw_ship = relight
            || self.ship_light.distance_squared(self.daylight.key) > 0.00025_f32.powi(2)
            || (photo.is_some() && self.ship_light != self.daylight.key);
        if redraw_ship {
            self.ship_light = self.daylight.key;
        }
        let x = self.ship_light.cross(Vec3::Y).normalize();
        let y = x.cross(self.ship_light);
        let reach = Vec3::new(62., 25., 190.);
        for (row, axis) in data[SHIP_LIGHT..].chunks_exact_mut(4).zip([
            x / x.abs().dot(reach),
            y / y.abs().dot(reach),
            self.ship_light / 420.,
        ]) {
            row[..3].copy_from_slice(&axis.to_array());
        }
        let lines = self
            .shades
            .follow(&self.terrain, self.daylight.key, relight);
        if !lines.is_empty() {
            let mut target = self.relief.as_image_copy();
            target.origin.y = lines.start as u32;
            self.queue.write_texture(
                target,
                bytemuck::cast_slice(&self.shades.texels[lines.start * SIZE..lines.end * SIZE]),
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * SIZE as u32),
                    rows_per_image: None,
                },
                Extent3d {
                    width: SIZE as u32,
                    height: lines.len() as u32,
                    depth_or_array_layers: 1,
                },
            );
        }
        let (row, rows) = self.storm.light_rows(self.daylight.key);
        self.storm.focus(eye.xz() + region);
        self.storm.uniforms(
            &mut data[WEATHER..],
            eye,
            self.lens.velocity,
            self.wind,
            region,
            row,
        );
        data[CATAPULT..WEATHER].copy_from_slice(&self.weapons.combat.catapult());
        let mounted = self.weapons.mounted();
        let hostiles = self.terrain.hostiles;
        data[WHEELS + 16..WHEELS + 20].copy_from_slice(&[
            area.0 as f32,
            area.1 as f32,
            scenery_scale,
            self.previous_cloud_width as f32,
        ]);
        self.previous_cloud_width = clouds.0;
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
                Some(&Frustum::new(vp * Mat4::from_translation(pos))),
                photo.as_ref().map(|shot| shot.wake_rotation),
                &mut self.particles,
            );
        }
        let vapor_count = if flying {
            self.particles.len() as u32
        } else {
            0
        };
        let wind = Vec3::new(self.wind.x, 0., self.wind.y);
        self.weapons
            .particles(&camera, origin, fraction, wind, &mut self.particles);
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
            hostiles,
            aircraft: visible.then_some(pos),
            gear: self.track.gear,
            mounted,
            missiles,
            hostile,
            fighters,
            staged,
        };
        let reflected_count = self.particles.len() as u32;
        self.spray
            .particles(&camera, self.lens.velocity, fraction, &mut self.particles);
        if !self.particles.is_empty() {
            self.queue
                .write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.particles));
        }
        data[56..60].copy_from_slice(&self.engine);
        data[48..54].copy_from_slice(surfaces);
        data[54..56].copy_from_slice(&(self.storm.drift - region - self.storm.origin).to_array());
        data[..16].copy_from_slice(&vp.to_cols_array());
        data[16..32].copy_from_slice(&model.to_cols_array());
        data[32..48].copy_from_slice(bytemuck::cast_slice(
            &[
                eye.extend(self.time),
                ray.extend(self.heat.0),
                (right * tan * aspect).extend(width),
                (up * tan).extend(height),
            ]
            .map(|v| v.to_array()),
        ));
        self.queue
            .write_buffer(&self.uniform, 0, bytemuck::cast_slice(&data));
        // Reflect geometry across y=0 and evaluate lighting from the mirrored eye.
        let reflected_vp = Mat4::from_scale(Vec3::new(MIRROR_SCALE, MIRROR_SCALE, 1.))
            * vp
            * Mat4::from_scale(Vec3::new(1., -1., 1.));
        let reflected = Frustum::new(reflected_vp);
        let reflected_aircraft = mirror
            && if flying {
                reflected.sphere(pos, 12.)
            } else {
                aircraft
            };
        if flying && (aircraft || reflected_aircraft) && self.storm.skin > 0. {
            self.queue.write_buffer(
                &self.water_tracks,
                0,
                bytemuck::cast_slice(self.runoff.tracks()),
            );
        }
        if redraw_mirror {
            data[..16].copy_from_slice(&reflected_vp.to_cols_array());
            data[33] = -eye.y;
            data[37] = -data[37];
            for axis in [40, 44] {
                data[axis + 1] *= -1.;
                for v in &mut data[axis..axis + 3] {
                    *v /= MIRROR_SCALE;
                }
            }
            data[43] = area.0 as f32;
            data[47] = area.1 as f32;
            self.queue
                .write_buffer(&self.reflected, 0, bytemuck::cast_slice(&data));
        }
        let target = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
                label: Some("Sea, sky and surroundings"),
                timestamp_writes: self.timer.as_mut().and_then(Timer::begin),
            });
            self.ripples.integrate(&self.queue, &mut pass);
            self.weather.rebuild(&mut pass, rows, self.storm.blending);
            if water && self.wave_time != Some(self.time) {
                self.wave_time = Some(self.time);
                pass.set_pipeline(&self.waves);
                pass.set_bind_group(0, &self.bindings[volume][0], &[]);
                pass.dispatch_workgroups(32, 32, 1);
                self.reflections.filter_slopes(&mut pass);
            }
            if redraw_mirror {
                self.reflections.reflect_clouds(&mut pass, area);
            }
            self.weather.integrate(&mut pass, clouds, volume, stride);
            if self.crash.is_none()
                && (aircraft
                    || reflected_aircraft
                    || self.storm.wet()
                    || staged.is_some()
                    || self.airshow.is_some())
                && self.time >= self.next_probe
            {
                self.reflections.capture(&mut pass);
                self.next_probe = self.time + self.probe_interval / scale;
            }
        }
        if redraw_ship {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.ship_depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.ship_shadow);
            pass.set_bind_group(0, &self.ship_bindings, &[]);
            self.mesh.carrier_shadow(&mut pass);
        }
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.occlusion,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.shadow);
            pass.set_bind_group(0, &self.bindings[volume][4], &[]);
            if flying || (aircraft && !self.water_impact()) {
                self.mesh
                    .aircraft(&mut pass, self.track.gear, true, mounted);
            }
        }
        for (is_mirror, color, depth) in [
            (true, &self.reflections.mirror.base, &self.mirror_depth),
            (false, &self.color, &self.depth),
        ] {
            if is_mirror && !redraw_mirror {
                continue;
            }
            if !is_mirror && redraw_mirror {
                self.reflections.filter_mirror(&mut encoder, area);
            }
            let attachments = [
                Some(RenderPassColorAttachment {
                    view: color,
                    resolve_target: (!is_mirror).then_some(&self.optics.scene),
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: if is_mirror {
                            StoreOp::Store
                        } else {
                            StoreOp::Discard
                        },
                    },
                }),
                Some(RenderPassColorAttachment {
                    view: &self.optics.motion,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                }),
            ];
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &attachments[..if is_mirror { 1 } else { 2 }],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            if is_mirror {
                pass.set_viewport(0., 0., area.0 as f32, area.1 as f32, 0., 1.);
                pass.set_pipeline(&self.reflection);
                pass.set_bind_group(0, &self.bindings[volume][3], &[]);
                self.mesh.draw(
                    &mut pass,
                    &reflected,
                    Vec3::new(eye.x, -eye.y, eye.z),
                    area.1 as f32 * MIRROR_SCALE / (2. * tan),
                    true,
                    models(reflected_aircraft),
                );
            } else {
                pass.set_viewport(0., 0., width, height, 0., 1.);
                pass.set_pipeline(&self.solid);
                pass.set_bind_group(0, &self.bindings[volume][2], &[]);
                self.mesh.draw(
                    &mut pass,
                    &main,
                    eye,
                    self.detail_pixels,
                    false,
                    models(aircraft),
                );
                pass.set_index_buffer(self.outlines.indices.slice(..), IndexFormat::Uint16);
                for (layer, levels) in self.scenery.iter().zip(&self.outlines.levels) {
                    pass.set_pipeline(&layer.pipeline);
                    pass.set_bind_group(0, &layer.bindings[volume], &[]);
                    pass.set_vertex_buffer(0, layer.instances.slice(..));
                    for patch in &layer.patches {
                        if let Some((distance, instances)) =
                            patch.visible(&main, eye, scenery_scale, layer.density)
                        {
                            let level = if distance < 240. {
                                0
                            } else if distance < 700. {
                                1
                            } else {
                                2
                            };
                            pass.draw_indexed(levels[level].clone(), 0, instances);
                        }
                    }
                }
                self.shore.scatter.update(
                    &self.terrain,
                    &self.shades.texels,
                    region,
                    eye,
                    scenery_scale,
                    &main,
                );
                self.shore
                    .draw(&mut pass, &self.device, &self.queue, volume, &self.outlines);
                if (self.epic || self.detail_layers >= 4)
                    && eye.y < 660.
                    && self.terrain.grass_in_reach(eye)
                {
                    pass.set_pipeline(&self.grass);
                    pass.set_bind_group(0, &self.grass_bindings[volume], &[]);
                    pass.draw_indexed(0..6, 0, 0..2 * 192 * 192);
                }
                if water && (patch[2] > 0. || eye.y < 16. + 1400. * (-lowest).clamp(0., 1.)) {
                    self.ripples.draw(
                        &mut pass,
                        &self.water_grid,
                        &self.water_bindings[volume],
                        &main,
                        eye.xz(),
                    );
                }
                if lowest < 0. || eye.y < 2400. {
                    pass.set_pipeline(&self.mountains);
                    pass.set_bind_group(0, &self.mountain_bindings[volume], &[]);
                    pass.set_index_buffer(self.mountain_grid.slice(..), IndexFormat::Uint32);
                    crate::visibility::visible_ranges(
                        &self.mountain_patches,
                        &main,
                        Vec2::new(
                            (eye.x / 256.).round_ties_even(),
                            (eye.z / 256.).round_ties_even(),
                        ) * 256.,
                        |range| pass.draw_indexed(range, 0, 0..1),
                    );
                }
                pass.set_pipeline(&self.sky);
                pass.set_bind_group(0, &self.bindings[volume][1], &[]);
                pass.draw(0..3, 0..1);
            }
            if is_mirror {
                pass.set_pipeline(&self.mirror_sky);
                pass.set_bind_group(0, &self.mirror_bindings[volume][0], &[]);
                pass.draw(0..3, 0..1);
            }
            if vapor_count > 0 && !is_mirror {
                pass.set_pipeline(&self.vapor);
                pass.set_bind_group(0, &self.bindings[volume][6], &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                pass.draw(0..6, 0..vapor_count);
            }
            if self.storm.striking() && !is_mirror {
                pass.set_pipeline(&self.lightning);
                pass.set_bind_group(0, &self.bindings[volume][7], &[]);
                pass.draw(0..6, 0..96);
            }
            if fires > 0 {
                let (pipeline, bindings) = &self.fire[usize::from(is_mirror)];
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, bindings, &[]);
                pass.draw(0..6, 0..fires);
            }
            let end = if is_mirror && flying {
                reflected_count
            } else {
                self.particles.len() as u32
            };
            if end > vapor_count {
                let (pipeline, bindings) = &self.burst[usize::from(is_mirror)];
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, bindings, &[]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                pass.draw(0..6, vapor_count..end);
            }
            let engines = flying
                && if is_mirror {
                    eye.y < 160. && reflected.sphere(plume, 8.)
                } else {
                    view != 1 && main.sphere(plume, 8.)
                };
            if engines || missiles > 0 {
                if is_mirror {
                    pass.set_pipeline(&self.mirror_jet);
                    pass.set_bind_group(0, &self.mirror_bindings[volume][1], &[]);
                } else {
                    pass.set_pipeline(&self.exhaust);
                    pass.set_bind_group(0, &self.bindings[volume][5], &[]);
                }
                pass.draw(0..6, if engines { 0 } else { 2 }..2 + missiles);
            }
        }
        self.optics.raindrops = self.storm.drops(eye.y);
        self.optics.draw(
            &self.queue,
            &mut encoder,
            &target,
            self.rendered,
            &self.lens,
            self.timer.as_ref(),
        );
        if let Some(timer) = &self.timer {
            timer.resolve(&mut encoder);
        }
        self.queue.submit([encoder.finish()]);
        if let Some(timer) = &self.timer {
            timer.read();
        }
        frame.present();
        true
    }
}
