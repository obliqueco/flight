"""Build the Kestrel's removable underwing set and export its four station origins."""

from math import cos, pi, sin
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector


root = Path(__file__).resolve().parents[1]
scene = bpy.context.scene


def paint(name, color, roughness, metal):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    bsdf = next(n for n in mat.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    bsdf.inputs["Base Color"].default_value = mat.diffuse_color = (*color, 1)
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Metallic"].default_value = metal
    return mat


class Part:
    def __init__(self):
        self.vertices = []
        self.faces = []
        self.finishes = []

    def skin(self, rings, finishes):
        n = len(rings[0])
        first = len(self.vertices)
        self.faces.append(tuple(range(first, first + n)))
        self.finishes.append(finishes[0])
        for j, ring in enumerate(rings):
            k = len(self.vertices)
            self.vertices.extend(ring)
            if j:
                for i in range(n):
                    a, b = k + i, k + (i + 1) % n
                    self.faces.append((a - n, b - n, b, a))
                    self.finishes.append(finishes[j - 1])
        self.faces.append(tuple(reversed(range(k, k + n))))
        self.finishes.append(finishes[-1])

    def turn(self, profile, n=32):
        circle = [(cos(i * 2 * pi / n), sin(i * 2 * pi / n)) for i in range(n)]
        self.skin([[(x * r, y, z * r) for x, z in circle] for y, r, _ in profile],
                  [m for _, _, m in profile[1:]])

    def plate(self, profile, x, width, finish, angle=0):
        def rotate(u, y, z):
            return (u * cos(angle) + z * sin(angle), y, z * cos(angle) - u * sin(angle))
        self.skin([[rotate(x + t, y, z) for y, z in profile]
                   for t in (-width / 2, width / 2)], [finish])

    def box(self, x, y, z, width, length, height, finish, angle=0):
        self.plate([(y + u * length / 2, z + v * height / 2)
                    for u, v in [(-1, -1), (1, -1), (1, 1), (-1, 1)]],
                   x, width, finish, angle)

    def mesh(self, name):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(self.vertices, [], self.faces)
        palette = list(dict.fromkeys(self.finishes))
        for mat in palette:
            mesh.materials.append(mat)
        for face, mat in zip(mesh.polygons, self.finishes):
            face.material_index = palette.index(mat)
        bm = bmesh.new()
        bm.from_mesh(mesh)
        bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
        bm.to_mesh(mesh)
        bm.free()
        mesh.update()
        for p in mesh.polygons:
            p.use_smooth = True
        mesh.set_sharp_from_angle(angle=pi / 6)
        uv = mesh.uv_layers.new()
        for p in mesh.polygons:
            axis = max(range(3), key=lambda i: abs(p.normal[i]))
            for i in p.loop_indices:
                v = mesh.vertices[mesh.loops[i].vertex_index].co
                uv.data[i].uv = (0.5 + v[(axis + 1) % 3] / 5, 0.5 + v[(axis + 2) % 3] / 5)
        return mesh


def missile():
    m = Part()
    m.turn([
        (-1.71, .035, black), (-1.71, .073, black), (-1.81, .09, black),
        (-1.91, .108, steel), (-1.91, .126, nickel), (-1.87, .13, steel),
        (-1.76, .13, steel), (-1.73, .154, nickel), (-1.69, .16, steel),
        (-1.27, .16, enamel), (-1.25, .16, steel), (-1.18, .16, graphite),
        (-1.16, .16, nickel), (-.86, .16, enamel), (-.79, .16, amber),
        (-.76, .16, enamel), (-.735, .16, amber), (.58, .16, enamel),
        (.6, .16, steel), (.98, .16, enamel), (1.07, .16, amber),
        (1.105, .16, graphite), (1.22, .16, enamel), (1.235, .16, steel),
        (1.37, .154, enamel), (1.54, .137, enamel), (1.68, .114, enamel),
        (1.71, .108, nickel), (1.79, .095, graphite), (1.805, .094, nickel),
        (1.844, .085, glass), (1.884, .062, glass), (1.906, .033, glass),
        (1.912, .009, glass),
    ])
    for i in range(4):
        a = pi * (.25 + i / 2)
        m.plate([(-1.68, .15), (-1.78, .432), (-1.58, .432), (-1.23, .15)],
                0, .035, graphite, a)
        m.plate([(-1.78, .432), (-1.8, .48), (-1.64, .48), (-1.58, .432)],
                0, .035, orange, a)
        m.plate([(-.60, .15), (-.69, .367), (-.44, .367), (.41, .15)],
                0, .027, enamel, a)
        m.plate([(-.69, .367), (-.7, .402), (-.579, .402), (-.44, .367)],
                0, .027, graphite, a)
        m.box(0, -1.48, .16, .057, .44, .035, steel, a)
        m.box(0, -.118, .16, .049, 1.08, .027, steel, a)
        m.box(0, -1.805, .13, .024, .115, .012, nickel, a)
    for side in (-1, 1):
        m.plate([(-1.2, -.022), (-1.15, .022), (.43, .022), (.53, -.022)],
                .164 * side, .021, rail)
        m.box(.161 * side, .8, 0, .007, .21, .059, graphite)
        for j in range(4):
            m.box(.166 * side, .75 + j * .036, 0, .005, .012, .037, enamel)
    return m.mesh("Kite")


def launcher(outer, height):
    m = Part()
    length = .49 if outer else .895
    z = height + (.029 if outer else .009)
    m.plate([(-length, z), (length, z), (length - .06, z - .075),
             (-length + .08, z - .075)], 0, .247, steel)
    m.plate([(-length + .07, z - .045), (length - .05, z - .045),
             (length + .21, .352), (length + .19, .323), (-.76, .323)],
            0, .159, rail)
    m.plate([(-1.06, .332), (.94, .332), (1.118, .258), (1.118, .218),
             (-1.1, .218), (-1.1, .295)], 0, .194, rail)
    m.box(0, -.01, .206, .113, 2.1, .038, black)
    for side in (-1, 1):
        m.box(side * .071, 0, .181, .045, 2.05, .034, steel)
        m.box(side * .098, -.06, .277, .007, 1.79, .041, graphite)
        m.box(side * .102, .654, .277, .006, .115, .046, orange)
        m.plate([(-.4, .379), (-.505, z - .092), (.13, z - .092), (.33, .379)],
                side * .08, .006, steel)
        m.box(side * .085, -.12, .437, .006, .325, .057, graphite)
        for y in (-.66, .42):
            m.box(side * .079, y, .188, .058, .147, .092, nickel)
            m.box(side * .105, y, .272, .023, .055, .055, nickel)
        for j in range(5):
            m.box(side * .089, -.237 + j * .057, .436, .004, .023, .04, rail)
    return m.mesh("Launcher." + ("Outer" if outer else "Inner"))


def build():
    stores = bpy.data.collections.new("Underwing")
    scene.collection.children.link(stores)
    body = missile()
    for outer, x, y, h in [(True, 4.98, -1.945, .67), (False, 3.68, -1.035, .76)]:
        mount = launcher(outer, h)
        for sign, side in [(-1, "L"), (1, "R")]:
            suffix = (".Outer." if outer else ".Inner.") + side
            for name, mesh in [("Kite", body), ("Launcher", mount)]:
                obj = bpy.data.objects.new(name + suffix, mesh)
                obj.location = (sign * x, y, -h)
                stores.objects.link(obj)
    camera = bpy.data.objects.new("Stores", bpy.data.cameras.new("Stores"))
    bpy.data.collections["Studio"].objects.link(camera)
    camera.location = (14, 22, -10)
    camera.rotation_euler = (Vector((0, .6, 0)) - camera.location).to_track_quat("-Z", "Y").to_euler()
    camera.data.lens = 51
    scene.camera = camera
    scene.frame_set(1)
    return stores


stores = bpy.data.collections.get("Underwing")
if not stores:
    enamel = paint("Kite / Porcelain", (.74, .805, .815), .34, .17)
    amber = paint("Kite / Amber", (1., .44, .014), .32, .08)
    orange = paint("Kite / Signal", (.94, .066, .012), .32, .13)
    glass = paint("Kite / Optical", (.014, .085, .094), .107, .58)
    graphite = paint("Kite / Graphite", (.046, .065, .091), .35, .48)
    rail = paint("Kite / Gull grey", (.295, .36, .427), .38, .26)
    steel = bpy.data.materials["Forged steel"]
    nickel = bpy.data.materials["Polished piston"]
    black = bpy.data.materials["Seal"]
    stores = build()

bpy.ops.export_scene.gltf(
    filepath=str(root / "crates/vector/assets" / "stores.glb"),
    collection=stores.name,
    use_active_scene=True,
    export_tangents=True,
    export_animations=False,
)
