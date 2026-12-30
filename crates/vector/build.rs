fn select_water_kernel(text: &str) -> String {
    for name in ["simulate_water", "integrate_waves"] {
        assert_eq!(text.matches(name).count(), 1, "Strata changed: {name}");
    }
    text.replace("simulate_water", "strata_water_kernel")
        .replace("integrate_waves", "simulate_water")
}

fn main() {
    println!("cargo:rerun-if-changed=src/sandbox.wgsl");
    strata_engine::render::shaders::compile("src/shaders");
    let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("scene.wgsl");
    let mut source = std::fs::read_to_string(&path).unwrap();
    for (original, replacement) in [
        (
            "fn foliage(v:Leaf)->LeafPixel{",
            "fn foliage(v:Leaf)->LeafPixel{if(f.scene.wheels.w<0.){discard;}",
        ),
        (
            "fn rocks(v:RockLeaf)->ScenePixel{",
            "fn rocks(v:RockLeaf)->ScenePixel{if(f.scene.wheels.w<0.){discard;}",
        ),
        (
            "let lod=log2(max(.25,footprint)*1024./period);",
            concat!(
                "let distance_fade=smoothstep(2200.,8400.,radius);",
                "let lod=log2(max(.25,footprint)*1024./period)+1.8*distance_fade;"
            ),
        ),
        (
            "let relief_strength=mix(.2,.84,rock);",
            "let relief_strength=mix(.2,.84,rock)*(1.-.78*distance_fade);",
        ),
        (
            "return mix(lit,vec3f(.148,.285,.54)*skylight(altitude),haze);",
            "return mix(lit,vec3f(.148,.285,.54)*skylight(altitude),mix(haze,1.,.135*distance_fade));",
        ),
        (
            "fn background(v:Ray)->ScenePixel{",
            concat!(
                "fn background(v:Ray)->ScenePixel{",
                include_str!("src/sandbox.wgsl")
            ),
        ),
        (
            "let p=round(f.eye.xz)+grid+sign(grid)*((exp(.035*outer)-1.)/.035-outer);",
            "let p=water_grid_point(grid,outer);",
        ),
        ("fn sea_color(", "fn strata_sea_color("),
        ("fn water_surface(", "fn sea_color("),
        ("fn ripples(", "fn strata_ripples("),
        ("fn puddle_ripples(", "fn ripples("),
        ("let swell=swell_surface(p);", "let swell=local_swell(p);"),
        (
            "return WaterVertex(f.vp*vec4f(world,1.),world,state);",
            concat!(
                "let offset=world.xz-f.eye.xz;",
                "world.y=min(world.y,f.eye.y-.13+1.8*dot(offset,offset));",
                "return WaterVertex(f.vp*vec4f(world,1.),world,state);"
            ),
        ),
        (
            "return ScenePixel(vec4f(composite(rgb,uv,length(ray)),0.),1./v.clip.w);",
            concat!(
                "let moving=max(.18*f.sky.y,.09*saturate(v.state.z))*(1.-smoothstep(6.,41.,length(ray)));",
                "return ScenePixel(vec4f(composite(rgb,uv,length(ray)),-moving),1./v.clip.w);"
            ),
        ),
        ("saturate(2.*sample.a)", "saturate(2.*abs(sample.a))"),
    ] {
        assert_eq!(
            source.matches(original).count(),
            1,
            "Strata changed: {original}"
        );
        source = source.replace(original, replacement);
    }
    let descriptor = path.with_file_name("shader.rs");
    let original = std::fs::read_to_string(&descriptor).unwrap();
    std::fs::write(descriptor, select_water_kernel(&original)).unwrap();
    std::fs::write(path, select_water_kernel(&source)).unwrap();
}
