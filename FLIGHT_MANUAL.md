# Vector flight manual

A mouse and keyboard browser flight prototype. The main menu opens over CV-82 Resolute. Choose **Free roam** to fly from its port catapult with or without enemies, or **Scenarios** for a set start. On deck the engine idles with the gear down; hold **Shift** to launch. Press **H** to try the controls while the simulation is paused.

[Quick start](README.md) · [Photo mode](#photo-mode) · [Free roam](#free-roam) · [Dogfighting](#dogfighting) · [Verify and build](#verify-and-build) · [Deployment](#deployment)

## Run locally

Use a recent stable Rust toolchain, Node 22.12+ and Chrome with hardware acceleration and WebGPU enabled. The CLI version must match the wasm-bindgen crate.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
npm ci
npm run dev
```

Open the localhost URL printed by Vite. WebGPU requires localhost or HTTPS. Vite reloads interface changes. Run `npm run wasm` after editing Rust, WGSL or the embedded visual mesh.

| Keys | Action |
| --- | --- |
| W / S | Pitch down / up |
| A / D | Steer on the ground. In flight, tap to adjust heading or hold for a tight turn. |
| Q / E | Roll left / right |
| Shift / Ctrl | Hold to increase / decrease throttle. Release to keep the setting. |
| Z | Hold for fine pitch, roll and steering |
| F | Cycle trailing-edge flaps through automatic, 10°, 20° and retracted |
| B | Toggle the split speed brakes |
| X | Hold for wheel brakes |
| L | Extend or retract the landing gear in flight. Press again to reverse mid-travel. |
| V | Toggle physics telemetry, including while paused |
| U | Hide or restore the entire interface, including while paused. Click the scene to restore it. |
| C | Cycle Chase, Nose, Flyby, Wake, Gear and Wide views |
| Shift + P / F8 | Open photo mode |
| Move mouse | Click the scene once to steer. Esc frees the pointer for the toolbar. |
| Hold left click while captured / 5 | Fire the 20 mm cannon |
| 6 / 7 | Drop flares against fighter missiles / chaff against ship missiles |
| Right click / N | Search for a fighter or carrier near the sight, or release lock |
| Y | Cycle the selected section of the carrier |
| Enter | Launch one locked Kite missile |
| I | Follow the latest missile, watch a hostile catapult launch, or return to the jet |
| M | Toggle all sound |
| G | Open or close settings |
| Space / Esc | Pause or resume; return to the nearest carrier after impact. Esc closes open panels first. |
| 1 | Line up on the nearest carrier's catapult. After landing on deck, this continues the same flight; anywhere else it starts a new one. |
| 2 / 3 | Start on final for the south / north carrier at 175 kt, gear down |
| 4 | Start or restart an armed dogfight at 1,600 ft and 408 kt |
| R | Restart on the runway, stopped with gear down |
| T | Start on short final for runway 36 at 175 kt, gear down |
| O | Start over the channel at 800 ft and 408 kt |
| J | Start a low pass at 16 ft and 408 kt in Chase |
| K | Reset at 36,000 ft and 520 kt in the wake view |
| H | Open or close the interactive keyboard guide |

Both left and right Shift and Ctrl work. Holding both keeps the throttle fixed. The arrow keys remain available for pitch (↑ / ↓) and roll (← / →). Invert pitch in Settings swaps W and S as well as the vertical arrows.

## Photo mode

Choose **Photo mode** from the main menu for an airborne shot over the coast. During a flight, press **Shift + P** or **F8**, click the aperture icon, or use the pause menu. Your flight, weather and combat freeze. **Esc** backs out to the same flight or menu. Staged fighters, shots and edits never affect your ammo, score or settings.

- **Move a jet:** Drag your own jet or any fighter you add. Use the arrow keys for small adjustments or hold **Shift** for bigger steps. In **Scene**, change distance, heading, pitch and bank. **Reset jet** (**R**) restores just the selected jet’s pose.
- **Fly the camera:** Hold the right mouse button and drag to look around. **WASD** flies in the direction you’re looking or strafes sideways. **Q / E** descends or climbs. Use **Ctrl + scroll** over the scene to change speed, and hold **Shift** for 2× speed. You can leave every jet out of the shot.
- **Compose:** Drag the sky to orbit the selected jet. Once you fly or look around, dragging the sky turns the camera in place instead. Press **C** to frame the selected jet and orbit it again. Shift-drag to pan and scroll to zoom. **G** toggles thirds guides and **U** hides the controls.
- **Stage:** **Add fighter** (**N**) adds up to four more aircraft. Select a number or **My jet**, then press **C** to frame it or **F** to toggle cannon fire. **Delete** removes an added fighter, never your own jet.
- **Time the shot:** A burst is visible even when paused. **Space** plays or pauses the staged action at one-tenth speed. Scrub the 400 ms timeline to place the tracers exactly where you want them.
- **Develop:** In **Camera**, set roll, field of view, lighting and depth blur. Focus follows the selected jet in orbit. In free camera, turn up depth blur to set the focus distance yourself. In **Effects**, pick a look or tune exposure, contrast, saturation, warmth, bloom, vignette and grain.
- **Save:** Choose **Render photo** (**Enter**), then **Save PNG** or **Edit**. The renderer uses Epic at full scale, with a fresh frame and eight subpixel samples. It preserves the viewport shape within a 4K pixel budget (3840 × 2160 at 16:9). The PNG contains no HUD, menus or guides.

## Free roam

Choose **Free roam**, set **Enemies** to **On** or **Off**, then **Start**. The choice is saved. You launch from CV-82 Resolute, with CV-83 Dauntless 5.6 km to the north. Pressing **1** in the air restarts free roam on the nearest friendly deck. After landing on a deck, it lines you up again and the fight carries on; any other start key leaves free roam for that scenario.

- **Tell ships apart:** Friendly carriers have a blue square marker and gray livery. Hostile carriers, TC-1 Corvus to the north and TC-2 Vulture to the east, have a red diamond marker, darker hulls and red bands on the deck ends and island. Arrows point to the nearest ship of each side when it is off screen.
- **Read the map:** The map at upper right covers 20 km and turns with your heading. Red circles mark hostile airspace, 6.5 km around each hostile carrier. Ships beyond the map sit on its rim.
- **Cross the border:** Inside a circle, the ship can fire a guided missile every 16 seconds or so, with the usual lock and launch warnings. Within 1.5 km its deck guns open up too.
- **Watch them launch:** A fighter waits on the hostile catapult as you approach and launches when you cross the border. Press **I** to watch from the deck edge. Each ship holds six aircraft and keeps up to three in the air.
- **Use decoys:** You carry eight releases each of flares (**6**) and chaff (**7**). Flares draw the heat seekers fired by fighters and work best out of afterburner. Chaff draws the radar missiles fired by ships and works best when you fly across the missile's path instead of along it. The wrong type does nothing, and neither works once the missile is within 70 m. The warning shows which one to use.
- **Rearm:** Stop on a friendly carrier or the home runway. The crew repairs the jet, then loads missiles, cannon rounds and decoys, in about 14 seconds at most. Moving off early keeps whatever is finished. Press **1** on deck to line up and launch again.
- **Break away:** Fighters chase up to 2.5 km past the border, then return to patrol their ship. Leave them far enough behind and they land.
- **Win:** Two Kite hits disable a carrier. It stops firing and launching, and its marker turns gray. Fighters already in the air fight on.

`crates/vector/src/carrier.rs` lists the ships, their berths and sides in `FLEET`. `crates/vector/src/weapons/fleet.rs` holds the airspace radius, reload times, aircraft per ship and other rules. Ship names are in `src/weapons.ts`. `crates/vector/src/weapons/decoy.rs` sets the decoy stock and odds, and `crates/vector/src/weapons/service.rs` the time each deck job takes.

## Weather

Set **Weather** on the Free roam page or in Settings. The choice is saved and applies to every flight. Before takeoff the main menu previews the choice immediately. In flight the change takes 20 seconds of simulation time after you resume. Changing your mind midway starts from the current conditions. **Changing** starts clear and runs through overcast, rain and storm and back in about seven and a half minutes. **Clear** and **Overcast** stay dry. **Rain** starts wet on the carrier, with dry breaks between showers. **Storm** puts a few moving thunderstorms in otherwise open sky.

- **Find a storm.** Select **Storm** and **Day**, start, then press **O** for a flying start. Look north along the channel for a tall cloud with a broad top and a dark curtain of rain underneath. Fly toward the curtain to enter the storm, or turn around its edge to stay dry.
- **Find a rainbow.** Select **Rain** and **Day**, press **O**, then press **C** three times for Wake view. Look for sunlight breaking through onto the rain. In Chase, look southwest (about 220°) with the sun behind you. You can also see a bow from dry air looking into the sunlit edge of a **Storm**.
- **Leave the rain.** Fly into an opening in the low cloud or climb out. The rain thins above 2,200 ft and stops around 5,500 ft. Beads already on the glass take a few seconds to clear. Strong gusts reach well above the rain inside the storm towers, whose tops range from about 12,000 to 23,000 ft.
- **Expect a rough ride.** Gusts build as you approach a storm and ease off as you leave. The wind comes from near the bow, so landings in rain have a strong headwind and some crosswind.
- **Count the thunder.** It lags the flash by about three seconds per kilometre. Lightning never hits the jet.
- **Wet surfaces** reflect the sky. Watch water bead and run down the canopy on deck. At speed it streams aft and sheds from the edges, while puddles linger behind a moving shower.

`weatherConfig` in `src/weather.ts` holds the strength of each sky, the order and length of the cycle, and the lightning. `raindrops` in `src/settings.ts` sets the number of drops for each graphics quality.

## Day and night

Set **Time of day** on the Free roam page or in Settings. **Changing** starts in the morning: eight minutes from sunrise to sunset, then five minutes of night. **Dawn**, **Day**, **Sunset** and **Night** hold one time.

Nights are very dark, above the clouds too. The headlights and cabin light come on by themselves. Headlights also come on under a dark storm. On an approach, look for the runway lamps, or the lit deck of a carrier.

`daytimeConfig` in `src/daytime.ts` sets the pace and the fixed times.

## Dogfighting

Press **4** or choose **Dogfight** under **Scenarios** to engage three Talon fighters. Other scenarios leave out the enemy fighters for practice. The upper-left strip shows your airframe integrity, remaining rounds and fighters down.

- **Steer:** Move the white ring toward your target. The jet banks and pitches to follow it. Sweep sideways in Chase to turn past the edge of the screen, or hold **A / D** to keep turning. **W / S** moves the same ring down / up. WASD takes priority on the axis you hold, so you can turn with A/D and still pitch with the mouse. Tap the opposite key to cancel a distant target on that axis. Hold **Z** for fine corrections. Dogfight captures the mouse when the browser allows it. **Esc** frees the pointer and stops mouse steering. Click the scene to resume. If capture is unavailable, drag from the scene to steer and use **5** to fire.
- **Shoot:** Red brackets show each fighter, its distance and health. Arrows point to contacts outside the view. Inside 1.55 km, bring the amber gun cross to the blue lead circle. When both the gun and ring are close, aim assist corrects the shot by less than 1° at the muzzle. Rounds never steer in flight. Green **Shoot** means a burst is likely to connect if the target holds its velocity. **Hit** confirms damage. Hold left click or **5** for short bursts. The cannon spins up to 100 rounds/s, with 510 rounds per sortie. Tracers show every fourth round.
- **Lock:** Point the white ring at a fighter and press **N** or right click. Stay on it until the diamond turns green, then press **Enter** to launch. A fighter must be in the forward cone, clear of terrain and 210 m to 6.5 km away. The missile continues tracking that fighter independently after release.
- **Proximity sounds:** “Terrain, terrain” warns of low clearance or an obstacle on your projected path within seven seconds. A double whoop and “Pull up” repeat when contact is projected within 3.5 seconds. Normal gear-down approaches to the runway and carrier suppress the callouts. A separate directional double beep warns of a nearby aircraft closing on a crossing path. **M** toggles all sound.
- **Missile warnings:** Each Talon carries one guided missile. Amber **Enemy locking on** means a fighter is acquiring you. **Enemy lock** means it can launch shortly. Red **Missile inbound** tracks the missile itself. The arrow and clock position are relative to your jet, with 12 ahead and 6 behind. The warning tone speeds up as the missile closes. Drop the decoy named in the warning, turn hard to move across its path, or use terrain to break line of sight. Once tracking breaks, the missile coasts and the warning clears.
- **Survive:** Rear hits damage the left and right engines independently. With one engine out, use rudder to counter the yaw and head for a landing site. If both fail, lower the nose and glide. Altitude flameouts can still relight. The shield tracks hits; reaching zero leaves the flight controls active.
- **Component damage:** Outer trailing-edge hits can jam either aileron. A punctured tank loses 8 kg/s on top of normal consumption. A failed nose leg leaves only the main wheels available.
- **Sandbox:** Click the jet or a numbered marker to cycle damage. Drag to orbit and scroll to zoom in on torn panels or compare the scorched nozzle with a working engine. Set **Fuel tank** to **Leaking**, then change **Controls → Airflow** to see fuel spread from the puncture and streak aft. **Repair** clears the selected fault. **Test flight** starts at 6,000 ft with fresh fuel and the selected damage.
- **Wing damage:** Torn skin exposes spars and cables. A critical wing loses aileron control. Pulling hard on a damaged wing, repeated hits, or clipping a wingtip on the surface can tear it away with its stores. Use **Q / E** to counter the roll, keep the speed up and make gentle corrections. With one wing gone, stay above about 320 kt: near 275 kt the good wing rolls the jet over. Losing both wings leaves very little lift and only the tail to steer with, so the jet rocks and falls even at full power. The flight ends on impact.

## Flying from the carriers

- **Launch:** Hold **Shift** and leave the stick centred. At 95% throttle the holdback releases, the shuttle accelerates the jet and the nose lifts automatically. Hold **X** to run up the engine without launching. Once climbing, press **L** to retract the gear.
- **Recover:** Press **2** or **3** for an aligned approach in calm air. Leave the stick and throttle alone for a first landing. To fly back yourself, approach from the south on heading 000°, gear down, wings level, at about 175 kt. Follow the deck cue in Chase or Nose with flight markers on. Aim to touch down just beyond the first cable.
- **Stop or go around:** Crossing a cable with the wheels loaded catches the virtual hook, cuts power and brakes the jet. The HUD shows the wire number. Press **1** or click **Line up for launch** after stopping. If you miss all four wires, go to full power and climb away.
- **See the deck:** Press **C** five times from Chase for a wide view and **U** to hide the instruments.

## Carrier targeting

Press **O**, then **N**. Hold the jet steady until the amber brackets turn into a green diamond and you hear the confirmation chirp. Press **Enter** to fire and **I** to follow. The camera pulls back for impact and returns to the jet after 3.6 seconds. **2** and **3** start closer to the south and north carriers respectively.

- **Loadout:** Press **Space** and choose **Armed** for two rails and two missiles per wing, or **Clean** for neither. The selection is saved. Changing loadout does not refill spent stations or remove missiles in flight; stop on a friendly deck or the runway to rearm. Starting a new flight rearms the jet.
- **Lock:** The seeker needs 0.85 seconds with a carrier ahead, in sight and 330 m to 6.5 km away. You must be airborne and clear of the surface. Turning away breaks the lock but does not change a missile already in flight.
- **Aim:** The diamond and range refer to the next shot. By default each launch advances the aim point: waist (port flight deck), bow, island (the raised tower), then stern. Press **Y** or click the section name to choose another point, including a section you already hit. The first surface the missile meets counts, so the island can intercept a shot aimed beyond it.
- **Salvo:** Fire again after 0.65 seconds. The rack alternates left and right, outer stations first. The follow camera widens for a spread of hits. In scenarios, both ships remain available for landings and further practice; hits do not sink them. In free roam, only hostile carriers can be locked and two hits disable one.

## Flying from the airfield

- **Find the runway:** White approach lights extend 600 m from each end. On final, look for the four lamps to the left of the runway. Two red and two white indicate a 3° approach. More red means low, more white means high.
- **Read the markings:** Follow yellow lines from the numbered hangars to the runway. The paired solid and dashed bars mark the holding position. Black boards beside the runway count down the distance remaining in thousands of feet.
- **Taxi:** Tap **Shift** to reach about 10–15% throttle. Use **A / D** to steer and hold **Z** for smaller corrections. Reduce thrust with **Ctrl** and hold **X** to stop. The brakes hold automatically at idle once stopped.
- **Take off:** Press **R** to line up. Hold **Shift** to full power. Around 155–160 kt, pull **S** and release as the wheels lift clear. Press **L** to retract the gear. The gear cannot retract while loaded.
- **Land:** **T** starts an aligned descent in calm air. For a first landing, leave the throttle and stick alone until the main wheels touch. Lower the throttle to idle with **Ctrl**, let the nose settle and hold **X** through rollout. **B** controls the air brakes separately.
- **Watch the gear:** Press **C** four times from Chase. Each leg compresses under load. The wheels follow their individual rolling speeds and coast after liftoff.

## Flight display

- **Compass (top):** the box shows heading. The green diamond marks the direction of travel over the ground.
- **Attitude ball (bottom centre):** blue is sky and brown is ground. The orange wings are the nose and the green circle is the direction the jet is moving through the air. The left arc shows throttle, with afterburner in orange. The right arc shows load in g.
- **Tapes:** speed is on the left, with a green bar for the change expected over the next five seconds. With the gear down, **VR** marks the 155 kt takeoff speed. Altitude is on the right, with vertical speed beside it and the ground shaded brown.
- **Aircraft systems (bottom left):** click **Gear**, **Flaps** or **Air brake**, or use the keys shown. Orange means moving or braking.
- **Flight data (bottom right):** height above ground, angle of attack, net thrust and wind. The arrow shows where the wind is blowing relative to the nose. Hidden on narrow screens.

**Scenarios** on the main menu lists every flight start. The pause menu restarts the current flight or returns to the main menu. After a survivable impact, a strip below the wreck shows impact speed and descent rate. Choose **Flight data** for the full report, **Retry** for the same start, or **U** to hide the strip.

If the impact breaks up the fuselage, the screen cuts to black and all sound stops immediately. Click or tap for the main menu, press **Space** for the nearest carrier, or use any scenario shortcut. To see what happened, press **C** while the screen is black for a silent external replay from the moment of impact.

## Settings

Press **G** or choose the gear in the toolbar or pause menu. Flight freezes while you compare presets. **Done**, **Esc** or **G** returns you to flight or the pause menu. Changes take effect immediately and are saved in this browser. You can also set sound volume, toggle flight markers and the FPS counter, or invert the pitch keys.

**Ray-traced reflections** is on by default from Medium through Epic. Turn it off to keep the cheaper material and sky reflections. Low and Ultra Low do not trace local triangles.

| Graphics quality | Render scale | Cloud grid | Reflected cloud samples | Aircraft reflection updates |
| --- | ---: | ---: | ---: | ---: |
| Ultra Low | 50% | 256 × 144 | Sky only, no sea mirror | 4 Hz |
| Low | 65% | 384 × 216 | 8 | 8 Hz |
| Medium | 80% | 512 × 288 | 16 | 12 Hz |
| High (default) | 100% | 640 × 360 | 28 | 20 Hz |
| Ultra | 133% | 960 × 540 | 40 | 30 Hz |
| Epic | 150% | 1152 × 648 | 56 | 45 Hz |

**Epic** layers fractured rock, scree, meadow and intertidal scans over the terrain. It extends scenery range, uses more detailed tree silhouettes and draws wind-blown grass within 47 m, keeping pavement clear. All presets show crossing waves, ripples, foam and refracted riverbeds. Higher resolutions resolve finer water detail and increase the reflected cloud budget. Epic allows up to 36,000 raindrops. Use High for more GPU headroom. Ultra and Epic can also use native display resolution up to 4K on high-DPI screens.

[Strata’s pacing.ts](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/web/pacing.ts) measures the browser's refresh interval at startup and can detect a faster cadence during flight. It targets 60–240 Hz, including a 6.06 ms frame budget at 165 Hz. Set the monitor to 165 Hz in the operating system and run the game on that display. Missed refreshes under load, sustained GPU overruns or repeated spikes near the frame budget lower the internal resolution in steps, down to 60% of the preset in each dimension. The cloud grid, reflection budget and scene detail follow the scale. The temporal pass reconstructs a full-size image while quality recovers gradually. This is a frame-time target, not a guaranteed minimum on every display or GPU. Flight physics still runs at 120 Hz.

Render scale applies to each dimension relative to High, which uses the display resolution up to 2.1 megapixels. The panel shows the actual drawing buffer size. The reflection rates describe a rolling refresh of the surrounding sky and landscape, not the rate of local triangle tracing. Presets leave the HUD, flight model and collision grid unchanged.

## Flight dynamics

[JSBSim 1.2.4](https://github.com/JSBSim-Team/jsbsim/tree/v1.2.4) runs in its own WebAssembly module at 120 Hz. The F-16A model by Erik Hofman drives the existing visual jet. JSBSim solves rigid-body translation and rotation using aerodynamic force and moment tables, mass and inertia, gravity, atmosphere, fuel consumption and an F100-PW-229 turbine. Runway starts use ground trim at idle. Takeoff trim reduces as calibrated airspeed rises. The coastal, low-pass and cruise starts use longitudinal trim with the gear stowed. The model reaches full dry power at 50% lever travel and uses the upper half for augmentation.

- `src/flight.ts` sets weather, timing and keyboard sensitivity. `src/weather.ts` supplies a wind that follows the weather, from about 10 kt in clear skies to 41 kt in a storm, always within about 40° of the bow for deck and runway starts. It is half as strong at the surface, builds up over a few seconds after a start and carries smoothed random gusts. Without live weather, as in most flight tests, JSBSim’s own Dryden turbulence is used instead. Terrain slopes add updrafts and downdrafts. The simulator uses relative airflow for aerodynamic forces and ground velocity for map motion. The HUD reports wind from the indicated direction, vertical speed in feet per minute and normal load in g.
- Mouse steering holds a direction, not a bank angle. The controller filters gusts and small inputs separately from large changes of course. With the gear down, a trimmed approach stays hands-off until the mouse moves.
- Slow frames run extra 120 Hz physics steps to keep flight in real time. Hiding the tab or going more than two seconds without a frame pauses flight instead of flying on without you.
- Tight, banked turns with the gear up get extra lift through JSBSim's `fcs/turn-lift` coefficient. This is a gameplay aid, not a measured F-16 performance figure. It fades with low speed, high dynamic pressure or airframe damage.
- `public/jsbsim/source/bridge.cpp` reads true airspeed, altitude above sea level, attitude, local velocity, thrust, angle of attack, sideslip and normal load. The HUD shows the lever setting. The renderer also receives the turbine's actual augmentation state, fuel flow, core RPM, atmospheric temperature and static pressure.
- `crates/vector/src/world.rs` projects east and north velocity onto the periodic terrain. The runway, taxiway, apron and carrier decks support landings with fully extended gear, a near-level bank and a sink rate no greater than 6 m/s. Hard landings, airframe strikes, water and off-field contact still trigger impacts.
- JSBSim computes spring and damper forces, tire friction, speed-dependent nose steering and main-wheel braking. `src/flight.ts` integrates each wheel assembly's signed rolling speed using its radius. `crates/vector/src/shaders/models.wgsl` uses those angles, actual steering and leg compression for the wheels and struts.
- **L** commands JSBSim's five-second gear actuator. The split doors open first and close last. The HUD shows travel in amber, **Down** in green and **Up** when stowed. The same measured actuator position drives the animation, airflow noise and the existing `CDgear` drag term (0.027 × dynamic pressure × wing area × extension fraction). Use **C** four times from Chase to watch the wheels, or **V** to compare drag at steady throttle.
- The local aircraft XML uses separate inboard flaps and outboard ailerons to match the visual jet. Manual flap selection is a simulation feature without overspeed damage or interlocks. Automatic mode retains the speed schedule. The inboard flaps take three seconds to reach 20°. The flap increments to lift and drag coefficients are 0.35 and 0.08 times deflection in radians, respectively, before ground effect. Roll forces and moments use rate-limited differential travel. The leading-edge devices follow the angle-of-attack and Mach schedule through an actuator.
- `crates/vector/src/shaders/models.wgsl` moves the VX-27 Kestrel's flaps, ailerons, stabilators, rudders, split speed brakes and slats about their hinges using JSBSim deflections. Both exhaust nozzles follow the same simulated F-16 engine. The flight model uses coefficient tables, with no fluid simulation around the mesh.
- The split brakes use a projected flat-plate estimate. Four 0.6 m square panels add drag equal to dynamic pressure times total area times 1.28 times the cube of the sine of opening angle. This approximates normal loading with the normal velocity component and projects it back onto the drag axis. Opposing panels cancel direct lift. The pitch-moment and pitch-rate tables remain active. The estimate uses [NASA Glenn's low-speed flat-plate coefficient](https://www1.grc.nasa.gov/beginners-guide-to-aeronautics/shape-effects-on-drag/) and has no transonic calibration.

### Throttle and speed

In flight the speed tape shows **TAS** (true airspeed through the surrounding air) with **GS** (horizontal speed across the map) below it. On the wheels they swap places. Both are in knots. At **408 kt GS** you cover about **210 metres per second**. A headwind or steep climb can make GS lower than TAS. The flight report uses speed relative to the world, including vertical motion, for peak and impact speed.

The speed tape and telemetry show acceleration in knots per second, smoothed over 0.25 seconds. This follows ground speed on the wheels. In flight it holds wind constant across each physics step so changing gusts don't dominate the indication.

The throttle arc shows **lever travel** and switches to A/B in the afterburner range. The flight data panel shows net engine thrust in kN. At high speed, intake drag can exceed idle thrust, giving a negative reading. At 0% the engine is still running.

From coastal flight (**O**), try a half-second pull with **S** while holding **Ctrl** to idle, then release both. Watch the acceleration turn negative while the climb rate is still positive: the jet is trading speed for height. It will crest and descend without further input.

Near sea level the throttle eases off by itself at about 750 kt, even in full afterburner. Any faster, the controls bite too hard to stay steady. Higher up the air is thinner and the jet can go much faster. `overspeed` and `firmAir` in `src/flight.ts` set the limits.

### Reading the physics overlay

Press **V** to sample JSBSim at the HUD refresh rate (about 30 Hz). Press **Space** to freeze a manoeuvre. On narrow screens, scroll sideways between the panels.

- The left panel shows true airspeed, Mach, normal load, angle of attack and sideslip. The diagram projects the forces onto a body-fixed side view, nose right. Arrows share a centre-of-mass marker and a square-root scale relative to the largest force. The numbers are signed kN. Hover a force for its body components (forward, right, down). CG coordinates are metres from the model's structural datum (aft, right, up).
- The right panel compares shaped stick and pedal commands (positive right roll, pull and right yaw), body rates in degrees per second and aerodynamic moments about the CG in kN·m. The angles below are actual surface positions, not targets.

To isolate input response, press **O**, tap **S** briefly, then pause just after release. Compare pitch command, stabilator angle, pitch rate and load. Repeat with **Z** held. A centred stick does not imply a centred stabilator or zero pitch rate.

### Try it

Press **O**, then V, then F twice while leaving throttle untouched. Watch the flap angle and drag rise over three seconds. Restart with **O** and compare with B alone. Press **O** again, hold **Ctrl** until idle and release. The jet carries speed and glides before sinking. The engine remains running at idle.

### Research and verification

[Yeager (1998)](https://ntrs.nasa.gov/citations/19980028448) describes the Dryden turbulence methods used by JSBSim. Tests isolate control inputs in still air, then verify relative airspeed, gusts, load changes, drift and repeatability with the default wind.

[Nguyen et al., NASA TP-1538](https://ntrs.nasa.gov/citations/19800005879) studied high-angle-of-attack behavior and coupled motions using F-16 wind-tunnel data. The aircraft XML cites this report. [Morelli (1998)](https://ntrs.nasa.gov/citations/19990008037) describes nonlinear F-16 force and moment coefficients. Vector uses the JSBSim tables directly. [NASA's six-degree-of-freedom check cases](https://www.nasa.gov/centers-and-facilities/nesc/6dof-check-cases/) informed the use of repeatable trajectories. The local tests check behavior and timing consistency. They do not establish real-aircraft accuracy or reproduce NASA's benchmark suite.

### Rebuilding JSBSim

The ready-to-use `public/jsbsim/fdm.mjs` and `fdm.wasm` ship with the project. To change the XML or C++ bridge, activate Emscripten 4.0.23 with CMake, Ninja and patch available, then run `npm run jsbsim` and `npm test`. The script embeds the local XML into the module. Rebuild the site after changing these artifacts.

The served `jsbsim/source/` directory includes the JSBSim library source archive, Emscripten compatibility patch, bridge and build script. The library license is in [COPYING.txt](public/jsbsim/COPYING.txt). The F-16 file declares the [GPL](public/jsbsim/GPL.txt) and records the local modification. Keep the source, aircraft, engine and license files with the distribution.

## Implementation and limits

- `crates/vector/src/terrain.rs` generates a periodic 16.384 km island region with 16 m sample spacing. Twelve runoff passes transport sediment downhill, followed by a wrapped smoothing filter and coastal abrasion. On steep slopes, warped rock beds break up the eroded surface. The near mesh and collision sampler share the resulting heights and triangle diagonals. `crates/vector/src/ecology.rs` favors woodland between higher flanks and leaves scree below cliffs mostly clear. Close up, loose stones follow the slope. Distant ridges lose texture contrast and fade into haze.
- [Strata’s visibility.rs](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/core/src/visibility.rs) tests each wrapped 1,024 m chunk against the main and reflected camera frustums independently. Each pass chooses 16, 32, 64, 128 or 256 m vertex spacing from viewing distance, altitude, field of view and render resolution. Before switching meshes, fine vertices and normals blend onto the edges of the coarser triangles. The grid points shared by both levels stay fixed. Separate switch thresholds for approaching and receding tiles prevent flicker. Collision always uses the original grid.
- At the edge of the repeating map, terrain fades into the sky or sea behind it from 5.25 to 7.44 km instead of lowering mountains below sea level. The mirror uses the same fade against its reflected sky. When the sea is outside the view, the renderer skips ambient wave generation, the mirror and its mip chain.
- [Strata’s ocean.wgsl](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/shaders/ocean.wgsl) computes two independent spectra of 24 wave components each on a 256 × 256 GPU texture. A separate local height map adds the response to the jet. Seabed depth controls absorption, foam and refracted sand detail.
- [Strata’s gpu.rs](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/gpu.rs) owns wgpu resources. [Strata’s view.rs](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/view.rs) plans the camera, sky, reflections and temporal history. `crates/vector/src/game/scene.rs` submits the flight scene. `src/App.svelte` skips unchanged frames while paused and samples visible instruments at about 30 Hz. Sound is on by default and starts with the flight. If the browser blocks autoplay, the first key press, click or tap starts audio. A saved mute stays in effect.
- `crates/vector/assets/jet.glb` is the game-ready aircraft. Edit the **Kestrel** collection in `tools/kestrel.blend` (Blender 5.3). Preserve `.L`/`.R` mesh names and the keyed gear origins. Keep other transforms applied. Frames 1, 21, 121 and 264 show the stowed, doors-open, locked-down and stowed poses. Export with `blender -b tools/kestrel.blend --python-exit-code 1 --python tools/jet.py` from the repository root, then run `npm run wasm`. The exporter uses frame 121 and excludes the studio and animation tracks. The renderer reads the gear pivots from node translations and replaces the preview rotations with simulated motion.
- The original Kestrel design draws on [F-22 planform references](https://www.af.mil/News/Art/igphoto/2000790797/) and [Super Hornet proportions](https://www.navair.navy.mil/product/FA-18EF-Super-Hornet). The GLB embeds three 2,048² PNGs: sRGB livery, tangent-space normal and linear occlusion/roughness/metallic (RGB). The browser builds twelve mip levels. The main and reflected views use the same UVs and rotate the tangent frame with each control surface.

### CV-82 Resolute

Two stationary ships share the same mesh and textures. Each has a 333 m deck 20 m above sea level. `crates/vector/src/carrier.rs` aligns the recovery lane and port shuttle with north. The half-metre surface grid captures the deck outline and raised obstacles. The virtual hook 6 m behind the jet must cross one of the four cables in the landing direction. The holdback, catapult and cable apply external forces at the aircraft's centre of gravity in JSBSim. These forces, the neutral-stick rotation assist and automatic arrest are gameplay approximations; the ships do not pitch or heave.

To re-export the mesh, textures and collision grid together from Blender 5.3, run from the repository root:

```sh
blender -b --factory-startup --disable-autoexec carrier.blend --python-exit-code 1 --python tools/carrier.py
npm run wasm
```

This rebuilds `crates/vector/assets/carrier.glb` and `crates/vector/assets/carrier.bin` without saving over `carrier.blend`. If you move the wires or shuttle, update their coordinates in `crates/vector/src/carrier.rs` and run `cargo test carrier::`.

### Kite stores and effects

`fighter-damage.blend` includes the internal wing assembly. To regenerate `crates/vector/assets/structure.glb`, run `blender -b fighter.blend -P tools/wing_structure.py`. Root structures stay attached. Outboard panels move with the corresponding wing. Damage uses approximate swept collision volumes and staged load limits. The JSBSim model scales lift, drag and roll damping and adds a rolling moment from asymmetric lift. A badly torn wing also loses its aileron, which leaves the tail with 15% of normal roll control. These coefficients are gameplay estimates.

`fighter.blend` is the clean design. `fighter-armed.blend` adds a removable **Underwing** collection. Keep the `Kite.Outer.L/R` and `Kite.Inner.L/R` origins paired with their launchers: they locate each release in the game. To update just `crates/vector/assets/stores.glb` without re-exporting the airframe:

```sh
blender -b --disable-autoexec fighter-armed.blend --python-exit-code 1 --python tools/stores.py
npm run wasm
```

`crates/vector/src/weapons.rs` steps each missile at 120 Hz. It inherits the aircraft's velocity and rotation at the rail, drops clear, ignites, boosts, sustains and coasts. Steering is rate-limited, drag depends on air-relative velocity and altitude, and gravity acts throughout. A swept nose test checks the carrier grid, terrain and sea. These are gameplay approximations; the loadout does not change the jet's JSBSim mass or drag tables.

`crates/vector/src/shaders/effects.wgsl` integrates light through a turbulent rocket plume. Impacts combine a fast flash, expanding pressure ring, rolling fireballs, spinning pieces and sparks. A water strike drives spray and the wave field instead of starting a fire. On solid surfaces, `crates/vector/src/shaders/fire.wgsl` combines nearby sources into one volume. Each sample accumulates smoke density and heat before shading, so the flame cools into smoke as it rises in the wind. The fire dies down over 11 seconds; the last smoke drifts away and the scorch remains until reset.

The three WebP atlases in `public/materials` were graded and packed from Unity's [CC0 VFX sequences](https://unity.com/blog/engine-platform/free-vfx-image-sequences-flipbooks): Explosion00, Explosion01, Flame03 and DiscSmoke01. The shader interpolates adjacent frames and decodes the cube-root-encoded HDR colours. References: [EOD detonation footage](https://www.dvidshub.net/video/792226/eod-detonation), [ground explosion timing](https://realtimevfx.com/t/ground-explosion-unreal-niagara/24087) and [fire and ember shading](https://80.lv/articles/creating-a-campfire-vfx-in-ue4).

### Forests, rocks and model detail

At startup `crates/vector/src/forest.rs` and `crates/vector/src/rocks.rs` scatter trees and boulders in 256 m patches using the same habitat rules as the terrain. [Strata’s canopy.rs](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/world/src/canopy.rs) builds eight conifer and broadleaf silhouettes with filtered coverage. Trees transition from three overlapping planes to one, then thin from 480 m to 2.45 km at full detail. The same tree positions and heights feed a filtered canopy map. Its samples along the sun direction approximate shadows on the ground, and its coarser levels keep distant woods visible in the landscape and sea mirror. This follows the near/far lighting principle in [Bruneton and Neyret's forest research](https://doi.org/10.1111/j.1467-8659.2012.03016.x). Boulders morph through three meshes and thin from 240 m to 1.6 km. Trees and boulders are visual only: the jet passes through them.

`crates/vector/src/world.rs` shapes the ridges and [Strata’s terrain.rs](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/world/src/terrain.rs) cuts gullies at three scales along the slope before simulating runoff. The terrain mesh and collision queries use the same eroded heights. Inspired by [Afterlight](https://developers.openai.com/blog/building-afterlight-with-astra), the renderer separates lighting that can be precomputed from effects that depend on the sun and camera. Unlike its fixed-sun [path tracing](https://pbr-book.org/4ed/Light_Transport_I_Surface_Reflection/Path_Tracing), Vector estimates sky visibility and neighboring slopes' reflectance along eight horizons at startup. The shader uses these estimates for indirect light while the sun and mountain shadows move.

`crates/vector/src/mesh.rs` drops small jet fittings and selects four levels of carrier detail by projected size, independently for the camera and sea mirror. The design draws on [Guerrilla's procedural placement in Horizon Zero Dawn](https://www.guerrilla-games.com/read/gpu-based-procedural-placement-in-horizon-zero-dawn) and [GPU Gems 2 on terrain morphing](https://developer.nvidia.com/gpugems/gpugems2/part-i-geometric-complexity/chapter-2-terrain-rendering-using-gpu-based-geometry). This smaller, repeating world allows placement to run once on the CPU.

### Interactive water

Press **O** to follow the beach along the runway, or **C** twice from there for a side view. [Strata’s terrain.rs](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/world/src/terrain.rs) measures distance to the coast across the repeating map. Sheltered, low-lying shores turn into sand and gently sloping shallows, while steep headlands stay rocky. The airfield keeps its original grade.

The lake southwest of the airfield feeds a winding river that opens into the sea. The sheltered lake has small wind ripples. A current of up to 2.1 m/s along the river's eastward axis follows its bends and carries foam and rain rings downstream. Ocean swell gradually returns at the mouth. [Strata’s surf.wgsl](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/shaders/surf.wgsl) sends wave sets toward shore. Thin, broken foam collects at the lip of a breaker and spreads across the backwash. The procedural texture comes from `tools/foam.py` (NumPy, SciPy and Pillow).

As in [GPU Gems' water model](https://developer.nvidia.com/gpugems/gpugems/part-i-natural-effects/chapter-1-effective-water-simulation-physical-models), larger waves shape the surface while shorter waves alter its normals. At water level the closest vertices are 25 cm apart. The grid opens out with distance and altitude. [Fresnel reflection](https://dev.epicgames.com/documentation/en-us/unreal-engine/using-fresnel-in-your-unreal-engine-materials) favors the mirrored view at grazing angles. Look down to see a refracted view of the riverbed. The shader estimates where each bent ray meets the terrain and applies [absorption](https://www.pbr-book.org/4ed/Volume_Scattering/Volume_Scattering_Processes) along the light path. The moving bright lines in shallow water approximate focused sunlight.

Press **J** for a low pass, then **C** three times for the Wake view. The jet pushes down a narrow strip of water, raising ridges on either side. The pressure footprint sweeps the flight path between steps, grows with speed and thrust, and fades to zero at 32 m. Sheets of spray rise from the moving surface. The planar mirror reflects them and the mist that trails behind. A crash drives a trough and an outward wave at the first point of contact. Subsequent contacts along the wreckage path disturb the same water.

`crates/vector/src/water.rs` keeps a 256 × 256 patch at 1 m spacing. It moves by whole cells, retaining waves at their world positions even across the map seam. `crates/vector/src/shaders/solver.wgsl` advances a damped wave equation at 60 Hz using each cell and its eight neighbours. Waves slow in shallow water and cannot propagate through dry cells. Nearby strikes add impulses without advancing the clock or moving the wake. Wind and current carry the foam. Two alternating RGBA16F textures hold height, vertical velocity, foam and relative depth (1 MiB total). The patch stops running ten seconds after the last disturbance.

Waves from earlier flight paths and separate strikes can still spread outside that patch. Their heights and slopes add to the local solution. Falling drops of spray and runoff create smaller wave trains when they hit the water. Collision, buoyancy and drag sample swell, breakers and the river current on the CPU. They do not read back the GPU wake, small ripples or foam. The mesh cannot fold over itself like a curling breaker. See [Chentanez and Müller on height-field dynamics](https://matthias-research.github.io/pages/publications/hfFluid.pdf) and [Ottosson on local water interaction](https://media.contentapi.ea.com/content/dam/eacom/frostbite/files/water-interaction-ottosson-bjorn.pdf) for the approaches behind the solver and moving grid.

Visual references include [Long Lake](https://commons.wikimedia.org/wiki/File:2023-05-29,_Long_Lake_of_Thurston_County,_Washington,_video01.webm), [Churchbank Weir](https://commons.wikimedia.org/wiki/File:Churchbank_Weir.webm), [the Icelandic coast](https://commons.wikimedia.org/wiki/File:Ocean_waves_at_L%C3%A6kjavik_beach,_Iceland.webm), [rain on water](https://etc.usf.edu/clipvideo/3398-rain-and-ripples) and [the Blue Angels' low pass](https://www.military.com/video/aircraft/jet-fighters/blue-angels-low-pass-over-water/1090049790001). Watch the delay between the jet passing and the spray rising into wind-blown mist.

### Impacts

Press **J** and hold **W** to hit the water, or hold **E** from the low pass to catch a wingtip. After impact, press **Space** to return to the nearest carrier or **R** for the runway.

On a crash, JSBSim hands the jet's velocity, attitude and rotation to `crates/vector/src/crash.rs`. Motion continues at 120 Hz. Speed into and along the surface determines which of the jet's 13 sections break away. Off-centre hits impart spin, glancing hits carry debris downrange, and hard ground contacts crush sections along the contact normal. Water drag increases with immersion. A gentle ditch can leave the aircraft intact and floating; detached pieces sink.

The hull's slide leaves scratches on paving and raised banks of soil on soft ground. Strong enough impacts ignite spilled fuel after the initial strike. Patches burn out separately, smoke follows the wind and the scorched path remains until reset. The damage is visual; it doesn't change the collision grid.

Visual references: [Sandia's F-4 barrier test](https://www.sandia.gov/news/videos/legacy-footage/) for rapid crushing, the [NASA/FAA 720 controlled impact](https://commons.wikimedia.org/wiki/File:Controlled_Impact_Demonstration_2.ogv) for sliding and ignition, and the [Coast Guard recording of Flight 1549](https://commons.wikimedia.org/wiki/File:Flight1549CrashAndRescue.ogv) for spray trailing a shallow entry. The contact shapes and failure thresholds are gameplay approximations, not a calibrated structural model.

### Anti-aliasing, reflections and shadows

Press **J** to skim the channel. Look below the jet for its reflection and to the right for its shadow. Pull up gently within a few seconds: this is a trimmed flight, not an altitude hold. **O** returns to 800 ft, where the reflected jet normally falls below the chase camera's field of view.

The main view combines 4× MSAA with eight subpixel offsets. [Strata’s temporal.rs](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/core/src/temporal.rs) tracks camera motion across map seams separately from the jet. [Strata’s optics.wgsl](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/shaders/optics.wgsl) selects the nearest covered depth sample, rejects mismatched history and limits previous color against the current 3 × 3 neighborhood. Rapid motion and heat distortion reduce history weight. Camera changes, resets and resizing clear history.

The sea uses a single-sample planar reflection of the terrain, ships, aircraft and low-altitude exhaust. Its viewport shrinks from at most 1,024 × 640 with projected resolution and the distance to the nearest possible water. Reflected clouds use one quarter of each active dimension. Near the water, the mirror reprojects the main cloud volume where the camera can see the same sky. Off-screen rays integrate their own cloud light. When the camera and aircraft are nearly stationary it can reuse the last mirror for up to 31 ms, while wave motion and the main view continue updating. The renderer filters just the active region through six mip levels, accounting for the size of the active viewport. The reflection fades to sky from 1.4 to 6 km, or sooner at grazing angles where a pixel covers 3–23 m of water. Sampling the long waves at two points along that footprint preserves swells after smaller ripples disappear. The approach draws on [Epic's planar reflection controls](https://dev.epicgames.com/documentation/en-us/unreal-engine/planar-reflections-in-unreal-engine?application_version=5.4) and [The Technical Art of Sea of Thieves](https://dl.acm.org/doi/pdf/10.1145/3214745.3214820) for backlit crests and shallow-water color.

[Strata’s reflections.wgsl](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/shaders/reflections.wgsl) also captures a 384 × 192 panoramic view at the jet using the terrain height field, sea and clouds. Glass and metal sample different levels of detail according to roughness. This probe supplies distant radiance, including the sky when a local ray misses. The local pass is separate.

On Medium and above, enabling **Ray-traced reflections** adds local triangle intersections to the canopy and polished paint, as well as to wet pavement and decks. [Strata’s trace](https://github.com/obliqueco/strata/tree/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/trace) builds a surface-area-heuristic hierarchy and traverses it in WGSL, without a hardware ray-tracing extension. `crates/vector/src/shaders/traced.wgsl` shades the hits and tests sunlight visibility. The wet-surface pass projects a small working area around the reflected jet, traces the airframe, gear and stores, and filters the result by roughness. This is hybrid rendering: terrain and aircraft visibility are rasterized, the sea uses its planar mirror, and wreckage falls back to the environment. It is not full-scene path tracing.

### Lighting and engine effects

Hold **Shift** for two seconds, then press **C** twice to see the exhaust from the side. As the engine spools up the petals narrow, then open in afterburner. Dry thrust produces hot metal and refractive shimmer rather than a sustained flame. `crates/vector/src/heat.rs` tracks the metal temperature: it climbs from dull red toward white in afterburner, settles at a level set by core RPM and augmentation, and cools by radiation, so red lingers after the throttle closes. The two visual nozzles share the F100's engine state.

The renderer accumulates light in a linear, floating-point buffer. A 1,024² sun shadow map follows the moving control surfaces. Skylight, direct sunlight, cloud cover and reflected light affect the aircraft, sea and terrain. `crates/vector/src/shaders/models.wgsl` drives the emissive turbine rings, navigation lights and beacon. `crates/vector/src/shaders/effects.wgsl` integrates emission through two bounded, turbulent exhaust volumes. Pressure and augmentation change the expansion and shock spacing. The alpha channel carries the heat-distortion mask. This is a visual approximation, not a compressible-flow solver.

[Strata’s optics.wgsl](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/shaders/optics.wgsl) isolates bright highlights with a soft threshold and spreads them over progressively smaller textures. Combining four blur scales gives small lights a tight glow and bright exhaust a wider halo. The shader adds bloom to the heat-distorted scene before filmic tone mapping, grades shadows cool and highlights warm, then converts to sRGB. The vignette darkens the edges after temporal anti-aliasing, so it stays fixed to the camera. The HUD is drawn separately.

The visual references were [Microsoft Flight Simulator 2024's discussion of sky, cloud and light color](https://www.flightsimulator.com/msfs2024-preorder-now-available/) and its [SDK's heat-deformation materials](https://docs.flightsimulator.com/msfs2024/retail/devmode/editors/material-editor/the-material-inspector/). See also [GPU Gems on volume integration and blending](https://developer.nvidia.com/gpugems/gpugems/part-vi-beyond-triangles/chapter-39-volume-rendering-techniques).

### Lens effects

- Press **R** and hold **Shift** in Chase. Each loaded tyre throws grit from its contact point. Speed, strut compression, steering, slip, braking and the surface change the spray. Try the grass beside the runway for more dirt.
- Press **J** and stay in Chase to fly through sea spray. Switch to Wide to see the same pass from outside the spray. A water impact also throws droplets from the strike point.
- Press **K**, then **C** three times for Chase above the clouds. The flare follows the sun. The renderer samples brightness and depth across the solar disc, so clouds and solid objects can cut the flare.

[Strata’s flare.rs](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/flare.rs) precomputes pairs of internal reflections using [Lee and Eisemann’s first-order ray transfer method](https://publications.graphics.tudelft.nl/papers/335). The lens is based on the [22 mm Nakamura wide-angle prescription](https://github.com/mmp/pbrt-v4-scenes/blob/master/lenses/wide.22mm.dat), with a flat cover glass and a stopped-down iris. Each row of `SURFACES` gives signed radius and spacing in mm, refractive index, and a simulated coating wavelength in nm (zero skips reflection). The model estimates the size, position, light density and colour spread of each ghost. It is not a calibrated replica of a particular camera.

[Strata’s lens.wgsl](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/shaders/lens.wgsl) clips those reflections against the pupils and iris and adds veiling glare and a [seven-blade sunstar](https://phillipreeve.net/blog/best-lenses-for-sunstars/). Just beyond the frame it estimates sunlight from cloud transmission and the nearest edge’s depth. Once the bloom pyramid is built, [Strata’s optics.rs](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/optics.rs) reuses its quarter-resolution first level for the flare. The result is added in linear light before filmic tone mapping, so bright clouds wash out faint reflections.

`crates/vector/src/spray.rs` tracks up to 2,048 airborne particles and 384 wind-blown mist clouds, with a combined draw limit of 2,048. `crates/vector/src/lens.rs` tests particle paths against a moving plane one metre in front of the active camera. Only incoming crossings inside the frame leave marks. Water refracts the scene; grit sticks and fades. Pausing freezes the marks. Changing cameras clears the glass but not the airborne particles; resetting clears both. Moving the photo camera away from the flight camera hides the original lens marks. [Strata’s lens.wgsl](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/shaders/lens.wgsl) draws up to 384 marks and the wet tracks behind running drops after temporal reconstruction, outside its history and below the HUD.

Rain lands on the glass through `Lens::bead`. Fine beads cling to the glass. A drop landing on another bead merges with it, and larger drops run under gravity and airflow, leaving thin, broken tracks. Refraction bends the image behind each bead, and the highlights follow the sky brightness and light direction.

### Contrails and wing vapor

- **K** starts a new, trimmed cruise flight. Allow a few seconds for the wake to develop, then roll for half a second and pull up to see it curve. The initial gap is hot exhaust that has not cooled enough to freeze.
- **O** returns to the warm coast. Pull **S** for about 0.6 seconds for short wingtip wisps. Even at full afterburner, level flight here should not leave long white ice trails.

`crates/vector/src/wake.rs` runs on the 120 Hz flight clock. The [Schmidt–Appleman criterion](https://elib.dlr.de/32128/1/mz-96.pdf) tests whether a mixing line reaches liquid saturation. The slope uses static pressure, 1.24 kg water per kg fuel, 43 MJ/kg fuel and the ratio of useful propulsive power to fuel power (bounded during transients). Temperature and pressure come from JSBSim; humidity is a synthetic marine layer and upper-level moisture bands moving with the mean wind, not live weather.

The model uses [Schumann et al.'s measured dilution law](https://elib.dlr.de/8918/1/at-env-3097-1998.pdf) to estimate cooling, entrained air and plume radius. Below the freezing threshold it estimates available ice from the water budget relative to ice saturation. Subsaturated air erodes a trail; ice-supersaturated air can sustain it. A separate wingtip calculation uses lift-derived circulation, an assumed 28 cm vortex core and adiabatic expansion. It produces transient liquid condensation, not engine smoke.

The renderer deposits paired particles in unwrapped, wind-relative coordinates, estimates vortex descent and draws depth-tested billboards with volume noise and atmospheric attenuation. Switching cameras preserves the wake, pausing freezes it and resetting clears it. The particle budget retains at most 45 seconds of wake; that is a rendering limit, not a prediction of real contrail lifetime. Crystal size, mixing, vortex decay and light scattering are approximations. See [Schumann & Heymsfield on contrail evolution](https://journals.ametsoc.org/view/journals/amsm/58/1/amsmonographs-d-16-0005.1.xml).

### Volumetric weather

In **Storm**, press **O** and climb above the coastal hills to see the shape of the nearest cumulonimbus. Look for a low, dark base, billowing sides and a spreading anvil. There are also low banks of cumulus, a thicker rain deck in **Rain**, patches of mid-level cloud and high, thin wisps.

[Strata’s storm.rs](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/world/src/storm.rs) places three storm groups across the 81.92 km square world. The world seed varies their positions, sizes, heights and directions. A compact growing tower, a cluster of rising turrets and a mature storm with a spreading anvil leave long stretches of open sky between them. See the [WMO aircraft observations](https://cloudatlas.wmo.int/en/observation-of-clouds-from-aircraft-descriptions-cumulonimbus.html) and [NASA photograph from above](https://science.nasa.gov/earth/earth-observatory/cumulonimbus-cloud-over-africa-8542/).

One map drifts with the prevailing wind. Its two channels describe the broken rain deck and the storm bases. Each contributes rain independently, so going directly from clear weather to an isolated storm doesn't put a rain sheet across the whole sky. The renderer, jet and camera sample the map at their own positions. The weather pauses with the flight.

The layers are shaped after the [WMO cloud genera](https://cloudatlas.wmo.int/en/principles-of-cloud-classification-genera.html). Low cumulus rolls have flatter bases and rising edges. They merge into stratocumulus and smoother stratus, with deeper nimbostratus over rain. Higher up, altocumulus tufts and altostratus sheets drift separately from the low deck. The ice layer mixes cirrus streaks, small cirrocumulus patches and a cirrostratus veil. These are procedural approximations, not a live forecast.

The renderer integrates extra drift aloft rather than rotating the whole sky when the wind turns. Near ridges, upwind terrain height and slope lift and divert low cloud. Local eddies turn the edges of clouds over, inspired by [NASA's cloud streets](https://science.nasa.gov/earth/earth-observatory/great-lakes-cloud-streets-149339/). Cumulonimbus towers grow at different rates before the anvil fans out downwind. The sequence follows [NOAA's thunderstorm stages](https://www.noaa.gov/jetstream/thunderstorms/life-cycle-of-thunderstorm), compressed to the game's weather cycle.

[Strata’s weather.wgsl](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/shaders/weather.wgsl) groups low clouds into bands along the prevailing wind. They share a ragged base, with taller crowns where moist air rises and thinner wisps at the edges. The sunlight volume stores the signed distance to the cloud surface and the water content alongside two measures of light transmission. This lets distant clouds keep a distinct outline instead of fading into a blur. The same volume shades the sea, hills and aircraft.

[Strata’s cloud_noise.wgsl](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/shaders/cloud_noise.wgsl) adapts [Overclock.js’s cloud detail](https://github.com/Cookiebubba/Overclock.js/tree/e2c84df5ef2264b46ee386291780b9ebbe94620a/engine/src/clouds) into a repeating 3D texture with six levels of detail. Rounded billows and torn fibres move over the surface. The renderer samples the cloud 43 m and 151 m toward the sun to shade individual billows, then uses cached sunlight for the rest of the path. During flight it refreshes one strip per frame, blending each strip over 16 frames in a 12 MiB ring buffer. A hard cut such as a time switch discards the old strips. Reprojection accounts for wind drift and camera movement, weighting distance by the cloud opacity along each ray.

Each frame, a WebGPU compute pass ray-marches the first 18 km for one cell in each 4 × 2 block (2 × 2 for photo mode and the highest detail) and reprojects the rest from the previous frame. A camera cut discards that history. It stores accumulated light and transmittance at 16 distances along each ray in the selected cloud grid, with longer steps below the cloud base. Surfaces sample at their own distance, so a cloud behind a ridge cannot wash out that ridge. A coarser pass extends cloud visibility toward the curved horizon, from about 35 km at low altitude to 78 km at cruising height. The reduced resolution and approximate multiple scattering keep the cost down, at the expense of softer detail at cloud edges.

References: Guerrilla's [Nubis](https://advances.realtimerendering.com/s2017/Nubis%20-%20Authoring%20Realtime%20Volumetric%20Cloudscapes%20with%20the%20Decima%20Engine%20-%20Final%20.pdf) for cloud shaping, [Frostbite's sky and cloud rendering](https://media.contentapi.ea.com/content/dam/eacom/frostbite/files/s2016_pbs_frostbite_sky_clouds.pdf) for light integration, and [Epic's volumetric cloud guide](https://dev.epicgames.com/documentation/unreal-engine/volumetric-cloud-component-in-unreal-engine?lang=en-US) for shadow caching.

### Rain and lightning

[Strata’s storm.rs](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/world/src/storm.rs) passes the weather to [Strata’s precipitation.wgsl](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/shaders/precipitation.wgsl). Raindrops have no buffers: the vertex shader computes each one from its index inside two boxes that wrap around the camera, and stretches it along its motion relative to the camera. They are drawn after temporal reconstruction, which would erase thin streaks, and test the scene depth themselves. Nothing is drawn in dry air or above the clouds. Rain on the lens uses the marks described under [Lens effects](#lens-effects).

The jet tracks its own wetness separately from the ground. `crates/vector/src/runoff.rs` moves up to 2,048 beads over the paint and canopy triangles at the flight simulation rate. Gravity, acceleration and relative airflow act along the surface. Small drops cling, touching drops merge, and water leaving an edge falls as spray. The material adds finer stationary beads up close and bends reflections along the wet tracks. Moving the camera does not drive the water.

Look near the water in a shower to see drops hit, rebound and send out rings. `crates/vector/src/shaders/rain.wgsl` gives each impact a position and a time independent of camera motion. The slopes from nearby drops add before reflection and refraction, so crossing ripples can reinforce or cancel each other. This also drives ripples on wet decks and pavement. Only nearby large drops have individual splash geometry; the distant rain streaks are a separate effect. Lightning lights the cloud near the strike and flashes at most twice to avoid strobing.

### Rainbows

The [primary and secondary bows](https://www.weather.gov/fgz/Rainbow) are centred opposite the sun. Red is on the outside of the primary (about 42° from the centre) and the inside of the fainter secondary (about 51°). More light returns inside the first bow and outside the second, leaving Alexander’s dark band between them. In flight you can see parts of the circle below the horizon.

At startup [Strata’s rainbow.rs](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/rainbow.rs) traces [one and two internal reflections](https://www.physics.harvard.edu/resource/sol81pdf) through spherical drops at 5 nm intervals from 380 to 740 nm. It uses Snell’s law with [Daimon and Masumura’s water dispersion at 20 °C](https://refractiveindex.info/?shelf=main&book=H2O&page=Daimon-20.0C), and [Fresnel transmission and reflection for both polarisations](https://www.europhysicsnews.org/articles/epn/pdf/2006/01/epn06103.pdf). Each ray represents a ring of the drop’s projected area. Its power is divided by the outgoing solid angle, weighted by a 5,772 K solar spectrum and [CIE colour matching functions](https://jcgt.org/published/0002/02/01/), then averaged over the sun’s 0.53° disc.

[Strata’s weather.wgsl](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/render/src/shaders/weather.wgsl) samples that table once per view ray. Each step through rain adds light in proportion to the local drop density and direct sunlight surviving cloud and terrain shadows. The incoming rain attenuation assumes the local shower’s vertical profile along the slant path. The view path uses the usual volume transmittance, so only drops in front of a surface contribute. This is single scattering in geometric optics, not a wave simulation: it does not resolve diffraction fringes or distorted drops.

### Sun, moon and lamps

[Strata’s daylight.rs](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/world/src/daylight.rs) turns the time of day into one key light, the sun by day and the moon by night. They swap at twilight, when neither casts any light. Hill shadows are swept over the terrain a few lines per frame, and the carrier shadow is redrawn as the light moves. The moon is always opposite the sun, so it is always full. `crates/vector/src/shaders/lamps.wgsl` holds the headlights and cabin light. The headlights do not cast shadows.

## Flight audio

`src/audio.ts` mixes recordings of steady rain, drops striking glass, wind and thunder. Nose view brings out the patter on the canopy and muffles the outside air. Rain follows local precipitation and altitude, and the wind layer eases back at speed. Thunder comes from the direction of the flash and sounds softer and less sharp with distance.

Press **M** to mute or unmute. With headphones, start on the carrier (**1**) and listen for machinery and water near the island. Hold **Shift** for the catapult release and shuttle run. On a carrier approach (**2** or **3**), the cable snaps taut and pays out only when the hook catches. Press **R** to compare the quieter airfield. Steer with **A / D** or brake with **X** to hear the tires scrub. As speed rises the taxi sound blends into runway rumble, with bumps spaced like the six-metre slabs on land, not on deck. The rolling sound follows strut compression and falls away as the wheels unload. **T** sets up a runway landing: listen for the main wheels chirping and the nose settling separately.

Hold **Shift** to spool up through dry thrust into afterburner. `src/audio.ts` tracks intake and turbine pitch from core RPM, exhaust from net thrust and burner ignition, roar and crackle from actual augmentation and power. Dynamic pressure drives wind speed and level. Sideslip shifts the stereo image, while flap and speed brake deflection, incidence and load increase buffet. **L** starts the gear hydraulics and the latches sound as the gear unlocks and seats. **C** changes the balance: Chase emphasizes exhaust, Nose muffles the engine and Gear brings the wheels forward. Only survivable crashes play an impact sound. Reset stops any remaining effects.

`crates/vector/src/view.rs` puts the airframe, intake, two nozzles, three wheel assemblies, apron and nearest ship into the rendered camera's coordinates. Web Audio renders each direct and reflected path separately through headphone HRTFs. The intake and exhaust project in opposite cones. Path length and JSBSim air temperature set propagation time. Moving paths change pitch through the delay line; a camera cut fades across the jump instead of bending pitch. Wind and Nose-view canopy vibration stay local to the listener. An impact stays at the contact point as the camera moves.

Menus, panels and toolbar controls click, tick or thump as you use them. `src/clicks.ts` synthesizes these sounds in the browser with recipes from [click-generator](https://github.com/TheoSlater/click-generator). They follow the sound toggle and volume. `src/listening-space.ts` uses two virtual speakers and image sources for first and second reflections in a small room. Cockpit alerts, canopy patter and local airflow use a tighter enclosure. These cues stay with the listener, so a hill cannot block a warning.

`crates/vector/src/acoustics.rs` and `crates/vector/src/acoustics/rays.rs` trace sound against terrain triangles, mean sea level, the half-metre carrier collision grid and ellipsoids placed at individual tree and rock instances. Foliage attenuates by the distance travelled through each crown. A solid obstruction suppresses the direct sound and blocks reflected paths. The fuselage casts a separate acoustic shadow. Steel, water, pavement, rock, soil and foliage have different reflection strengths, scattering and high-frequency losses.

Aircraft, weapons, fires, thunder, carrier and airfield ambience, outdoor rain and wind use the same world tracer. Rain is represented by a source above the listener and wind by an upwind source, not by individual drops or gusts. The tracer checks the full direct path and both legs of the ground or water reflection. It also casts 48 rays nearby, or 16 from the listener for sources beyond 540 m, to find additional first and second bounces. The mixer keeps the strongest arrival at each bounce, separately on each side for mounted sounds. Reflected paths can travel up to 540 m farther than the direct path. Muting skips the world ray pass.

Press **C** to select **Flyby** at speed. The camera holds a point ahead and to one side of your flight path and tracks you as you pass. Listen for the delay between seeing the aircraft go by and hearing the pitch fall. The same system handles your jet, opponents and airshow formations. Each distant fighter mixes four continuous layers: rumble, intake, exhaust and crackle. RPM and augmentation drive your engine; speed, climb, bank, launch state and damage estimate AI load. High frequencies fade first, with the last rumble fading out between 6 and 8 km of sound travel.

[Strata’s lib.rs](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/crates/audio/src/lib.rs) keeps up to 30 seconds of motion and engine power. It finds when a sound travelling with the wind would reach the camera now, extrapolating from the oldest velocity for earlier times. The emission position sets direction and range. Source and listener velocities set Doppler pitch. Reflections add only the extra travel time. The model uses uniform wind and sound speed for each calculation, not atmospheric layers or diffraction.

The third formation flies at 390 m/s. Ahead of a supersonic jet's Mach cone you can see it without hearing its engine. When the cone reaches the listener, two emission times can arrive together. The mixer generates a short positive-to-negative pressure pulse (an N-wave) with duration and strength based on speed and distance. It passes through the same filtering, obstruction and reflection paths as the engine. This approximates a sonic boom, not a fluid simulation. Neither switching cameras nor crossing Mach 1 by itself triggers a boom.

The loops in `public/audio` have 150 ms of wrapped audio at each end. At decode time the mixer blends the matching continuation back into the first 75 ms with complementary weights. Loops start at independent phases. Idle, intake, exhaust, wind and deck ambience each crossfade between two different recordings with unequal periods. Their balance, level and pitch drift smoothly, with much tighter pitch limits on the turbine and compressor so RPM remains audible. Mechanical one-shots vary in pitch and level; warning voices do not.

The missile sounds use recordings, not oscillators. The rail click precedes the ignition roar. The motor loop follows the strongest audible missile. The impact mix combines a sharp crack, low-frequency body, stereo reflections and delayed falling metal. Distance rolls off the highs and delays the report. A separate fire loop follows the location and intensity of the burn, so a salvo does not stack identical loops.

`wire.mp3` uses the hook catch, line pulling taut and reel payout from a land-based arrestment at MCAS Yuma. The edit combines the cable-side recordings around 00:25 and 00:30 with the reel recording at 00:32–00:38, shortened to fit the carrier stop. The mixer plays it once on hook engagement, lowers the tire noise during arrest and fades the payout as the jet slows below 24 kt.

Recordings were excerpted, filtered, levelled and layered for the simulator. The Freesound sources are [CC0](https://creativecommons.org/publicdomain/zero/1.0/). The F110 test is a public-domain U.S. Air Force recording, not the exact F100 engine modelled by JSBSim.

| Audio | Recordings |
| --- | --- |
| Rain | [Steady rain in Zeist](https://freesound.org/people/hz37/sounds/393728/) by hz37 |
| Canopy rain | [Soft Rain on Car Windshield](https://freesound.org/people/eRobb4/sounds/344463/) by eRobb4 |
| Thunder | [Thunder Clap OWB KY](https://freesound.org/people/Dave%20Welsh/sounds/194364/) by Dave Welsh |
| Ground proximity | [Pull up recording](https://commons.wikimedia.org/wiki/File:飛行機のPull_upの音声.wav) by Okomedayo-13, CC0. Split into terrain and pull-up clips, filtered and levelled. |
| Lock and release | [Radio Roger](https://freesound.org/people/areniporgen/sounds/700160/) by areniporgen and [DSLR Camera Shots](https://freesound.org/people/qubodup/sounds/238958/) by qubodup |
| Ignition and motor | [Missile launch at LC-33](https://www.dvidshub.net/video/795674/missile-launch-lc-33) by John Drew Hamilton, White Sands Missile Range Public Affairs, via DVIDS (public domain), [Rocket Launch](https://freesound.org/people/qubodup/sounds/840511/) by qubodup and [Firework Launch (2)](https://freesound.org/people/LukaCafuka/sounds/750685/) by LukaCafuka |
| Missile impact | [Mountain blast](https://freesound.org/people/felix.blume/sounds/251401/) and [open mine blast](https://freesound.org/people/felix.blume/sounds/475780/) by felix.blume, [Explosion with debris](https://freesound.org/people/sidohzen/sounds/165808/) by sidohzen and [Scrap metal dropping](https://freesound.org/people/SamsterBirdies/sounds/587443/) by SamsterBirdies |
| Fire | [Bonfire](https://freesound.org/people/yaros_nov/sounds/434026/) by yaros_nov, [Fire Crackle and Flames 001](https://freesound.org/people/TheWoodlandNomad/sounds/363093/) by TheWoodlandNomad and [Fire ambience](https://freesound.org/people/ahriik/sounds/508110/) by ahriik |
| Airfield | [Small island airport](https://freesound.org/people/Anya_Media/sounds/873190/) by Anya_Media and [Runway Ambience](https://freesound.org/people/clif_creates/sounds/251977/) by clif_creates |
| Taxi, runway, tire scrub | [Tires car without an engine](https://freesound.org/people/petruchio_ru/sounds/188507/) by petruchio_ru and [Screeching tyres](https://freesound.org/people/johnnydekk/sounds/614627/) by johnnydekk |
| Touchdown | [Airplane Tire Skid](https://freesound.org/people/craigsmith/sounds/479498/) by craigsmith |
| Arresting wire | [Arrestment At Marine Corps Air Station Yuma](https://www.dvidshub.net/video/484923/arrestment-marine-corps-air-station-yuma) by Cpl. Charnelle Smith, U.S. Marine Corps, via DVIDS (public domain) |
| Hydraulics | [Landing gear](https://freesound.org/people/Ramstar757/sounds/763119/) by Ramstar757 |
| Turbine, intake | [Belgian F‑16 startup and idle](https://freesound.org/people/ikbenraar/sounds/322178/) by ikbenraar |
| Engine distress | [F‑4 Phantom engine run-up](https://freesound.org/people/StoneyJ/sounds/104883/) by StoneyJ, CC0 |
| Damage thud | [Heavy Bag Drop Dirt](https://freesound.org/people/burbujafilms/sounds/392008/) by burbujafilms, CC0 |
| Intermittent engine sputter | Bursts from [F16 takeoff 4](https://freesound.org/people/Sandermotions/sounds/276296/) by Sandermotions, CC0 |
| Turbine, exhaust, afterburner | [177th Fighter Wing F110 engine test](https://commons.wikimedia.org/wiki/File:General_Electric_F110-GE-100_-_177th_Fighter_Wing_gas_turbine_engine_testing.ogv) by Andrew Moseley, New Jersey Air National Guard |
| Exhaust | [F16 takeoff 1](https://freesound.org/people/Sandermotions/sounds/275990/) by Sandermotions |
| Afterburner | [Two Royal Dutch Air Force F‑16s](https://freesound.org/people/Rudmer_Rotteveel/sounds/343746/) by Rudmer_Rotteveel |
| Wind, buffet | [Heavy gusts of wind](https://freesound.org/people/SamsterBirdies/sounds/565140/) by SamsterBirdies and [Aircraft-Glider](https://freesound.org/people/craigsmith/sounds/437745/) by craigsmith |
| Terrain impact | [Large explosion](https://freesound.org/people/SamsterBirdies/sounds/592000/) by SamsterBirdies, [Real explosion recording](https://freesound.org/people/modusmogulus/sounds/784163/) by modusmogulus and [S17-28 Large explosion with debris](https://freesound.org/people/craigsmith/sounds/674899/) by craigsmith |
| Water impact | [5 meters dive](https://freesound.org/people/bruno.auzet/sounds/529794/) by bruno.auzet, [Crashing Waves into Rocks 1](https://freesound.org/people/amholma/sounds/376799/) by amholma and [water movements big splashes and waves](https://freesound.org/people/kyles/sounds/637952/) by kyles |
| Fighter rumble, exhaust detail and plume | [F16 takeoff 3](https://freesound.org/people/Sandermotions/sounds/276290/), [F16 takeoff 2](https://freesound.org/people/Sandermotions/sounds/276291/) and [F16 takeoff 4](https://freesound.org/people/Sandermotions/sounds/276296/) by Sandermotions |
| Original flyby recording (no longer triggered) | [Jet Plane Flyby](https://freesound.org/people/qubodup/sounds/189446/) by qubodup, CC0 |
| Alternate idle core | [Idle F-22 Jet Plane](https://freesound.org/people/qubodup/sounds/187734/) by qubodup |
| Alternate fan and exhaust | [F16 taxi](https://freesound.org/people/Sandermotions/sounds/276295/) and [F16 takeoff 4](https://freesound.org/people/Sandermotions/sounds/276296/) by Sandermotions |
| Alternate airflow | [Storm Boelo Heavy Wind Gusts 3](https://freesound.org/people/SignatureSoundsOrg/sounds/876000/) by SignatureSoundsOrg |
| Water around the carrier | [Ocean Lake Sea Shore Waves](https://freesound.org/people/GLM_KG/sounds/240645/) by GLM_KG |

The appearance of U.S. Department of War (DoW) visual information does not imply or constitute DoW endorsement.

## Materials

The nine JPEGs in `public/materials` are original 1K downloads from [Poly Haven](https://polyhaven.com/license) under [CC0](https://creativecommons.org/publicdomain/zero/1.0/).

| Material | Use |
| --- | --- |
| [Rock Face 03](https://polyhaven.com/a/rock_face_03) | Triplanar cliffs and wet shoreline |
| [Aerial Grass Rock](https://polyhaven.com/a/aerial_grass_rock) | Vegetation on gentler slopes |
| [Coast Sand Rocks 02](https://polyhaven.com/a/coast_sand_rocks_02) | Beach and shallow seabed |

Each set includes diffuse, OpenGL normal and packed ambient occlusion, roughness and metallic maps. `src/materials.ts` decodes the terrain scans locally at their native 1,024 px resolution with eleven mip levels. [Strata’s textures.ts](https://github.com/obliqueco/strata/blob/a0e2416f0b96769c44943723563cbcbf5f741ebe/web/textures.ts) repacks each mip so the shader can fetch a full material in two reads or grain, slope and occlusion in one. The shader blends triplanar rock, grass and sand using texture gradients and GGX lighting. Fine surface grain fades out first; distant terrain uses the broad biome color without the scan lookups. No external asset service is required during flight.

On WebGPU devices with BC compression, Flight streams five 8,192 × 8,192 layers after the first frame (about 177 MB transferred and 427 MiB of GPU memory). Each `.bc7` file is a gzip stream of BC7 RGBA blocks, largest mip first, down to 4 × 4. Serve the files as binary data, not with a `Content-Encoding: gzip` header. Texture gradients select the mip level at each pixel. The initial materials remain available if streaming is unsupported or fails.

The first three layers are the Kestrel's re-baked livery, tangent-space normal and packed occlusion/roughness/metallic maps. The fourth packs fine luminance variation from the 8K versions of the three Poly Haven scans above into RGB, in rock, grass, sand order. The last layer packs `carrier.blend`'s three 8,192 × 2,048 deck maps above the hull and fittings' original color and normal maps. Re-exporting a GLB alone does not update these high-resolution maps.

Epic's additional WebP maps pack tangent normal XY and relative brightness from the 2K CC0 Poly Haven scans [Cliff Side](https://polyhaven.com/a/cliff_side), [Aerial Rocks 04](https://polyhaven.com/a/aerial_rocks_04), [Leafy Grass](https://polyhaven.com/a/leafy_grass) and [Coast Land Rocks 01](https://polyhaven.com/a/coast_land_rocks_01) into 1,024² layers. `woodland.webp` combines four conifers adapted from rubberduck's [high-res tree textures](https://opengameart.org/content/high-res-tree-textures) (CC0) with four procedurally branched broadleaf crowns. `tufts.webp` contains four procedural grass clumps. Their blue channels store coverage.

## Verify and build

```sh
npm test
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo clippy --target wasm32-unknown-unknown -- -D warnings
npm run build
npm run preview
```

## Deployment

Vector is a static site. It needs HTTPS for WebGPU, but no backend, API keys or runtime configuration. Use a WebGPU-capable browser with hardware acceleration. `localhost` also works for testing.

### Vercel

1. In [Vercel → New Project](https://vercel.com/new), import `obliqueco/flight` or your own fork.
2. Keep the project root at `./` and select Node.js 24.x. Leave the build overrides off. `vercel.json` selects Vite, installs with `npm ci`, runs `bash tools/build-site.sh` and publishes `dist/`. The Linux build sets up Rust, the WebAssembly target and the matching `wasm-bindgen` CLI. The JSBSim module is already built. Blender files are excluded from upload.
3. Choose **Deploy** when ready. Open the resulting HTTPS URL in Chrome, press **4** and check that the three fighters appear, sound starts and mouse steering works.

### Static build

[Build Vector](https://github.com/obliqueco/flight/actions/workflows/build.yml) tests the project and packages **vector-site** on pushes to `main` or manual runs. This workflow does not publish. The ZIP contains the contents of `dist/`, ready for HTTPS hosting at `/` or a subdirectory ending in `/`. Keep the JSBSim files, sources and licenses together. Serve `.wasm` as `application/wasm` and `.mjs` as JavaScript. Only the hashed files in `assets/` should be cached as immutable.
