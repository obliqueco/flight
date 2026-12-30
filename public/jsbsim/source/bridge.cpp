// Thin C ABI for a single JSBSim aircraft per WebAssembly instance.
#include "FGFDMExec.h"
#include "initialization/FGInitialCondition.h"
#include "initialization/FGTrim.h"
#include "models/FGAerodynamics.h"
#include "models/FGAtmosphere.h"
#include "models/FGAuxiliary.h"
#include "models/FGFCS.h"
#include "models/FGGroundReactions.h"
#include "models/FGMassBalance.h"
#include "models/FGPropagate.h"
#include "models/FGPropulsion.h"
#include "models/atmosphere/FGWinds.h"
#include "models/propulsion/FGEngine.h"
#include "models/propulsion/FGTank.h"
#include "models/propulsion/FGTurbine.h"
#include <algorithm>
#include <cmath>
#include <cstdlib>
#include <emscripten.h>
#include <memory>

using namespace JSBSim;
static std::unique_ptr<FGFDMExec> sim;
static double lowSpeedTrim;
enum class Ignition { Normal, Flameout, Relighting };
static Ignition ignitions[2];

static void updateIgnition(int side, bool failed) {
  auto &ignition = ignitions[side];
  auto &engine = static_cast<FGTurbine &>(*sim->GetPropulsion()->GetEngine(side));
  const double pressurePa = sim->GetAtmosphere()->GetPressure() * 47.880259;
  if (failed || pressurePa < 7200.) {
    ignition = Ignition::Flameout;
    engine.SetStarter(false);
    engine.SetCutoff(true);
  } else if (ignition == Ignition::Flameout && pressurePa >= 12000.) {
    ignition = Ignition::Relighting;
  }
  if (ignition == Ignition::Relighting) {
    if (engine.GetRunning()) {
      ignition = Ignition::Normal;
    } else {
      engine.SetStarter(true);
      engine.SetCutoff(engine.GetN2() <= 15.);
    }
  }
}

static const double *sample() {
  auto p = sim->GetPropagate();
  auto a = sim->GetAuxiliary();
  // Convert local NED velocities from ft/s to m/s, ASL in metres, attitude in
  // radians.
  static double state[43];
  state[0] = p->GetVel(2) * 0.3048;
  state[1] = p->GetVel(1) * 0.3048;
  state[2] = p->GetAltitudeASLmeters();
  state[3] = p->GetEuler(3);
  state[4] = p->GetEuler(2);
  state[5] = p->GetEuler(1);
  state[6] = a->GetVtrueKTS();
  state[7] = std::max(sim->GetFCS()->GetThrottleCmd(0), sim->GetFCS()->GetThrottleCmd(1));
  state[8] = sim->GetPropulsion()->GetEngine(0)->GetThrust() + sim->GetPropulsion()->GetEngine(1)->GetThrust();
  state[9] = a->Getalpha();
  state[10] = a->Getbeta();
  state[11] = a->GetNz();
  auto controls = sim->GetFCS();
  auto winds = sim->GetWinds();
  state[12] = -p->GetVel(3) * 0.3048;
  state[13] = winds->GetTotalWindNED(1) * 0.3048;
  state[14] = winds->GetTotalWindNED(2) * 0.3048;
  state[15] = -winds->GetTotalWindNED(3) * 0.3048;
  state[16] = sim->GetAerodynamics()->GetvFw(3); // lift and drag in lbf
  state[17] = sim->GetAerodynamics()->GetvFw(1);
  state[18] = sim->GetPropertyValue("fcs/flaperon-mix-rad");
  state[19] = controls->GetDaLPos();
  state[20] = controls->GetDePos();
  state[21] = controls->GetDrPos();
  state[22] = controls->GetDsbPos();
  state[23] = sim->GetPropertyValue("fcs/lef-pos-rad");
  state[24] = a->Getqbar() * 47.880259; // psf to Pa
  const auto &engine = static_cast<const FGTurbine &>(*sim->GetPropulsion()->GetEngine(0));
  const auto &right = static_cast<const FGTurbine &>(*sim->GetPropulsion()->GetEngine(1));
  state[25] = std::max(engine.GetN2(), right.GetN2());
  state[26] = sim->GetAtmosphere()->GetTemperature() / 1.8;
  state[27] = sim->GetAtmosphere()->GetPressure() * 47.880259;
  state[28] = (engine.GetFuelFlowRate() + right.GetFuelFlowRate()) * 0.45359237;
  state[29] = engine.GetAugmentation() || right.GetAugmentation() ? 1 : 0;
  state[30] = controls->GetGearPos();
  auto ground = sim->GetGroundReactions();
  for (int i = 0; i < 3; ++i) {
    auto leg = ground->GetGearUnit(i);
    state[31 + i] = leg->GetCompLen() * 0.3048;
    state[34 + i] = leg->GetWheelRollVel() * 0.3048;
  }
  state[37] = ground->GetGearUnit(0)->GetSteerAngleDeg() * (M_PI / 180.);
  state[38] = ground->GetWOW();
  state[39] = static_cast<int>(std::min(ignitions[0], ignitions[1]));
  state[40] = engine.GetThrust();
  state[41] = right.GetThrust();
  state[42] = sim->GetPropulsion()->GetTanksWeight() * 0.45359237;
  return state;
}

extern "C" EMSCRIPTEN_KEEPALIVE const double *telemetry() {
  auto controls = sim->GetFCS();
  auto aero = sim->GetAerodynamics();
  const auto &windToBody = sim->GetAuxiliary()->GetTw2b();
  const auto &rates = sim->GetPropagate()->GetPQR();
  const auto &cg = sim->GetMassBalance()->GetXYZcg();
  const auto &thrust = sim->GetPropulsion()->GetForces();
  static double data[23];
  data[0] = sim->GetAuxiliary()->GetMach();
  data[1] = controls->GetDaRPos();
  data[2] = controls->GetDaCmd();
  data[3] = -controls->GetDeCmd();
  data[4] = -controls->GetDrCmd();
  for (int i = 0; i < 3; ++i) {
    const int axis = i + 1;
    data[5 + i] = rates(axis);
    data[8 + i] = aero->GetMoments(axis);
    data[11 + i] = cg(axis);
    data[14 + i] = -windToBody(axis, 3) * aero->GetvFw(3);
    data[17 + i] = -windToBody(axis, 1) * aero->GetvFw(1);
    data[20 + i] = thrust(axis);
  }
  return data;
}

extern "C" EMSCRIPTEN_KEEPALIVE const double *
reset(double dt, double wind20, int severity, double north, double east,
      double altitude_ft, double speed_kts, double heading_deg,
      double field_m, int gear_down, double path_deg) {
  setenv("JSBSIM_DEBUG", "0", 1);
  sim = std::make_unique<FGFDMExec>();
  ignitions[0] = ignitions[1] = Ignition::Normal;
  sim->Setdt(dt);
  if (!sim->LoadModel("f16"))
    return nullptr;
  sim->GetIC()->SetTerrainElevationFtIC(field_m / 0.3048);
  sim->GetIC()->SetAltitudeASLFtIC(altitude_ft);
  sim->GetIC()->SetPsiDegIC(heading_deg);
  sim->GetIC()->SetVtrueKtsIC(speed_kts);
  sim->GetIC()->SetFlightPathAngleDegIC(path_deg);
  sim->GetFCS()->SetDfCmd(-1); // automatic trailing-edge flaps
  sim->GetFCS()->SetGearCmd(gear_down);
  sim->GetFCS()->SetGearPos(gear_down);
  const bool parked = speed_kts == 0;
  const bool final = gear_down && !parked;
  lowSpeedTrim = final ? -0.19 : parked ? -0.12 : 0.;
  sim->GetFCS()->SetLBrake(parked);
  sim->GetFCS()->SetRBrake(parked);
  sim->GetPropulsion()->InitRunning(-1);
  if (final) {
    sim->GetIC()->SetAlphaDegIC(6.8);
    sim->GetFCS()->SetPitchTrimCmd(lowSpeedTrim);
    sim->GetFCS()->SetThrottleCmd(0, 0.18);
    sim->GetFCS()->SetThrottleCmd(1, 0.18);
    sim->SetTrimStatus(true);
  }
  if (!sim->RunIC())
    return nullptr;
  if (final) {
    sim->GetPropulsion()->GetSteadyState();
    sim->SetTrimStatus(false);
  } else {
    sim->DoTrim(parked ? tGround : tLongitudinal);
    if (parked) sim->GetFCS()->SetPitchTrimCmd(lowSpeedTrim);
  }
  // Enable Dryden turbulence only after the zero-dt trim iterations.
  auto winds = sim->GetWinds();
  // Trim gives air-relative velocity. Translate that velocity into the
  // moving air mass once, then let JSBSim evolve the ground velocity.
  auto p = sim->GetPropagate();
  winds->SetWindNED(north / 0.3048, east / 0.3048, 0);
  const auto uvw = p->GetUVW() + p->GetTl2b() * winds->GetWindNED();
  for (int i = 1; i <= 3; ++i)
    p->SetUVW(i, uvw(i));
  sim->SuspendIntegration();
  sim->Run();
  p->InitializeDerivatives();
  sim->ResumeIntegration();
  winds->SetTurbType(FGWinds::ttTustin);
  winds->SetWindspeed20ft(wind20 / 0.3048);
  winds->SetProbabilityOfExceedence(severity);
  return sample();
}

extern "C" EMSCRIPTEN_KEEPALIVE const double *
step(double pitch, double roll, double yaw, double throttle, double flap,
     double brake, double gear, double north, double east, double up,
     double ground, double wheel_brake, double deck_g, int holdback, double turn_lift,
     double left_loss, double right_loss, double left_power, double right_power,
     int faults, double leaked_kg) {
  // Residual body/tail lift remains when both lifting surfaces are lost.
  const double loss = (left_loss + right_loss) * 0.5;
  sim->SetPropertyValue("damage/lift-scale", 1. - 0.94 * loss);
  sim->SetPropertyValue("damage/asymmetry", right_loss - left_loss);
  sim->SetPropertyValue("damage/drag", 0.085 * loss);
  // A badly torn wing loses its aileron. The tail still rolls the jet a little.
  const double ailerons = ((left_loss < 0.4 && !(faults & 1)) +
                          (right_loss < 0.4 && !(faults & 2))) * 0.5;
  sim->SetPropertyValue("damage/roll-control", 0.15 + 0.85 * ailerons);
  sim->SetPropertyValue("damage/roll-damping", 1. - 0.85 * loss);
  sim->SetPropertyValue("fcs/turn-lift", turn_lift);
  sim->GetWinds()->SetWindNED(north / 0.3048, east / 0.3048, -up / 0.3048);
  sim->GetPropagate()->SetTerrainElevation(ground / 0.3048);
  if (holdback || deck_g != 0.) {
    const auto &cg = sim->GetMassBalance()->GetXYZcg();
    sim->SetPropertyValue("external_reactions/deck/location-x-in", cg(1));
    sim->SetPropertyValue("external_reactions/deck/location-y-in", cg(2));
    sim->SetPropertyValue("external_reactions/deck/location-z-in", cg(3));
    const auto &v = sim->GetPropagate()->GetVel();
    const double speed = std::hypot(v(1), v(2));
    const bool arrest = deck_g < 0. && speed > 0.;
    sim->SetPropertyValue("external_reactions/deck/x", arrest ? v(1) / speed : 1.);
    sim->SetPropertyValue("external_reactions/deck/y", arrest ? v(2) / speed : 0.);
  }
  const double force = holdback ? -sim->GetPropulsion()->GetForces()(1)
                                : deck_g * sim->GetMassBalance()->GetWeight();
  sim->SetPropertyValue("external_reactions/deck/magnitude", force);
  auto controls = sim->GetFCS();
  controls->SetDeCmd(-pitch);
  controls->SetDaCmd(roll);
  controls->SetDrCmd(-yaw);
  controls->SetThrottleCmd(0, std::min(throttle, left_power));
  controls->SetThrottleCmd(1, std::min(throttle, right_power));
  updateIgnition(0, left_power == 0.);
  updateIgnition(1, right_power == 0.);
  controls->SetDfCmd(flap);
  controls->SetDsbCmd(brake);
  const bool loaded = sim->GetGroundReactions()->GetWOW();
  if (loaded) lowSpeedTrim = -0.12;
  if (lowSpeedTrim != 0.) {
    const double kts = sim->GetAuxiliary()->GetVcalibratedKTS();
    const double cruise = std::clamp((kts - 230.) / 170., 0., 1.);
    const double fast = std::clamp((kts - 480.) / 165., 0., 1.);
    controls->SetPitchTrimCmd(lowSpeedTrim * (1. - cruise) - 0.039 * (cruise - fast));
  }
  controls->SetGearCmd(loaded ? 1 : gear);
  sim->SetPropertyValue("gear/unit[0]/pos-norm", (faults & 8) ? 0. : 1.);
  if (leaked_kg > 0.) {
    for (unsigned i = 0; i < 2; ++i)
      sim->GetPropulsion()->GetTank(i)->Drain(leaked_kg * 0.5 / 0.45359237);
  }
  controls->SetDsCmd(loaded ? yaw : 0);
  controls->SetLBrake(wheel_brake);
  controls->SetRBrake(wheel_brake);
  return sim->Run() ? sample() : nullptr;
}
