"""Run in Blender with fighter.blend open. Export the internal wing assembly."""
import bpy
from math import cos, sin, tau
from mathutils import Vector
from pathlib import Path

root = Path(__file__).resolve().parents[1]
name = 'Kestrel wing structure'
assembly = bpy.data.collections.get(name)
if not assembly:
    assembly = bpy.data.collections.new(name)
    bpy.context.scene.collection.children.link(assembly)
for obj in list(assembly.objects):
    if obj.get('wing_generator'):
        bpy.data.objects.remove(obj, do_unlink=True)

def finish(label, color, metallic):
    mat = bpy.data.materials.get(label) or bpy.data.materials.new(label)
    mat.use_nodes = True
    shader = next(n for n in mat.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
    shader.inputs['Base Color'].default_value = (*color, 1)
    shader.inputs['Metallic'].default_value = metallic
    shader.inputs['Roughness'].default_value = .43
    mat.diffuse_color = (*color, 1)
    return mat

metal = finish('Wing box alloy', (.39,.44,.45), .78)
primer = finish('Rib primer', (.21,.26,.12), .38)
lines = [finish('Power loom', (.86,.16,.025), .1), finish('Return hose', (.03,.04,.055), .2),
         finish('Hydraulic feed', (.62,.55,.31), .7)]

def tube(a, b, radius, mat, sides=8):
    axis = (b-a).normalized()
    u = axis.cross(Vector((0,0,1))).normalized()
    v = axis.cross(u)
    base = len(vertices)
    for end in [a,b]:
        for k in range(sides):
            angle = (k+.5)*tau/sides
            vertices.append(end + radius*(cos(angle)*u+sin(angle)*v))
    for k in range(sides):
        i,j = base+k,base+(k+1)%sides
        faces.append((i,j,j+sides,i+sides))
        materials.append(mat)

for side, sign in [('L',-1), ('R',1)]:
    wing = bpy.data.objects['Wing.'+side]
    sections = sorted(set(abs(v.co.x) for v in wing.data.vertices))
    def point(x, t, height=0):
        section = [v.co for v in wing.data.vertices if abs(v.co.x)==x]
        front = max(v.y for v in section)
        back = min(v.y for v in section)
        mid = (max(v.z for v in section)+min(v.z for v in section))/2
        return Vector((sign*x,front+(back-front)*t,mid+height))
    for label, stations in [('Root',sections[:4]), ('Box',sections[3:])]:
        vertices, faces, materials = [], [], []
        for x,y in zip(stations,stations[1:]):
            r = .075 if y < 4 else .044
            for t in [.21,.72]:
                tube(point(x,t),point(y,t),r,metal,4)
            tube(point(x,.1),point(x,.91),r*.84,primer,4)
            tube(point(x,.21),point(y,.72),.023,metal,4)
            for i,mat in enumerate(lines):
                t = .43+i*.044
                a,b = point(x,t,.032),point(y,t,.032)
                mid = (a+b)*.5+Vector((0,.024,-.021))
                tube(a,mid,.014,mat)
                tube(mid,b,.014,mat)
                tube(a,a.lerp(mid,.13),.021,metal)
                if label=='Root' and y==stations[-1]:
                    tube(b,b+Vector((sign*(.14+i*.06),.04*i,-.035*i)),.014,mat)
        mesh = bpy.data.meshes.new(label+'.'+side)
        mesh.from_pydata(vertices,[],faces)
        for mat in [metal,primer,*lines]:
            mesh.materials.append(mat)
        uv = mesh.uv_layers.new()
        for poly,mat in zip(mesh.polygons,materials):
            poly.material_index = mesh.materials.find(mat.name)
            for index,xy in zip(poly.loop_indices,[(0,0),(1,0),(1,1),(0,1)]):
                uv.data[index].uv = xy
        mesh.update()
        obj = bpy.data.objects.new(label+'.'+side,mesh)
        obj['wing_generator'] = True
        assembly.objects.link(obj)
bpy.ops.export_scene.gltf(filepath=str(root/'crates/vector/assets/structure.glb'),collection=assembly.name,
                          use_active_scene=True,export_tangents=True,export_animations=False)
print([(o.name,len(o.data.polygons)) for o in assembly.objects])
