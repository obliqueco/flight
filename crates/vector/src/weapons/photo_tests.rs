use super::{STAGED, STAGED_EFFECTS, stage};
use crate::view::Rig;
use strata_engine::math::{Mat4, Vec3};

#[test]
fn staging_replays_a_frozen_burst_without_advancing_combat() {
    let view = Rig::default().view(Vec3::new(8100., 500., -600.), 1.6, 0, 1.);
    let capture = |time, firing| {
        let mut actors = vec![time, firing];
        for i in 0..STAGED {
            actors.extend([15. * i as f32, 3., -24., 0., 0., 0.4, firing]);
        }
        let mut poses = [0.; STAGED * 16];
        let mut particles = Vec::new();
        let jets = stage(&actors, &view, Vec3::ZERO, &mut poses, &mut particles);
        assert!(jets.iter().all(Option::is_some));
        assert_eq!(jets[0], Some((view.position + Vec3::new(0., 3., -24.), 0.)));
        let model = Mat4::from_cols_slice(&poses);
        assert_eq!(model.transform_point3(Vec3::ZERO), jets[0].unwrap().0);
        assert!(model.transform_vector3(Vec3::X).y < -0.3);
        assert!(particles.len() <= STAGED_EFFECTS);
        assert!(particles.iter().flatten().all(|n| n.is_finite()));
        particles
    };
    let quiet = capture(0.2, 0.);
    assert_eq!(quiet.len(), STAGED * 2);
    let firing = capture(0.2, 1.);
    assert_eq!(
        firing.iter().filter(|p| p[10] == 1.).count(),
        (STAGED + 1) * 12
    );
    assert_ne!(firing, capture(0.205, 1.));
    assert_eq!(firing, capture(0.2, 1.));
}
