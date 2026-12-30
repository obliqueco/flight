fn main() {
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
            "fn background(v:Ray)->ScenePixel{",
            concat!(
                "fn background(v:Ray)->ScenePixel{",
                include_str!("src/sandbox.wgsl")
            ),
        ),
    ] {
        assert_eq!(
            source.matches(original).count(),
            1,
            "Strata changed: {original}"
        );
        source = source.replace(original, replacement);
    }
    let module = naga::front::wgsl::parse_str(&source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    std::fs::write(path, source).unwrap();
}
