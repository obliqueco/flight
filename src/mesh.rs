use crate::{
    carrier,
    terrain::{SIZE, Terrain},
    visibility::{Frustum, STEPS, Tile, WIDTH, parent_edge},
    weapons::{BANDITS, STAGED, STATIONS},
};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::ops::Range;
use wasm_bindgen::prelude::*;
use web_sys::js_sys::Uint8Array;
use wgpu::util::DeviceExt;

mod airfield;

const JET: &[u8] = include_bytes!("jet.glb");
const STORES: &[u8] = include_bytes!("stores.glb");
const JET_PARTS: usize = 16;
// Gear doors and legs follow the airframe and control surfaces.
const DOORS: usize = 9;
const GEAR: usize = 12;
const CARRIER: &[u8] = include_bytes!("carrier.glb");
const FINISHES: [&str; 3] = ["Non-skid", "Shell plating", "Ship fittings"];

#[wasm_bindgen]
pub fn jet_maps() -> Vec<Uint8Array> {
    let jet = gltf::Gltf::from_slice(JET).expect("embedded jet");
    textures(&jet, "Airframe").into()
}

#[wasm_bindgen]
pub fn carrier_maps() -> Vec<Uint8Array> {
    let ship = gltf::Gltf::from_slice(CARRIER).expect("embedded carrier");
    FINISHES
        .into_iter()
        .flat_map(|name| textures(&ship, name))
        .collect()
}

fn textures(asset: &gltf::Gltf, name: &str) -> [Uint8Array; 3] {
    let skin = asset
        .materials()
        .find(|m| m.name().is_some_and(|s| s.ends_with(name)))
        .expect("missing material");
    let pbr = skin.pbr_metallic_roughness();
    let blob = asset.blob.as_deref().unwrap();
    [
        pbr.base_color_texture().unwrap().texture(),
        skin.normal_texture().unwrap().texture(),
        pbr.metallic_roughness_texture().unwrap().texture(),
    ]
    .map(|texture| {
        let gltf::image::Source::View { view, .. } = texture.source().source() else {
            panic!("textures must be embedded");
        };
        Uint8Array::from(&blob[view.offset()..view.offset() + view.length()])
    })
}

pub struct Models {
    pub region: Vec2,
    pub deck_camera: bool,
    pub aircraft: Option<Vec3>,
    pub gear: f32,
    pub mounted: Option<usize>,
    pub missiles: u32,
    pub hostile: u32,
    pub hostiles: bool,
    /// Position and landing gear extension of each visible fighter.
    pub fighters: [Option<(Vec3, f32)>; BANDITS],
    pub staged: Option<[Option<(Vec3, f32)>; STAGED]>,
}

pub struct Mesh {
    pub vertex: wgpu::Buffer,
    pub index: wgpu::Buffer,
    jet: [[Range<u32>; 2]; JET_PARTS],
    fighter: Range<u32>,
    fighter_doors: u32,
    pub stations: [Vec3; STATIONS],
    stores: [Range<u32>; STATIONS + 1],
    missile: Range<u32>,
    carrier: [Range<u32>; 4],
    airfield: Range<u32>,
    tiles: Vec<Tile>,
    lod: [Range<u32>; STEPS.len()],
}
#[derive(bytemuck::Pod, bytemuck::Zeroable, Clone, Copy)]
#[repr(C)]
pub struct Vertex {
    pos: [f32; 3],
    normal: [f32; 3],
    color: [u8; 4],
    uv: [u16; 2],
    tangent: [i8; 4],
    material: [u8; 4],
}
const N: i32 = (SIZE / 16) as i32;

fn tailhook(vertices: &mut Vec<Vertex>, indices: &mut Vec<u32>) {
    let steel = [88, 96, 104, 255];
    let mut tube = |part, a: Vec3, b: Vec3, radius: f32, color| {
        let axis = (b - a).normalize();
        let side = axis.any_orthonormal_vector();
        let up = axis.cross(side);
        let start = vertices.len() as u32;
        for j in 0..12 {
            let (s, c) = (j as f32 * std::f32::consts::TAU / 12.).sin_cos();
            let normal = side * c + up * s;
            for end in [a, b] {
                vertices.push(Vertex {
                    pos: (end + radius * normal).to_array(),
                    normal: normal.to_array(),
                    color,
                    material: [part, 106, 145, 8],
                    ..bytemuck::Zeroable::zeroed()
                });
            }
            let i = start + j * 2;
            let k = start + (j + 1) % 12 * 2;
            indices.extend([i, k, i + 1, k, k + 1, i + 1]);
            if (1..11).contains(&j) {
                indices.extend([start, k, i, start + 1, i + 1, k + 1]);
            }
        }
    };
    tube(14, -Vec3::X * 0.24, Vec3::X * 0.24, 0.17, steel);
    let shaft = |t| Vec3::Z * t;
    tube(14, shaft(0.), shaft(0.26), 0.109, steel);
    for i in 0..10 {
        let t = 0.25 + i as f32 * 0.071;
        let paint = if i % 2 == 0 {
            [196, 182, 132, 255]
        } else {
            [21, 24, 27, 255]
        };
        tube(14, shaft(t), shaft(t + 0.071), 0.074, paint);
    }
    tube(14, shaft(0.945), shaft(1.), 0.09, steel);
    let joint = Vec3::new(0., 0.145, 0.06);
    tube(
        15,
        joint - Vec3::X * 0.114,
        joint + Vec3::X * 0.114,
        0.076,
        steel,
    );
    let heel = Vec3::new(0., -0.043, 0.096);
    tube(15, joint, heel, 0.055, steel);
    tube(15, heel, Vec3::new(0., -0.066, -0.136), 0.034, steel);
}

fn pendants(vertices: &mut Vec<Vertex>, indices: &mut Vec<u32>) {
    const SIDES: u32 = 12;
    for wire in 0..4 {
        for i in -48..=48 {
            let u = i as f32 / 48.;
            let x = 11.116 * u * u.abs();
            let ring = vertices.len() as u32;
            for j in 0..=SIDES {
                let v = j as f32 / SIDES as f32;
                let (s, c) = (v * std::f32::consts::TAU).sin_cos();
                vertices.push(Vertex {
                    pos: [
                        x,
                        20.102 + 0.032 * c,
                        -carrier::WIRE_SPACING * wire as f32 + 0.032 * s,
                    ],
                    normal: [0., c, s],
                    color: [255; 4],
                    uv: [0, (v * 65535.) as u16],
                    tangent: [127, 0, 0, 127],
                    material: [13, 255, 255, wire + 1],
                });
                if i > -48 && j < SIDES {
                    let b = ring + j;
                    let a = b - SIDES - 1;
                    indices.extend([a, a + 1, b, b, a + 1, b + 1]);
                }
            }
        }
    }
}

fn append(
    asset: &gltf::Gltf,
    prim: &gltf::Primitive,
    hinge: Vec3,
    material: [u8; 4],
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
) {
    let reader = prim.reader(|_| asset.blob.as_deref());
    let offset = vertices.len() as u32;
    let color = prim
        .material()
        .pbr_metallic_roughness()
        .base_color_factor()
        .map(|x| (x * 255.).round() as u8);
    let ship = material[0] >= 10;
    let rotate = |v| if ship { carrier::rotate(v) } else { v };
    vertices.extend(
        reader
            .read_positions()
            .unwrap()
            .zip(reader.read_normals().unwrap())
            .zip(reader.read_tex_coords(0).unwrap().into_u16())
            .zip(reader.read_tangents().unwrap())
            .map(|(((pos, normal), uv), [x, y, z, w])| Vertex {
                pos: rotate(Vec3::from(pos) + hinge).to_array(),
                normal: rotate(Vec3::from(normal)).to_array(),
                color,
                uv,
                tangent: rotate(Vec3::new(x, y, z))
                    .extend(w)
                    .to_array()
                    .map(|v| (v * 127.).round() as i8),
                material,
            }),
    );
    indices.extend(
        reader
            .read_indices()
            .unwrap()
            .into_u32()
            .map(|i| offset + i),
    );
}

impl Mesh {
    pub fn create(device: &wgpu::Device, terrain: &Terrain) -> (Self, crate::runoff::Runoff) {
        let asset = gltf::Gltf::from_slice(JET).expect("embedded jet");
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut parts: [Vec<u32>; JET_PARTS] = Default::default();
        let mut fittings: [Vec<u32>; JET_PARTS] = Default::default();
        for node in asset.nodes() {
            let Some(mesh) = node.mesh() else { continue };
            let hinge = Vec3::from(node.transform().decomposed().0);
            let name = mesh.name().unwrap_or_default();
            let component = name.split('.').next();
            let right = u8::from(name.ends_with(".R"));
            let fragment = match component {
                Some(
                    "Wing" | "Winglet" | "Slat" | "Flap" | "Aileron" | "Servo" | "Tip rail"
                    | "Lamp",
                ) => 1 + right,
                Some("Empennage" | "Rudder" | "Tail sensor" | "Tail shoe") => 3 + right,
                Some("Stabilator" | "Stabilator bearing") => 5 + right,
                Some(
                    "Pitot" | "Canopy hoop" | "G suit" | "Glazing" | "Headrest" | "Helmet"
                    | "Probe" | "Sill" | "Visor" | "NoseGear" | "NoseBay" | "NoseDoor"
                    | "NoseWheel",
                ) => 7,
                Some(
                    "Boom" | "Brake hinge" | "Brake well" | "Latch" | "LowerBrake" | "UpperBrake",
                ) => 8,
                Some("Combustor" | "Flame holder" | "Nozzle" | "Stator") => 9 + right,
                Some(
                    "Inlet" | "Splitter" | "MainGear" | "MainBay" | "MainDoor" | "InnerDoor"
                    | "MainWheel",
                ) => 11 + right,
                _ => 0,
            };
            let part = match component {
                Some("Flap") => 1,
                Some("Aileron") => 2,
                Some("Stabilator") => 3,
                Some("Rudder") => 4,
                Some("UpperBrake") => 5,
                Some("LowerBrake") => 6,
                Some("Slat") => 7,
                Some("Nozzle") => 8,
                Some("NoseDoor") => 9,
                Some("MainDoor") => 10,
                Some("InnerDoor") => 11,
                Some("NoseGear") => 12,
                Some("MainGear") => 13,
                Some("NoseWheel") => 14,
                Some("MainWheel") => 15,
                _ => 0,
            };
            for prim in mesh.primitives() {
                let pbr = prim.material().pbr_metallic_roughness();
                let unorm = |x: f32| (x * 255.).round() as u8;
                let finish = match prim.material().name() {
                    Some("Canopy") => 1,
                    Some("Airframe") => 2,
                    Some("Turbine") => 3,
                    Some("Ceramic") => 4,
                    Some("Navigation") => 5,
                    Some("Intake") => 6,
                    Some("Beacon") => 7,
                    _ => match component {
                        Some("Flame holder" | "Stator") => 8,
                        Some("Nozzle") => 9,
                        _ => 0,
                    },
                };
                let material = [
                    finish,
                    unorm(pbr.roughness_factor()),
                    unorm(pbr.metallic_factor()),
                    fragment,
                ];
                let fine = matches!(
                    component,
                    Some("Flame holder" | "Stator" | "Latch" | "Servo")
                ) || matches!(
                    prim.material().name(),
                    Some("Hydraulic line" | "Cadmium fasteners")
                ) || (component == Some("Nozzle")
                    && matches!(prim.material().name(), Some("Nickel" | "Rim")));
                append(
                    &asset,
                    &prim,
                    hinge,
                    material,
                    &mut vertices,
                    if fine {
                        &mut fittings[part]
                    } else {
                        &mut parts[part]
                    },
                );
                if component == Some("Monocoque") {
                    let mut split = std::collections::HashMap::new();
                    let count = prim.indices().unwrap().count();
                    let first = parts[part].len() - count;
                    for triangle in parts[part][first..].as_chunks_mut::<3>().0 {
                        let z = triangle
                            .iter()
                            .map(|&i| vertices[i as usize].pos[2])
                            .sum::<f32>()
                            / 3.;
                        let section = if z < -2. {
                            7
                        } else if z > 2. {
                            8
                        } else {
                            continue;
                        };
                        for index in triangle {
                            *index = *split.entry((*index, section)).or_insert_with(|| {
                                let mut vertex = vertices[*index as usize];
                                vertex.material[3] = section;
                                vertices.push(vertex);
                                vertices.len() as u32 - 1
                            });
                        }
                    }
                }
            }
        }
        // Inboard spars and torn cable ends remain with the fuselage.
        let structure =
            gltf::Gltf::from_slice(include_bytes!("structure.glb")).expect("wing structure");
        for node in structure.nodes() {
            let Some(mesh) = node.mesh() else { continue };
            let fragment = match node.name() {
                Some("Box.L") => 1,
                Some("Box.R") => 2,
                Some("Root.L" | "Root.R") => 0,
                _ => panic!("unexpected wing assembly"),
            };
            for prim in mesh.primitives() {
                let first = vertices.len();
                let pbr = prim.material().pbr_metallic_roughness();
                append(
                    &structure,
                    &prim,
                    Vec3::ZERO,
                    [
                        0,
                        (255. * pbr.roughness_factor()) as u8,
                        (255. * pbr.metallic_factor()) as u8,
                        fragment,
                    ],
                    &mut vertices,
                    &mut parts[0],
                );
                // Alpha is a material tag in the opaque aircraft pass.
                if matches!(
                    prim.material().name(),
                    Some("Power loom" | "Return hose" | "Hydraulic feed")
                ) {
                    for vertex in &mut vertices[first..] {
                        vertex.color[3] = 128;
                    }
                }
            }
        }
        tailhook(&mut vertices, &mut parts[0]);
        let jet = std::array::from_fn(|i| {
            assert!(!parts[i].is_empty(), "missing jet component");
            let first = indices.len() as u32;
            indices.append(&mut parts[i]);
            let basic = first..indices.len() as u32;
            indices.append(&mut fittings[i]);
            [basic, first..indices.len() as u32]
        });
        let runoff =
            crate::runoff::Runoff::new(indices.as_chunks::<3>().0.iter().filter_map(|triangle| {
                let finish = vertices[triangle[0] as usize].material[0];
                matches!(finish, 1 | 2)
                    .then(|| triangle.map(|i| Vec3::from(vertices[i as usize].pos)))
            }));
        let start = indices.len() as u32;
        let mut fighter_doors = start;
        for (i, part) in jet[..GEAR].iter().enumerate() {
            let range = &part[0];
            if i == DOORS {
                fighter_doors = indices.len() as u32;
            }
            indices.extend_from_within(range.start as usize..range.end as usize);
        }
        let fighter = start..indices.len() as u32;
        let loadout = gltf::Gltf::from_slice(STORES).expect("embedded underwing set");
        let stations = [
            "Kite.Outer.L",
            "Kite.Outer.R",
            "Kite.Inner.L",
            "Kite.Inner.R",
        ]
        .map(|name| {
            let node = loadout.nodes().find(|n| n.name() == Some(name)).unwrap();
            Vec3::from(node.transform().decomposed().0)
        });
        let kite = loadout.meshes().find(|m| m.name() == Some("Kite")).unwrap();
        let mut add = |mesh: &gltf::Mesh, pos: Vec3| {
            let start = indices.len() as u32;
            for prim in mesh.primitives() {
                let pbr = prim.material().pbr_metallic_roughness();
                let finish = [
                    0,
                    (255. * pbr.roughness_factor()).round() as u8,
                    (255. * pbr.metallic_factor()).round() as u8,
                    1 + u8::from(pos.x > 0.),
                ];
                append(&loadout, &prim, pos, finish, &mut vertices, &mut indices);
            }
            start..indices.len() as u32
        };
        let missile = add(&kite, Vec3::ZERO);
        let mut attached = missile.end..missile.end;
        for node in loadout
            .nodes()
            .filter(|n| n.name().is_some_and(|name| name.starts_with("Launcher.")))
        {
            let pos = Vec3::from(node.transform().decomposed().0);
            attached.end = add(&node.mesh().unwrap(), pos).end;
        }
        let stores = std::array::from_fn(|count| {
            if count > 0 {
                attached.end = add(&kite, stations[STATIONS - count]).end;
            }
            attached.clone()
        });
        let ship = gltf::Gltf::from_slice(CARRIER).expect("embedded carrier");
        let first = indices.len() as u32;
        let mut sections: [Vec<u32>; 4] = Default::default();
        let pivot = -Vec3::new(carrier::FIRST_WIRE.x, 0., carrier::FIRST_WIRE.y);
        for mesh in ship.meshes() {
            let start = vertices.len();
            let group = mesh.name().and_then(|name| name.split([' ', '.']).next());
            let section = match group {
                Some("07" | "20" | "21" | "30" | "33") => 3,
                Some("05" | "22" | "32") => 2,
                Some("06" | "14" | "23" | "31") => 1,
                _ => 0,
            };
            for prim in mesh.primitives() {
                let name = prim.material().name().unwrap();
                let finish = FINISHES.iter().position(|s| name.ends_with(s)).unwrap();
                append(
                    &ship,
                    &prim,
                    pivot,
                    [10 + finish as u8, 255, 255, 0],
                    &mut vertices,
                    &mut sections[section],
                );
            }
            if group == Some("32") {
                for vertex in &mut vertices[start..] {
                    if vertex.pos[1] > 22. {
                        vertex.material[3] = 6;
                    }
                }
            }
            if mesh.name().is_some_and(|name| name.starts_with("30 ")) {
                let shuttle = carrier::shuttle();
                for vertex in &mut vertices[start..] {
                    let p = Vec3::from(vertex.pos).xz();
                    let wire = (-p.y / carrier::WIRE_SPACING).round();
                    if (0.0..4.0).contains(&wire)
                        && p.x.abs() < 0.1
                        && (p.y + wire * carrier::WIRE_SPACING).abs() < 0.1
                    {
                        vertex.material[3] = wire as u8 + 1;
                    } else if (p - shuttle).abs().cmplt(Vec2::new(0.3, 0.8)).all() {
                        vertex.material[3] = 5;
                    }
                }
                let section = &mut sections[section];
                let mut kept = 0;
                for i in (0..section.len()).step_by(3) {
                    if section[i..i + 3]
                        .iter()
                        .any(|&k| (1..=4).contains(&vertices[k as usize].material[3]))
                    {
                        continue;
                    }
                    section.copy_within(i..i + 3, kept);
                    kept += 3;
                }
                section.truncate(kept);
                pendants(&mut vertices, section);
            }
        }
        let carrier = sections.map(|section| {
            indices.extend(section);
            first..indices.len() as u32
        });
        let airfield = airfield::build(&mut vertices, &mut indices);
        let mut tiles = Vec::new();
        let spacing = WIDTH / N as f32;
        for x in -8..8 {
            for z in -8..8 {
                let origin = Vec2::new(x as f32, z as f32) * WIDTH;
                let start = vertices.len();
                let mut peak = 0_f32;
                // Duplicate the perimeter below sea level to hide cracks between LODs.
                for j in -1..=N + 1 {
                    for i in -1..=N + 1 {
                        let a = i.clamp(0, N);
                        let b = j.clamp(0, N);
                        let p = origin + Vec2::new(a as f32, b as f32) * spacing;
                        let gx = ((x + 8) * N + a) as usize;
                        let gz = ((z + 8) * N + b) as usize;
                        let h = terrain.at(gx, gz);
                        peak = peak.max(h);
                        let normal = [
                            terrain.at(gx + SIZE - 1, gz) - terrain.at(gx + 1, gz),
                            2. * spacing,
                            terrain.at(gx, gz + SIZE - 1) - terrain.at(gx, gz + 1),
                        ];
                        let y = if a == i && b == j { h } else { -125. };
                        vertices.push(Vertex {
                            pos: [p.x, y, p.y],
                            normal,
                            color: terrain.horizon_light(gx, gz, normal),
                            ..bytemuck::Zeroable::zeroed()
                        });
                    }
                }
                if peak > 0. {
                    let ix = |i, j| start + ((j + 1) * (N + 3) + i + 1) as usize;
                    for j in 0..=N {
                        for i in 0..=N {
                            let Some((level, dx, dz)) = parent_edge(i, j) else {
                                continue;
                            };
                            let a = vertices[ix(i - dx, j - dz)];
                            let b = vertices[ix(i + dx, j + dz)];
                            let vertex = &mut vertices[ix(i, j)];
                            let height = (a.pos[1] + b.pos[1]) * 0.5;
                            let [lo, hi] = ((height * 16. + 2048.).round() as u16).to_le_bytes();
                            vertex.material = [lo, hi, level + 1, 0];
                            vertex.uv = [0, 2].map(|axis| {
                                (32768. + 16. * (a.normal[axis] + b.normal[axis])).round() as u16
                            });
                        }
                    }
                    tiles.push(Tile {
                        center: origin + Vec2::splat(WIDTH * 0.5),
                        peak,
                        start: start as i32,
                        levels: [0; 2],
                    });
                } else {
                    vertices.truncate(start);
                }
            }
        }
        let lod = STEPS.map(|step| {
            let start = indices.len() as u32;
            let coords: Vec<_> = std::iter::once(-1)
                .chain((0..=N).step_by(step))
                .chain([N + 1])
                .collect();
            let ix = |i, j| ((j + 1) * (N + 3) + i + 1) as u32;
            for z in coords.windows(2) {
                for x in coords.windows(2) {
                    let a = ix(x[0], z[0]);
                    let b = ix(x[0], z[1]);
                    let c = ix(x[1], z[0]);
                    let d = ix(x[1], z[1]);
                    indices.extend([a, b, c, c, b, d]);
                }
            }
            start..indices.len() as u32
        });
        let buffer = |contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents,
                usage,
            })
        };
        let mesh = Self {
            vertex: buffer(bytemuck::cast_slice(&vertices), wgpu::BufferUsages::VERTEX),
            index: buffer(bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
            jet,
            fighter,
            fighter_doors,
            stores,
            missile,
            stations,
            carrier,
            airfield,
            tiles,
            lod,
        };
        (mesh, runoff)
    }
    fn bind(&self, pass: &mut wgpu::RenderPass) {
        pass.set_vertex_buffer(0, self.vertex.slice(..));
        pass.set_index_buffer(self.index.slice(..), wgpu::IndexFormat::Uint32);
    }
    pub fn aircraft(
        &self,
        pass: &mut wgpu::RenderPass,
        gear: f32,
        detail: bool,
        mounted: Option<usize>,
    ) {
        self.bind(pass);
        for (id, range) in (10..).zip(&self.jet) {
            if id >= 22 && gear == 0. {
                break;
            }
            pass.draw_indexed(range[usize::from(detail)].clone(), 0, id..id + 1);
        }
        if let Some(count) = mounted {
            pass.draw_indexed(self.stores[count].clone(), 0, 10..11);
        }
    }
    pub fn carrier_shadow(&self, pass: &mut wgpu::RenderPass) {
        self.bind(pass);
        pass.draw_indexed(self.carrier[3].clone(), 0, 0..1);
    }
    pub fn draw(
        &mut self,
        pass: &mut wgpu::RenderPass,
        frustum: &Frustum,
        eye: Vec3,
        focal_pixels: f32,
        mirror: bool,
        models: Models,
    ) {
        if let Some(position) = models.aircraft {
            self.aircraft(
                pass,
                models.gear,
                eye.distance(position) < focal_pixels * 0.125,
                models.mounted,
            );
        } else {
            self.bind(pass);
        }
        if models.missiles > 0 {
            pass.draw_indexed(self.missile.clone(), 0, 28..28 + models.missiles);
        }
        if models.hostile > 0 {
            pass.draw_indexed(self.missile.clone(), 0, 60..60 + models.hostile);
        }
        let fighters = models
            .fighters
            .into_iter()
            .chain(models.staged.into_iter().flatten());
        for (i, position) in fighters.enumerate() {
            let Some((p, gear)) = position else { continue };
            if eye.distance(p) > 7400. || !frustum.sphere(p, 12.) {
                continue;
            }
            let id = 10 + 32 * (i as u32 + 1);
            if models.staged.is_some() && eye.distance(p) < focal_pixels * 0.2 {
                let end = if gear == 0. { GEAR } else { JET_PARTS };
                for (part, [_, range]) in (id..).zip(&self.jet[..end]) {
                    pass.draw_indexed(range.clone(), 0, part..part + 1);
                }
                continue;
            }
            if gear == 0. {
                pass.draw_indexed(self.fighter.clone(), 0, id..id + 1);
                continue;
            }
            pass.draw_indexed(self.fighter.start..self.fighter_doors, 0, id..id + 1);
            for (part, [range, _]) in (0..).zip(&self.jet).skip(DOORS) {
                pass.draw_indexed(range.clone(), 0, id + part..id + part + 1);
            }
        }
        for (i, ship) in carrier::FLEET.iter().enumerate() {
            if ship.hostile && !models.hostiles {
                continue;
            }
            let delta = ship.position() - models.region - eye.xz() - Vec2::Y * 132.;
            let center = Vec3::new(eye.x + delta.x, 30., eye.z + delta.y);
            if delta.length() < 7630. && frustum.sphere(center, 185.) {
                let id = 26 + 32 * i as u32 + u32::from(models.deck_camera && i == 0);
                let footprint = (center.distance(eye) - 185.).max(0.) / focal_pixels;
                let level = [2.2, 1.1, 0.48].partition_point(|&size| footprint < size);
                pass.draw_indexed(self.carrier[level].clone(), 0, id..id + 1);
            }
        }
        let field = Vec3::new(
            crate::terrain::FIELD_X - models.region.x,
            16.,
            -models.region.y,
        );
        if field.distance(eye) < 9600. && frustum.intersects(field, Vec3::new(225., 12., 2210.)) {
            pass.draw_indexed(self.airfield.clone(), 0, 0..1);
        }
        let scale = if mirror {
            (focal_pixels / 1150.).clamp(0.42, 0.85)
        } else {
            (focal_pixels / 790.).clamp(1.08, 1.45).max(eye.y / 6500.)
        };
        for tile in &mut self.tiles {
            if let Some((level, id)) = tile.visible(frustum, eye, scale, mirror) {
                let instance = tile.instance(eye, scale, level, id);
                pass.draw_indexed(self.lod[level].clone(), tile.start, instance..instance + 1);
            }
        }
    }
}
