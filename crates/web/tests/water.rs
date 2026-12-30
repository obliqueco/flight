use naga::{
    front::wgsl,
    valid::{Capabilities, ValidationFlags, Validator},
};

#[test]
fn water_stages_match_their_compiled_bindings() {
    let shader = vector_game::shader();
    let module = wgsl::parse_str(shader.source).unwrap();
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .unwrap();
    assert_eq!(shader.stages.len(), module.entry_points.len());
    for (i, entry) in module.entry_points.iter().enumerate() {
        let uses = info.get_entry_point(i);
        let mut mask = 0u64;
        for (id, global) in module.global_variables.iter() {
            if let Some(binding) = &global.binding
                && !uses[id].is_empty()
            {
                assert_eq!(binding.group, 0);
                mask |= 1 << binding.binding;
            }
        }
        assert_eq!(shader.bindings(&entry.name), mask, "{}", entry.name);
    }
    assert_ne!(shader.bindings("simulate_water") & 1, 0);
    for stage in ["fragment_bounds", "water_grid", "rain_contact_bounds"] {
        assert_ne!(shader.bindings(stage) & (1 << 28), 0, "{stage}");
    }
}
