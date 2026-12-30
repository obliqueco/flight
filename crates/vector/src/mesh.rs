use crate::{
    carrier,
    terrain::Terrain,
    visibility::Frustum,
    weapons::{BANDITS, STAGED, STATIONS},
};
use std::ops::Range;
use strata_engine::math::{Vec2, Vec3, Vec3Swizzles};

use strata_engine::render::{
    DrawList,
    assets::{Geometry, Mesh as SubMesh, Model, Primitive, Vertex},
};
mod airfield;

const JET: &[u8] = include_bytes!("../assets/jet.glb");
const STORES: &[u8] = include_bytes!("../assets/stores.glb");
const JET_PARTS: usize = 16;
// Gear doors and legs follow the airframe and control surfaces.
const DOORS: usize = 9;
const GEAR: usize = 12;
const CARRIER: &[u8] = include_bytes!("../assets/carrier.glb");
const FINISHES: [&str; 3] = ["Non-skid", "Shell plating", "Ship fittings"];

pub fn jet_maps<T>(map: impl Fn(&[u8]) -> T) -> Vec<T> {
    let jet = Model::parse(JET).expect("embedded jet");
    jet.textures("Airframe")
        .expect("airframe textures")
        .map(map)
        .into()
}

pub fn carrier_maps<T>(map: impl Fn(&[u8]) -> T) -> Vec<T> {
    let ship = Model::parse(CARRIER).expect("embedded carrier");
    FINISHES
        .into_iter()
        .flat_map(|name| ship.textures(name).expect("carrier textures"))
        .map(map)
        .collect()
}
pub struct Models {
    pub fired: [bool; 2],
    pub region: Vec2,
    pub deck_camera: bool,
    pub aircraft: Option<Vec3>,
    pub gear: f32,
    pub wing_damage: u32,
    pub mounted: Option<usize>,
    pub missiles: u32,
    pub hostile: u32,
    pub hostiles: bool,
    /// Position and landing gear extension of each visible fighter.
    pub fighters: [Option<(Vec3, f32)>; BANDITS],
    pub staged: Option<[Option<(Vec3, f32)>; STAGED]>,
}

pub struct Mesh {
    jet: [[Range<u32>; 2]; JET_PARTS],
    torn_skin: [Range<u32>; 2],
    fighter: Range<u32>,
    fighter_doors: u32,
    pub stations: [Vec3; STATIONS],
    stores: [Range<u32>; STATIONS + 1],
    missile: Range<u32>,
    carrier: [Range<u32>; 4],
    airfield: Vec<airfield::Lot>,
    pub landscape: strata_engine::render::terrain::TerrainMesh,
}

fn torn_skin(vertices: &mut Vec<Vertex>, indices: &mut Vec<u32>, side: f32) -> Range<u32> {
    let start = indices.len() as u32;
    for face in [-1., 1.] {
        for panel in 1..=32 {
            let first = vertices.len() as u32;
            for fold in 0..3 {
                for end in 0..2 {
                    vertices.push(Vertex {
                        pos: [side * panel as f32, face * (1. + fold as f32), end as f32],
                        uv: [end * 65535, fold * 32767],
                        color: [154, 164, 173, 255],
                        material: [16, 96, 174, 0],
                        ..Vertex::default()
                    });
                }
            }
            for i in [first, first + 2] {
                indices.extend([i, i + 1, i + 2, i + 2, i + 1, i + 3]);
            }
        }
    }
    start..indices.len() as u32
}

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
                    ..Vertex::default()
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
    asset: &Model,
    prim: &Primitive,
    hinge: Vec3,
    material: [u8; 4],
    vertices: &mut Vec<Vertex>,
    indices: &mut Vec<u32>,
) {
    let rotate = |v| {
        if material[0] >= 10 {
            carrier::rotate(v)
        } else {
            v
        }
    };
    prim.append(asset, hinge, rotate, material, vertices, indices)
        .expect("indexed model geometry");
}
impl Mesh {
    pub fn reflector(&self, geometry: &Geometry) -> (strata_engine::trace::Bvh, [f32; 4]) {
        use strata_engine::trace::Bvh;
        let material = |v: &Vertex| {
            let [r, g, b, _] = v.color;
            Some(u32::from_le_bytes([r, g, b, v.material[0]]))
        };
        let mut tree = geometry.acceleration(self.jet[0][0].start..self.jet[DOORS][0].start, |v| {
            material(v).filter(|_| matches!(v.material[0], 1..=4 | 6 | 9))
        });
        let gear = |side: usize| {
            Bvh::build(
                [GEAR + side, GEAR + 2 + side]
                    .into_iter()
                    .flat_map(|i| geometry.triangles(self.jet[i][0].clone(), material)),
            )
        };
        let roots = [
            gear(0),
            gear(1),
            geometry.acceleration(self.stores[0].clone(), material),
            geometry.acceleration(self.missile.clone(), material),
        ]
        .map(|part| tree.append(part).expect("reflective aircraft part") as f32);
        (tree, roots)
    }

    pub fn create(terrain: &Terrain) -> (Self, crate::runoff::Runoff, Geometry) {
        let asset = Model::parse(JET).expect("embedded jet");
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut parts: [Vec<u32>; JET_PARTS] = Default::default();
        let mut fittings: [Vec<u32>; JET_PARTS] = Default::default();
        for node in asset.nodes() {
            let Some(mesh) = node.mesh else { continue };
            let hinge = node.position;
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
                let unorm = |x: f32| (x * 255.).round() as u8;
                let finish = match prim.name() {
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
                    unorm(prim.roughness()),
                    unorm(prim.metalness()),
                    fragment,
                ];
                let fine = matches!(
                    component,
                    Some("Flame holder" | "Stator" | "Latch" | "Servo")
                ) || matches!(prim.name(), Some("Hydraulic line" | "Cadmium fasteners"))
                    || (component == Some("Nozzle")
                        && matches!(prim.name(), Some("Nickel" | "Rim")));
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
                    let count = prim.index_count();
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
            Model::parse(include_bytes!("../assets/structure.glb")).expect("wing structure");
        for node in structure.nodes() {
            let Some(mesh) = node.mesh else { continue };
            let fragment = match node.name {
                Some("Box.L") => 1,
                Some("Box.R") => 2,
                Some("Root.L" | "Root.R") => 0,
                _ => panic!("unexpected wing assembly"),
            };
            for prim in mesh.primitives() {
                let first = vertices.len();
                append(
                    &structure,
                    &prim,
                    Vec3::ZERO,
                    [
                        0,
                        (255. * prim.roughness()) as u8,
                        (255. * prim.metalness()) as u8,
                        fragment,
                    ],
                    &mut vertices,
                    &mut parts[0],
                );
                // Alpha is a material tag in the opaque aircraft pass.
                if matches!(
                    prim.name(),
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
        let torn_skin = [-1., 1.].map(|side| torn_skin(&mut vertices, &mut indices, side));
        let loadout = Model::parse(STORES).expect("embedded underwing set");
        let stations = [
            "Kite.Outer.L",
            "Kite.Outer.R",
            "Kite.Inner.L",
            "Kite.Inner.R",
        ]
        .map(|name| {
            let node = loadout.nodes().find(|n| n.name == Some(name)).unwrap();
            node.position
        });
        let kite = loadout.meshes().find(|m| m.name() == Some("Kite")).unwrap();
        let mut add = |mesh: &SubMesh, pos: Vec3| {
            let start = indices.len() as u32;
            for prim in mesh.primitives() {
                let finish = [
                    0,
                    (255. * prim.roughness()).round() as u8,
                    (255. * prim.metalness()).round() as u8,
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
            .filter(|n| n.name.is_some_and(|name| name.starts_with("Launcher.")))
        {
            let pos = node.position;
            attached.end = add(&node.mesh.unwrap(), pos).end;
        }
        let stores = std::array::from_fn(|count| {
            if count > 0 {
                attached.end = add(&kite, stations[STATIONS - count]).end;
            }
            attached.clone()
        });
        let ship = Model::parse(CARRIER).expect("embedded carrier");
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
                let name = prim.name().unwrap();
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
        let airfield = airfield::build(terrain, &mut vertices, &mut indices);

        let mut geometry = Geometry { vertices, indices };
        let landscape = strata_engine::render::terrain::TerrainMesh::append(terrain, &mut geometry);
        let mesh = Self {
            jet,
            torn_skin,
            fighter,
            fighter_doors,
            stores,
            missile,
            stations,
            carrier,
            airfield,

            landscape,
        };
        (mesh, runoff, geometry)
    }
    pub fn aircraft(
        &self,
        pass: &mut DrawList,
        gear: f32,
        detail: bool,
        mounted: Option<usize>,
        wing_damage: u32,
    ) {
        for (id, range) in (10..).zip(&self.jet) {
            if id >= 22 && gear == 0. {
                break;
            }
            pass.draw_indexed(range[usize::from(detail)].clone(), 0, id..id + 1);
        }
        if let Some(count) = mounted {
            pass.draw_indexed(self.stores[count].clone(), 0, 10..11);
        }
        if detail && wing_damage != 0 {
            for (i, range) in self.torn_skin.iter().enumerate() {
                if (wing_damage >> (8 * i)) & 7 != 0 {
                    pass.draw_indexed(range.clone(), 0, 10..11);
                }
            }
        }
    }
    pub fn carrier_shadow(&self, pass: &mut DrawList) {
        pass.draw_indexed(self.carrier[3].clone(), 0, 0..1);
    }
    pub fn draw(
        &self,
        pass: &mut DrawList,
        frustum: &Frustum,
        eye: Vec3,
        focal_pixels: f32,
        models: Models,
    ) {
        if let Some(position) = models.aircraft {
            self.aircraft(
                pass,
                models.gear,
                eye.distance(position) < focal_pixels * 0.125,
                models.mounted,
                models.wing_damage,
            );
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
            if eye.distance(p) < focal_pixels * 0.2 {
                let end = if gear == 0. { GEAR } else { JET_PARTS };
                for (part, [_, range]) in (id..).zip(&self.jet[..end]) {
                    pass.draw_indexed(range.clone(), 0, part..part + 1);
                }
                let remaining = STATIONS - usize::from(models.fired.get(i) == Some(&true));
                pass.draw_indexed(self.stores[remaining].clone(), 0, id..id + 1);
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
        for lot in &self.airfield {
            lot.draw(pass, frustum, eye, models.region);
        }
    }
}
