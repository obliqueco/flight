use crate::visibility::Frustum;
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_4, PI, TAU};
use strata_engine::math::{DVec3, Quat, Vec3};

const SEPARATION: f32 = 13.8 * FRAC_PI_4;
const WATER_YIELD: f32 = 1.24;
const HEATING_VALUE: f32 = 43.0e6;
const MAX_AGE: f32 = 45.;
pub const MAX_PARTICLES: usize = 12_000;
pub type Billboard = [f32; 12];

#[derive(Clone, Copy)]
struct Air {
    kelvin: f32,
    pascals: f32,
    humidity: f32,
}

fn water_pressure(k: f32) -> f32 {
    let log = k.ln();
    (54.842_762 - 6763.22 / k - 4.21 * log
        + 0.000367 * k
        + (0.0415 * (k - 218.8)).tanh() * (53.878 - 1331.22 / k - 9.44523 * log + 0.014025 * k))
        .exp()
}

fn ice_pressure(k: f32) -> f32 {
    (9.550426 - 5723.265 / k + 3.53068 * k.ln() - 0.00728332 * k).exp()
}

impl Air {
    fn freezing_onset(self, efficiency: f32) -> Option<f32> {
        let g = WATER_YIELD * 1004. * self.pascals / (0.622 * HEATING_VALUE * (1. - efficiency));
        if g <= 0.053 || self.kelvin >= 235. {
            return None;
        }
        let log = (g - 0.053).ln();
        let tangent = 226.69 + 9.43 * log + 0.72 * log * log;
        let vapor = self.humidity * water_pressure(self.kelvin);
        let saturated = |k| vapor + g * (k - self.kelvin) >= water_pressure(k);
        if self.kelvin >= tangent || !saturated(tangent) {
            return None;
        }
        if tangent >= 235. || saturated(235.) {
            return Some(235.);
        }
        let (mut low, mut high) = (tangent, 235.);
        for _ in 0..10 {
            let mid = (low + high) * 0.5;
            if saturated(mid) {
                low = mid;
            } else {
                high = mid;
            }
        }
        Some(low)
    }

    fn tip_condensation(self, circulation: f32) -> f32 {
        let swirl = circulation / (TAU * 0.28);
        let ratio = (1. - swirl.powi(2) / (287.05 * self.kelvin)).max(0.65);
        let cooled = self.kelvin * ratio.powf(2. / 7.);
        let saturation =
            self.humidity * water_pressure(self.kelvin) * ratio / water_pressure(cooled);
        ((saturation - 1.) * 2.4).clamp(0., 1.)
    }
}

#[derive(Clone, Copy)]
struct Ice {
    air: Air,
    fuel_per_m: f32,
    heat: f32,
    vapor: f32,
    onset: f32,
}

impl Ice {
    fn new(air: Air, efficiency: f32, fuel_per_m: f32) -> Option<Self> {
        if fuel_per_m <= 0. {
            return None;
        }
        let onset = air.freezing_onset(efficiency)?;
        Some(Self {
            air,
            fuel_per_m,
            heat: HEATING_VALUE * (1. - efficiency) / 1004.,
            vapor: air.humidity * water_pressure(air.kelvin),
            onset,
        })
    }

    fn properties(self, age: f32) -> Option<(f32, f32)> {
        let dilution = 7000. * age.max(0.006).powf(0.8);
        let temperature = self.air.kelvin + self.heat / dilution;
        if temperature >= self.onset {
            return None;
        }
        let excess = 0.622 * (self.vapor - ice_pressure(temperature)) / self.air.pascals;
        let yield_ice = WATER_YIELD + dilution * excess;
        if yield_ice <= 0. {
            return None;
        }
        let density = self.air.pascals / (287.05 * self.air.kelvin);
        let radius = (self.fuel_per_m * dilution / (PI * density)).sqrt();
        let crystal = 1.25e-6 * (yield_ice / WATER_YIELD).cbrt();
        let extinction = 1.5 / (917. * crystal);
        let mass = yield_ice * self.fuel_per_m;
        let formed = ((self.onset - temperature) / 6.).min(1.);
        Some((radius, formed * extinction * mass / (PI.sqrt() * radius)))
    }
}

fn humidity(p: Vec3) -> f32 {
    let bands = (p.x * 0.00052 + p.z * 0.00034).cos() * (p.z * 0.00019).cos();
    let marine = 0.37 * (-p.y.max(0.) / 2900.).exp();
    let cirrus = 0.20 * (-((p.y - 10900.) / 1600.).powi(2)).exp();
    0.43 + marine + cirrus + 0.095 * bands
}

pub struct Emission {
    pub body: Quat,
    pub velocity: Vec3,
    pub altitude: f32,
    pub speed: f32,
    pub kelvin: f32,
    pub pascals: f32,
    pub fuel: f32,
    pub thrust: f32,
    pub lift: f32,
    pub updraft: f32,
}

struct Pair {
    origin: DVec3,
    born: f64,
    right: Vec3,
    drift: Vec3,
    segment: Vec3,
    strength: f32,
    ice: Option<Ice>,
    lifetime: f32,
}

#[derive(Default)]
pub struct Wake {
    clock: f64,
    position: DVec3,
    velocity: Vec3,
    step: f32,
    spacing: f32,
    history: VecDeque<Pair>,
}

impl Wake {
    pub fn advance(&mut self, dt: f32, e: Emission) {
        self.clock += f64::from(dt);
        self.velocity = e.velocity;
        self.step = dt;
        self.position += e.velocity.as_dvec3() * f64::from(dt);
        self.position.y = f64::from(e.altitude);
        while self.history.front().is_some_and(|p| {
            self.clock - p.born > f64::from(p.lifetime) || self.history.len() >= MAX_PARTICLES / 2
        }) {
            self.history.pop_front();
        }
        if dt == 0. || e.speed < 15. {
            return;
        }
        let air = Air {
            kelvin: e.kelvin,
            pascals: e.pascals,
            humidity: humidity(self.position.as_vec3()),
        };
        let rho = e.pascals / (287.05 * e.kelvin);
        let circulation = e.lift / (rho * e.speed * SEPARATION);
        let drift = Vec3::Y * e.updraft - e.body * Vec3::Y * (circulation / (TAU * SEPARATION));
        let travel = e.speed * dt;
        self.spacing += travel;
        let efficiency = (e.thrust * e.speed / (e.fuel.max(0.001) * HEATING_VALUE)).clamp(0., 0.5);
        let ice = Ice::new(air, efficiency, 0.5 * e.fuel / e.speed);
        let (mount, strength, lifetime, spacing) = if ice.is_some() {
            if self.spacing < 3.5 {
                return;
            }
            (Vec3::Z * 7., 1., MAX_AGE, self.spacing.min(3.5 + travel))
        } else {
            self.spacing = 0.;
            let vapor = air.tip_condensation(circulation);
            if vapor <= 0. || e.kelvin < 235. {
                return;
            }
            (Vec3::new(0., 0.1, 3.15), vapor, 0.18 + 0.45 * vapor, travel)
        };
        self.spacing = 0.;
        self.history.push_back(Pair {
            origin: self.position + (e.body * mount).as_dvec3(),
            born: self.clock,
            right: e.body * Vec3::X,
            drift,
            segment: e.velocity.normalize_or_zero() * spacing,
            strength,
            ice,
            lifetime,
        });
    }

    pub fn particles(&self, fraction: f32, eye: Vec3, look: Vec3, output: &mut Vec<Billboard>) {
        self.visible_particles(fraction, eye, look, None, None, output);
    }

    pub fn visible_particles(
        &self,
        fraction: f32,
        eye: Vec3,
        look: Vec3,
        frustum: Option<&Frustum>,
        rotation: Option<Quat>,
        output: &mut Vec<Billboard>,
    ) {
        output.clear();
        let lag = self.step * (1. - fraction.clamp(0., 1.));
        for pair in &self.history {
            let age = (self.clock - pair.born) as f32 - lag;
            if age < 0. || age >= pair.lifetime {
                continue;
            }
            let t = age / pair.lifetime;
            let (offset, radius, depth) = if let Some(ice) = pair.ice {
                let Some((radius, depth)) = ice.properties(age) else {
                    continue;
                };
                let spread = 1.04 + (0.5 * SEPARATION - 1.04) * (1. - (-age * 0.5).exp());
                (spread, radius, depth * (5. - 5. * t).min(1.))
            } else {
                (
                    6.74 - 0.6 * t,
                    0.14 + 0.42 * t,
                    pair.strength * 0.38 * (1. - t).powi(2),
                )
            };
            let center = (pair.origin - self.position).as_vec3()
                + self.velocity * lag
                + pair.drift * (18. * (1. - (-age / 18.).exp()));
            let axis = pair.segment * 1.15;
            let (center, right, axis) = match rotation {
                Some(q) => (q * center, q * pair.right, q * axis),
                None => (center, pair.right, axis),
            };
            let bound = (axis.length_squared() + 2. * radius * radius).sqrt() + 0.46 * radius;
            for side in [-1., 1.] {
                let pos = center + right * side * offset;
                let distance = (pos - eye).dot(look);
                if !(0.5..=18000.).contains(&distance)
                    || frustum.is_some_and(|f| !f.sphere(pos, bound))
                {
                    continue;
                }
                let seed = (pair.born * 37.7).fract() as f32 + side;
                output.push([
                    pos.x,
                    pos.y,
                    pos.z,
                    radius,
                    axis.x,
                    axis.y,
                    axis.z,
                    depth,
                    seed,
                    age,
                    f32::from(pair.ice.is_some()),
                    distance,
                ]);
            }
        }
        output.sort_unstable_by(|a, b| b[11].total_cmp(&a[11]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formation_and_persistence_are_distinct() {
        let air = Air {
            kelvin: 217.,
            pascals: 22800.,
            humidity: 0.72,
        };
        assert!(air.freezing_onset(0.3).is_some());
        assert!(air.humidity * water_pressure(air.kelvin) > ice_pressure(air.kelvin));
        let dry = Air {
            humidity: 0.3,
            ..air
        };
        assert!(dry.freezing_onset(0.3).is_some());
        assert!(dry.humidity * water_pressure(dry.kelvin) < ice_pressure(dry.kelvin));
        let plume = Ice::new(air, 0.3, 0.00055).unwrap();
        assert!(plume.properties(0.08).is_none());
        assert!(plume.properties(1.).unwrap().0 < plume.properties(30.).unwrap().0);
        assert!(
            Ice::new(dry, 0.3, 0.00055)
                .unwrap()
                .properties(30.)
                .is_none()
        );
        assert!(Ice::new(air, 0.3, 0.).is_none());
        let warm = Air {
            kelvin: 236.,
            ..air
        };
        assert!(warm.freezing_onset(0.3).is_none());
        let coast = Air {
            kelvin: 286.,
            pascals: 98400.,
            humidity: 0.85,
        };
        assert!(coast.freezing_onset(0.3).is_none());
        assert_eq!(coast.tip_condensation(34.), 0.);
        assert!(coast.tip_condensation(190.) > 0.5);
    }

    #[test]
    fn cruise_wake_has_a_gap_drifts_sinks_and_survives_a_map_crossing() {
        let mut wake = Wake::default();
        let mut points = Vec::new();
        for i in 0..3900 {
            wake.advance(
                1. / 120.,
                Emission {
                    body: Quat::IDENTITY,
                    velocity: Vec3::NEG_Z * 267.5,
                    altitude: 10973.,
                    speed: 267.5,
                    kelvin: 217.,
                    pascals: 22800.,
                    fuel: if i < 120 { 0.295 } else { 0. },
                    thrust: 14442.,
                    lift: 90600.,
                    updraft: 0.,
                },
            );
            if i == 119 {
                wake.particles(1., Vec3::ZERO, Vec3::Z, &mut points);
                assert!(!points.is_empty());
                assert!(
                    points
                        .iter()
                        .all(|p| p[2] > 30. && p[2] < 280. && p[7] > 0.)
                );
            }
        }
        wake.particles(1., Vec3::ZERO, Vec3::Z, &mut points);
        assert!(!points.is_empty());
        assert!(points.iter().all(|p| p[2] > 8300. && p[1] < -5.));
        assert!(points.len() <= MAX_PARTICLES);
    }
}
