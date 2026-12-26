//! Temperature of the metal around the exhaust, relative to its full
//! afterburner equilibrium. Radiation scales with the fourth power, so white
//! metal dims quickly while dull red lingers.
const IDLE_RPM: f32 = 0.55;
const RATE: f32 = 0.13;
const COLD: f32 = 0.2;
const IDLE: f32 = 0.46;
const DRY: f32 = 0.22;
const BURNER: f32 = 0.32;
/// Thrust in newtons that rules out a high-power start.
const TRIM_THRUST: f32 = 26000.;

#[derive(Clone, Copy)]
pub struct Heat(pub f32);

impl Default for Heat {
    fn default() -> Self {
        Self(COLD)
    }
}

fn dry_power(rpm: f32) -> f32 {
    ((rpm - IDLE_RPM) / (1. - IDLE_RPM)).clamp(0., 1.)
}

fn equilibrium(dry: f32, burner: f32) -> f32 {
    IDLE + DRY * dry + BURNER * burner.clamp(0., 1.)
}

impl Heat {
    /// Ground trim reports full RPM at idle for its first sample, so bound the
    /// starting temperature by thrust as well.
    pub fn settle(&mut self, rpm: f32, burner: f32, thrust: f32) {
        let dry = dry_power(rpm).min((thrust / TRIM_THRUST).clamp(0., 1.));
        self.0 = equilibrium(dry, burner);
    }

    pub fn advance(&mut self, dt: f32, rpm: f32, burner: f32) {
        self.approach(dt, equilibrium(dry_power(rpm), burner));
    }

    pub fn shut_down(&mut self, dt: f32) {
        self.approach(dt, COLD);
    }

    fn approach(&mut self, dt: f32, target: f32) {
        self.0 += RATE * (target.powi(4) - self.0.powi(4)) * dt;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(heat: &mut Heat, seconds: u32, rpm: f32, burner: f32) {
        for _ in 0..seconds * 120 {
            heat.advance(1. / 120., rpm, burner);
        }
    }

    #[test]
    fn heats_gradually_and_settles_by_thrust() {
        let mut heat = Heat::default();
        heat.settle(1., 0., 1000.);
        assert!(heat.0 < 0.48);
        run(&mut heat, 1, 1., 1.);
        assert!(heat.0 > 0.55 && heat.0 < 0.7);
        run(&mut heat, 9, 1., 1.);
        assert!(heat.0 > 0.95);
        let mut levels = [(1., 1.), (1., 0.5), (1., 0.), (0.75, 0.)].map(|(rpm, burner)| {
            let mut heat = heat;
            run(&mut heat, 120, rpm, burner);
            assert!((heat.0 - equilibrium(dry_power(rpm), burner)).abs() < 0.03);
            heat.0
        });
        levels.reverse();
        assert!(levels.is_sorted());
    }

    #[test]
    fn white_metal_dims_faster_than_red() {
        let mut heat = Heat(1.);
        run(&mut heat, 3, 0.55, 0.);
        let first = 1. - heat.0;
        let hot = heat.0;
        run(&mut heat, 3, 0.55, 0.);
        assert!(hot > 0.7 && first > 2. * (hot - heat.0));
        run(&mut heat, 6, 0.55, 0.);
        assert!(heat.0 > 0.52);
        for _ in 0..600 {
            heat.shut_down(0.1);
        }
        assert!(heat.0 > COLD && heat.0 < IDLE);
    }
}
