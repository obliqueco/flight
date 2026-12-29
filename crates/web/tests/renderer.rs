use naga::{
    TypeInner,
    front::wgsl,
    valid::{Capabilities, ValidationFlags, Validator},
};
use strata_engine::{
    math::Vec2,
    render::{Frame, Renderer, Viewport, view::GLOBAL_BYTES},
};
use vector_game::{Game, Textures};

struct Recorder {
    frames: usize,
    material_floats: usize,
    indices: usize,
}

impl Renderer for Recorder {
    fn resize(&mut self, _: u32, _: u32, _: bool) {}
    fn detail_layers(&self) -> u32 {
        0
    }

    fn render(&mut self, frame: Frame<'_>) -> bool {
        assert_eq!(frame.materials.len(), self.material_floats);
        assert!(frame.materials.iter().all(|x| x.is_finite()));
        assert_eq!(frame.plan.rendered, (1280, 720));
        assert!(frame.plan.view_projection.is_finite());
        assert!(!frame.draws.opaque.batches.is_empty());
        for list in [
            &frame.draws.opaque,
            &frame.draws.land,
            &frame.draws.reflected_land,
            &frame.draws.reflected,
            &frame.draws.shadow,
            &frame.draws.static_shadow,
        ] {
            for command in &list.batches {
                assert!(command.indices.end as usize <= self.indices);
                assert!(!command.instances.is_empty());
            }
        }
        self.frames += 1;
        true
    }
}

#[test]
fn webgpu_scene_contract_and_headless_game() {
    let textures = Textures {
        materials: &[],
        jet_materials: &[],
        deck_paint: &[],
        deck_materials: &[],
        hull_materials: &[],
        fittings: &[],
    };
    let mut game = Game::new(
        Viewport::new(1280, 720, false),
        Vec2::splat(0.312),
        &[],
        textures,
        |scene| {
            assert_eq!(scene.shader.material_floats, scene.material_floats);
            let shader = wgsl::parse_str(scene.shader.source)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(scene.shader.source)));
            Validator::new(ValidationFlags::all(), Capabilities::empty())
                .validate(&shader)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(scene.shader.source)));
            let globals = shader
                .global_variables
                .iter()
                .map(|(_, value)| value)
                .find(|value| value.name.as_deref() == Some("f"))
                .unwrap();
            let TypeInner::Struct { members, span } = &shader.types[globals.ty].inner else {
                panic!()
            };
            let suffix = members.last().unwrap();
            assert_eq!(suffix.name.as_deref(), Some("scene"));
            assert_eq!(suffix.offset as usize, GLOBAL_BYTES);
            assert_eq!(*span as usize, GLOBAL_BYTES + scene.material_floats * 4);
            Ok(Recorder {
                frames: 0,
                material_floats: scene.material_floats,
                indices: scene.geometry.indices.len(),
            })
        },
    )
    .unwrap();
    game.reset(0., 0.);
    game.showcase(3, false);
    for _ in 0..4 {
        game.showcase_frame(1. / 60., false);
    }
    assert_eq!(game.renderer.frames, 4);
}
