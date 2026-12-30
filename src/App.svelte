<script lang="ts">
  import { onMount, untrack } from "svelte";
  import {
    devicePixelRatio,
    innerHeight,
    innerWidth,
  } from "svelte/reactivity/window";
  import { MediaQuery, SvelteSet } from "svelte/reactivity";
  import {
    Aperture,
    Volume2,
    VolumeX,
    Maximize,
    Minimize,
    Pause,
    Keyboard,
    Camera,
    Settings as Gear,
    EyeOff,
    TriangleAlert,
    RotateCw,
    X,
  } from "lucide-svelte";
  import { loadGame, type Simulation } from "./game";
  import { FrameLoop, type Tick } from "@strata/engine";
  import { flightConfig, loadFlight, type Flight } from "./flight";
  import {
    actionFor,
    isStart,
    label,
    pressed,
    readAxes,
    type Action,
    type Start,
  } from "./controls";
  import { readHud, type HudState } from "./hud";
  import { readWeapons, weaponFields, type WeaponState } from "./weapons";
  import Stores from "./Stores.svelte";
  import CombatHud from "./CombatHud.svelte";
  import FleetHud from "./FleetHud.svelte";
  import Controls from "./Controls.svelte";
  import FlightReport, { type Report } from "./FlightReport.svelte";
  import Hud from "./Hud.svelte";
  import Loading from "./Loading.svelte";
  import MainMenu from "./MainMenu.svelte";
  import JetSetup from "./JetSetup.svelte";
  import PauseMenu from "./PauseMenu.svelte";
  import PhotoMode from "./PhotoMode.svelte";
  import Telemetry from "./Telemetry.svelte";
  import Settings from "./Settings.svelte";
  import {
    loadSettings,
    presets,
    renderSize,
    saveSettings,
    supportsRays,
  } from "./settings";
  import { EngineAudio } from "./audio";
  import { Clock } from "./daytime";
  import { Sky, windAt } from "./weather";
  import { ClickPlayer, clickFor, type Click } from "./clicks";
  import { referenceFlight } from "./reference";
  import { streamDetail } from "./materials";
  import "./style.css";

  const reference = referenceFlight(location.search);
  let settings = $state(reference?.settings ?? loadSettings());
  let saved = $state(true);
  let settingsOpen = $state(false);
  let fps = $state(0);
  const resolution = $derived(
    renderSize(
      innerWidth.current ?? 1,
      innerHeight.current ?? 1,
      devicePixelRatio.current ?? 1,
      settings.quality,
    ),
  );
  let photo = $state<"home" | "flight">();
  let studio = $state<PhotoMode>();
  let capture = $state.raw<{ width: number; height: number }>();
  const output = $derived(capture ?? resolution);
  const hdr = new MediaQuery("(dynamic-range: high)");
  const cameras = ["Chase", "Nose", "Flyby", "Wake", "Gear", "Wide"];
  const wideCamera = cameras.indexOf("Wide");
  const keys = new SvelteSet<string>();
  const axes = new Float32Array(5);
  const audio = new EngineAudio();
  const loop = new FrameLoop({
    step: reference ? 1 / 60 : undefined,
    adaptive: !reference || reference.adaptive,
  });
  const sky = new Sky(reference?.random);
  const clock = new Clock();
  let dark = $state(false);
  let canvas = $state<HTMLCanvasElement>()!;
  let sim = $state.raw<Simulation>();
  let flight = $state.raw<Flight>();
  let tuning = $state(false);
  let dirty = true;
  let hidden = $state(false);
  let ready = $state(false),
    paused = $state(false),
    help = $state(false),
    fatal = $state(false),
    replay = $state(false),
    settled = $state(false),
    fullscreen = $state(false);
  let menu = $state<"home" | "roam" | "scenarios" | "airshow">();
  let roam = $state(false);
  import Sandbox from "./Sandbox.svelte";
  import { bench, benchDamage, simulateBench } from "./sandbox";
  let sandbox = $state<ReturnType<typeof bench>>();
  let pins = $state.raw<Float32Array>();
  let airshow = $state(false);
  let airshowDogfight = $state(false);
  let airshowCount = $state(2);
  let idleShowcase = $state(false);
  let idleSeconds = 0;
  let current: Start = "carrier";
  let error = $state(""),
    notice = $state(""),
    camera = $state(0);
  let cues = $state<Float32Array>(new Float32Array(5));
  let hud = $state.raw<HudState>();
  let stores = $state.raw<WeaponState>();
  let following = $state(false);
  let airborne = $state(false);
  let showFlightTip = $state(false);
  let mouseTrigger = false;
  let captured = $state(false);
  let dragging = false;
  let report = $state.raw<Report>();
  const crashed = $derived(!!report);
  const blackout = $derived(fatal && !replay);
  const freshRecord = () => ({
    ticks: 0,
    topSpeed: 0,
    topAltitude: 0,
    topLoad: 0,
  });
  let record = freshRecord();
  let loading = $state([
    { name: "Scenery", done: false },
    { name: "Flight model", done: false },
    { name: "Aircraft", done: false },
    { name: "Carrier", done: false },
    { name: "Renderer", done: false },
  ]);
  async function track<T>(step: number, work: Promise<T>) {
    const result = await work;
    loading[step].done = true;
    return result;
  }
  const flapSettings = [-1, 0.5, 1, 0];
  let flapIndex = 0;
  let telemetry = $state.raw<ReturnType<Flight["telemetry"]>>();
  function updateInstruments(flight: Flight) {
    hud = readHud(flight, sim!.groundHeight(), sim!.carrierFix());
    if (telemetry) telemetry = flight.telemetry();
  }
  function recordFlight(flight: Flight, ticks: number) {
    record.ticks += ticks;
    record.topSpeed = Math.max(record.topSpeed, flight.peakSpeed);
    record.topAltitude = Math.max(record.topAltitude, flight.altitude / 0.3048);
    record.topLoad = Math.max(record.topLoad, flight.load);
  }
  function toggleHud() {
    if (!ready || blackout || help) return;
    hidden = !hidden;
    if (!hidden && flight && !crashed) {
      updateInstruments(flight);
      dirty = true;
    }
  }
  let stopped = $derived(paused || help || settingsOpen || !!menu || !!photo);
  const canSteer = $derived(
    ready &&
      !stopped &&
      !crashed &&
      !following &&
      airborne &&
      !airshow &&
      !sandbox &&
      !idleShowcase,
  );
  const gunsight = $derived(
    canSteer && camera < 2 && (settings.markers || !!stores?.total),
  );
  function releaseMouse(keepAim = false) {
    dragging = false;
    mouseTrigger = false;
    sim?.trigger(false);
    if (!keepAim) {
      sim?.releaseAim();
      if (flight) flight.aim = undefined;
    }
    if (document.pointerLockElement === canvas) document.exitPointerLock();
  }
  function captureMouse() {
    if (document.pointerLockElement !== canvas)
      canvas.requestPointerLock?.()?.catch(() => {});
  }
  function mouseDown(e: MouseEvent) {
    markActivity();
    if (
      e.target !== canvas ||
      !canSteer ||
      hidden ||
      (e.button !== 0 && e.button !== 2)
    )
      return;
    e.preventDefault();
    showFlightTip = false;
    if (document.pointerLockElement !== canvas) {
      dragging = e.button === 0;
      captureMouse();
      if (dragging) return;
    }
    if (e.button === 2) operate("lock");
    else mouseTrigger = true;
  }
  function mouseMove(e: MouseEvent) {
    if (e.movementX || e.movementY) markActivity();
    if (!canSteer || !flight || !sim) return;
    // A drag begun on the scene also works when pointer lock is unavailable.
    if (document.pointerLockElement !== canvas && !(dragging && e.buttons & 1))
      return;
    const dx =
      pressed(keys, "steerLeft") || pressed(keys, "steerRight")
        ? 0
        : e.movementX;
    const dy =
      pressed(keys, "pitchForward") || pressed(keys, "pitchBack")
        ? 0
        : e.movementY;
    if (!dx && !dy) return;
    const scale =
      flightConfig.mouseSensitivity *
      (pressed(keys, "fine") ? flightConfig.precisionScale : 1);
    flight.aim = sim.mouseAim(
      (dx * scale) / canvas.clientWidth,
      (dy * scale) / canvas.clientHeight,
      true,
    );
    showFlightTip = false;
  }
  $effect(() => {
    if (!canSteer) releaseMouse(stopped && !crashed && airborne && !following);
  });
  $effect(() => {
    if (!reference) saved = saveSettings(settings);
  });
  function applyQuality(engine: Simulation) {
    const level = capture ? "Epic" : settings.quality;
    const { cloudWidth, reflectionSteps, probeHz, raindrops } = presets[level];
    engine.setQuality(
      cloudWidth,
      reflectionSteps,
      probeHz,
      raindrops,
      level === "Epic",
      settings.rayTracing && supportsRays(level),
    );
  }
  $effect(() => {
    if (!ready || !sim) return;
    applyQuality(sim);
    dirty = true;
  });
  $effect(() => {
    if (!ready || !sim) return;
    loop.resize(sim, output, !reference && !capture && hdr.current, !!capture);
    dirty = true;
  });
  function applyWeather(cut: boolean) {
    const { cover, rain, wet, storm, peakRain, driftEast, driftNorth } = sky;
    const { east, north } = windAt(sky, airshow ? 0 : (flight?.altitude ?? 0));
    sim?.setFront(storm, peakRain, driftEast, driftNorth, sky.cellShare);
    sim?.setWeather(cover, rain, wet, east, north, cut);
  }
  $effect(() => {
    if (!ready) return;
    if (!untrack(() => menu)) {
      sky.transitionTo(settings.weather);
      return;
    }
    sky.choose(settings.weather, sim?.stormCell());
    applyWeather(true);
    audio.resetWeather();
    dirty = true;
  });
  $effect(() => {
    if (!ready) return;
    clock.choose(settings.time);
    sim?.setTime(clock.phase, true);
    dark = clock.dark;
    dirty = true;
  });
  const soundActive = $derived(
    ready && settings.sound && !stopped && !settled && !fatal,
  );
  function audioUnavailable() {
    settings.sound = false;
    notice = "Audio unavailable";
  }
  function resumeAudio() {
    if (soundActive) void audio.resume().catch(audioUnavailable);
  }
  $effect(() => {
    if (!settings.sound) audio.stopImpact();
    void audio
      .setVolume(soundActive ? settings.volume / 100 : 0, fatal)
      .catch(audioUnavailable);
  });
  function openSettings() {
    keys.clear();
    settingsOpen = true;
  }
  function toggleHelp() {
    keys.clear();
    help = !help;
  }
  function loadout(armed: boolean) {
    if (armed === settings.armed) return;
    settings.armed = armed;
    sim?.setArmed(armed);
    following = false;
    dirty = true;
  }
  // A deck start during free roam continues it. Any other start is a scenario.
  function reset(start: Start = "carrier", home = false) {
    if (!sim || !flight) return;
    if (start !== "carrier") roam = false;
    current = start;
    sandbox = undefined;
    menu = undefined;
    airshow = false;
    airshowDogfight = false;
    idleShowcase = false;
    idleSeconds = 0;
    hidden = false;
    if (start !== "dogfight") releaseMouse();
    mouseTrigger = false;
    showFlightTip = start === "dogfight";
    const { east, north } = flightConfig.weather;
    const northDeck =
      start === "northFinal" ||
      (start === "carrier" && !home && sim.nearNorthDeck());
    sim.reset(east, north);
    if (roam) sim.freeRoam(settings.enemies);
    if (start === "dogfight") settings.armed = true;
    sim.setArmed(settings.armed);
    following = false;
    stores = undefined;
    if (
      start === "carrier" ||
      start === "northFinal" ||
      start === "southFinal"
    ) {
      const approach = start !== "carrier";
      flight.startCarrier(sim.startCarrier(northDeck, approach), approach);
    } else if (start === "runway" || start === "final") {
      const approach = start === "final";
      flight.startRunway(sim.startAirfield(approach), approach);
    } else {
      sky.sample(sim.stormCell());
      if (start === "dogfight") flight.startAt(1600, 408);
      else if (start === "low") flight.startAt(16, 408, 105);
      else flight.reset(start === "cruise");
    }
    sim.track(0, flight.east, flight.north, flight.altitude, flight.pose);
    sky.sample(sim.stormCell());
    applyWeather(true);
    airborne = !flight.onGround && !flight.deck;
    if (start === "dogfight") {
      sim.scramble();
      if (!reference) captureMouse();
    }
    updateInstruments(flight);
    dirty = true;
    flapIndex = 0;
    audio.reset();
    loop.reset();
    record = freshRecord();
    recordFlight(flight, 0);
    report = undefined;
    replay = fatal = paused = settled = help = false;
    camera = start === "cruise" ? 3 : 0;
    keys.clear();
  }
  // On a friendly deck after a landing, return to the catapult in the same
  // flight. Anywhere else, begin again.
  function lineUp() {
    const deck =
      flight && flight.deck !== "ready" && !crashed
        ? sim?.relaunch()
        : undefined;
    if (deck === undefined || !sim || !flight) return reset("carrier");
    flight.startCarrier(deck);
    loop.reset();
    sim.track(0, flight.east, flight.north, flight.altitude, flight.pose);
    releaseMouse();
    airborne = following = mouseTrigger = paused = false;
    flapIndex = camera = 0;
    telemetry = undefined;
    audio.reset();
    keys.clear();
    updateInstruments(flight);
    dirty = true;
    click("launch");
  }
  function startSandbox() {
    reset("coast");
    pins = undefined;
    sandbox = bench();
  }
  function flySandbox() {
    if (!sandbox || !sim || !flight) return;
    const damage = benchDamage(sandbox);
    reset("coast");
    sim.setFailures(damage);
    flight.startAt(6000, 408);
    sim.track(0, flight.east, flight.north, flight.altitude, flight.pose);
  }
  function startRoam() {
    roam = true;
    reset("carrier", true);
  }
  function startScenario(start: Start) {
    roam = false;
    reset(start);
  }
  function startAirshow(count: number, dogfight: boolean) {
    if (!sim) return;
    menu = undefined;
    airshow = true;
    airshowCount = count;
    airshowDogfight = dogfight;
    hidden = true;
    loop.reset();
    audio.reset();
    sim.showcase(count, dogfight);
    sky.sample(sim.stormCell());
    applyWeather(true);
    dirty = true;
  }
  function openMenu() {
    roam = false;
    telemetry = undefined;
    reset("carrier", true);
    camera = wideCamera;
    menu = "home";
    airshow = false;
    idleShowcase = false;
    idleSeconds = 0;
  }
  function openPhoto() {
    if (crashed) return;
    const home = !!menu;
    if (home) reset("coast");
    keys.clear();
    photo = home ? "home" : "flight";
  }
  function closePhoto() {
    if (photo === "home") openMenu();
    loop.reset();
    photo = undefined;
    keys.clear();
    dirty = true;
  }
  function markActivity() {
    idleSeconds = 0;
    if (airshow) {
      hidden = true;
      return;
    }
    if (!idleShowcase) return;
    idleShowcase = false;
    hidden = false;
    camera = 0;
    dirty = true;
  }
  function pause() {
    if (crashed) reset();
    else paused = !paused;
    if (telemetry) dirty = true;
    keys.clear();
  }
  function cycle() {
    dirty = true;
    if (following) {
      following = false;
      return;
    }
    camera = (camera + 1) % cameras.length;
  }
  function operate(action: Action) {
    if (!flight || stopped || crashed) return false;
    switch (action) {
      case "camera":
        cycle();
        return true;
      case "lock":
        if (settings.armed && !following) sim?.toggleLock();
        return true;
      case "nextSection":
        if (settings.armed && !following) sim?.nextSection();
        return true;
      case "fire":
        if (!following && settings.armed && !flight.onGround) sim?.fire();
        return true;
      case "flares":
      case "chaff":
        sim?.release(action === "chaff");
        return true;
      case "missileCamera":
        if (stores?.canFollow) following = !following;
        return true;
      case "flaps":
        flapIndex = (flapIndex + 1) % flapSettings.length;
        flight.flapCommand = flapSettings[flapIndex];
        return true;
      case "airBrake":
        flight.brake = !flight.brake;
        return true;
      case "gear":
        if (!flight.onGround) flight.gearDown = !flight.gearDown;
        return true;
    }
    return false;
  }
  const clicks = new ClickPlayer();
  let heardFlight: typeof record | undefined;
  // Every new flight replaces the record, whichever control started it.
  function click(name: Click) {
    if (fatal) return;
    if (record !== heardFlight && !menu) name = "launch";
    heardFlight = record;
    if (settings.sound) clicks.play(name, settings.volume / 100);
  }
  const panels = () => [
    record,
    menu,
    help,
    settingsOpen,
    paused,
    photo,
    hidden,
    !!telemetry,
    camera,
    following,
  ];
  // Shortcuts sound like the buttons they stand for, but only if they did
  // something. Flying controls stay silent.
  function keyDown(e: KeyboardEvent) {
    if (sandbox) {
      if (e.code === "Escape") openMenu();
      return;
    }
    if (photo || tuning || e.defaultPrevented) return;
    markActivity();
    const before = panels();
    const sound = settings.sound;
    down(e);
    if (settings.sound !== sound) click("toggle");
    else if (panels().some((value, i) => value !== before[i]))
      click(e.code === "Escape" ? "back" : "tap");
  }
  function down(e: KeyboardEvent) {
    if (!ready || !flight) return;
    if (e.code === "Escape" && document.pointerLockElement === canvas) {
      e.preventDefault();
      return document.exitPointerLock();
    }
    const action = actionFor(e);
    if (!action) return;
    if (blackout && action === "camera" && !e.repeat) {
      loop.reset();
      replay = true;
      return;
    }
    if (
      fatal &&
      !isStart(action) &&
      action !== "pause" &&
      action !== "interface"
    )
      return;
    if (settingsOpen) {
      if (action === "settings" && !e.repeat) settingsOpen = false;
      return;
    }
    if (help && e.code === "Escape") return;
    if (
      (e.code === "Space" || e.code === "Enter") &&
      e.target instanceof HTMLButtonElement &&
      e.target.matches(":focus-visible")
    )
      return;
    if (menu && !help) {
      if (e.repeat) return;
      if (e.code === "Escape") menu = "home";
      else if (action === "photo") openPhoto();
      else if (action === "help") toggleHelp();
      else if (action === "settings") openSettings();
      else if (action === "sound") settings.sound = !settings.sound;
      else if (isStart(action)) startScenario(action);
      return;
    }
    if (airshow) {
      if (e.code === "Escape") openMenu();
      else if (!e.repeat && action === "pause") pause();
      else if (!e.repeat && action === "sound")
        settings.sound = !settings.sound;
      return;
    }
    e.preventDefault();
    if (e.repeat) return;
    if (action === "help") return toggleHelp();
    if (help) {
      keys.add(e.code);
      return;
    }
    resumeAudio();
    if (e.code === "Escape" && hidden && !crashed) return toggleHud();
    if (action === "carrier") return lineUp();
    if (isStart(action)) return reset(action);
    switch (action) {
      case "photo":
        return openPhoto();
      case "settings":
        return openSettings();
      case "interface":
        return toggleHud();
      case "pause":
        return pause();
      case "sound":
        settings.sound = !settings.sound;
        return;
      case "telemetry":
        if (crashed) return;
        telemetry = telemetry && !hidden ? undefined : flight.telemetry();
        if (hidden) toggleHud();
        dirty = true;
        return;
    }
    if (!operate(action) && !stopped && !crashed) keys.add(e.code);
  }
  async function expand() {
    try {
      if (document.fullscreenElement) await document.exitFullscreen();
      else await document.documentElement.requestFullscreen();
    } catch {
      notice = "Fullscreen unavailable";
    }
  }
  onMount(() => {
    function pointerLockChanged() {
      captured = document.pointerLockElement === canvas;
      dragging = false;
      if (!captured) mouseTrigger = false;
      else if (!canSteer) document.exitPointerLock();
    }
    document.addEventListener("pointerlockchange", pointerLockChanged);
    let last = 0,
      frames = 0,
      sampleStart = 0,
      disposed = false;
    function render(sim: Simulation, flight: Flight, fraction: number) {
      const view = idleShowcase ? 7 : following ? cameras.length : camera;
      const frame = sim.frame(view, flight.surfaces, fraction, audio.active);
      const next = readWeapons(frame, sim.damage(), sim.nextStation());
      if (audio.active) {
        audio.position(frame.subarray(0, -weaponFields), view, sky);
        audio.weapons(next, stores);
      }
      stores = next;
      if (!next.canFollow || flight.crashed) following = false;
      return frame;
    }
    function update({ now, interval, elapsed, gpu, scale }: Tick) {
      if (!sim || !flight) return false;
      if (sandbox) {
        simulateBench(sandbox, flight, sim, Math.min(elapsed, 0.05));
        render(sim, flight, 1);
        const points = sim.componentPins();
        if (!pins || points.some((v, i) => v !== pins?.[i])) pins = points;
        if (audio.active) audio.update(flight, 0, 0, undefined);
        return;
      }
      const dt = photo || crashed ? Math.min(elapsed, 0.1) : elapsed;
      if (!reference && !stopped && !crashed && !airshow && !idleShowcase) {
        idleSeconds += elapsed;
        if (idleSeconds >= 10) {
          idleShowcase = true;
          hidden = true;
          releaseMouse();
          dirty = true;
        }
      }
      if (!stopped && !crashed && dt > flightConfig.pauseAfterSeconds) pause();
      if (settings.showFps && !stopped && !crashed && !hidden) {
        if (!frames) sampleStart = now - interval;
        frames++;
        if (now - sampleStart >= 500) {
          fps = Math.round((frames * 1000) / (now - sampleStart));
          frames = 0;
        }
      } else frames = 0;
      if (interval && !stopped && !reference?.water) {
        const strike = sky.step(dt, sim.stormCell(), flight.heading);
        applyWeather(false);
        clock.step(dt);
        sim.setTime(clock.phase, false);
        dark = clock.dark;
        if (strike) {
          const path = sim.strike(strike.offset, strike.distance, audio.active);
          audio.thunder(path);
        }
      }
      if (reference?.water && !stopped) {
        reference.water.draw(sim, !!interval);
      } else if (airshow) {
        if (dirty || !stopped) {
          const frame = sim.showcaseFrame(stopped ? 0 : dt, audio.active);
          if (!stopped && audio.active) {
            audio.position(frame.subarray(0, -5), 8, sky);
            audio.showcase(frame);
          }
          dirty = false;
        }
      } else if (photo) {
        studio?.tick(dt, dirty);
        dirty = false;
      } else if (crashed) {
        if (!stopped) settled = sim.advanceCrash(dt) >= 5.5;
        if (dirty || !stopped) {
          render(sim, flight, 1);
          dirty = false;
        }
      } else if (dirty || !stopped) {
        if (interval && !stopped) {
          try {
            readAxes(
              keys,
              settings.invertPitch,
              flightConfig.precisionScale,
              axes,
            );
            if (reference?.launch) axes[3] = 1;
            if (
              canSteer &&
              !flight.aim &&
              (!flight.gearDown || axes[0] || axes[2])
            ) {
              flight.aim = Float32Array.of(flight.heading, flight.pitch);
              sim.setAim(flight.heading, flight.pitch);
            }
            sim.trigger(
              settings.armed &&
                !following &&
                !flight.onGround &&
                (mouseTrigger || pressed(keys, "cannon")),
            );
            const ticks = flight.advance(dt, axes, sim);
            airborne = !flight.onGround && !flight.deck;
            recordFlight(flight, ticks);
          } catch (e) {
            console.error(e);
            paused = true;
            error = "JSBSim stopped. Reload to restart the flight.";
            ready = false;
            return false;
          }
        }
        fatal = flight.crashed && sim.fatalImpact();
        if (reference && fatal) replay = true;
        const projection = blackout
          ? undefined
          : render(sim, flight, flight.fraction);
        if (flight.crashed) {
          const water = sim.waterImpact();
          idleShowcase = following = false;
          hidden = !!reference;
          report = {
            ...record,
            seconds: record.ticks / flightConfig.hz,
            surface: water
              ? "Water"
              : sim.carrierImpact()
                ? "Carrier"
                : "Terrain",
            speed: flight.worldSpeed,
            sink: (-flight.climb * 60) / 0.3048,
            shotDown:
              flight.health < 100 &&
              (flight.leftWing === 4 ||
                flight.rightWing === 4 ||
                flight.engineDamage === 3),
            roam,
            bandits: stores?.total ?? 0,
            kills: stores?.kills ?? 0,
            hits: stores?.strikes ?? 0,
          };
          keys.clear();
          if (fatal) {
            clicks.close();
            if (settings.sound) audio.fatalImpact(settings.volume / 100);
          } else audio.impact(water, settings.sound);
        } else if (projection && !hidden && camera < 2) cues = projection;
        if (!crashed && (dirty || now - last > 32)) {
          dirty = false;
          if (!hidden) updateInstruments(flight);
          if (audio.active) {
            audio.update(
              flight,
              camera,
              airborne ? sim.groundAlert() : 0,
              airborne ? sim.trafficAlert() : undefined,
            );
          }
          last = now;
        }
      }
      if (
        reference &&
        !stopped &&
        interval &&
        reference.complete(interval, gpu, scale, sim)
      )
        return false;
    }
    loop.measure();
    const detail = new AbortController();
    async function boot() {
      const game = await loadGame({
        canvas,
        hdr: !reference && hdr.current,
        signal: detail.signal,
        track,
        elevation: reference?.elevation(),
        modelError: () => {
          error = "Unable to load or trim the JSBSim F-16 model.";
        },
      });
      if (!game) return;
      sim = game.sim;
      flight = game.flight;
      if (!reference) flight.sky = sky;
      sky.choose(settings.weather);
      clock.choose(settings.time);
      sim.setTime(clock.phase, true);
      openMenu();
      applyQuality(sim);
      render(sim, flight, 1);
      await track(4, sim.firstFrameReady());
      if (disposed) return;
      sim.gpuTime();
      if (reference) {
        await streamDetail(sim, detail.signal, () => {});
        if (disposed) return;
        reset(reference.start);
        hidden = true;
      }
      ready = true;
      loop.start(
        sim,
        () =>
          blackout
            ? "suspended"
            : photo
              ? "preview"
              : stopped
                ? "paused"
                : "running",
        update,
      );
      if (!reference) {
        streamDetail(sim, detail.signal, () => {
          dirty = true;
        }).catch((error) => {
          if (!disposed)
            console.warn("Keeping lower resolution materials", error);
        });
      }
    }
    boot().catch((e) => {
      if (disposed) return;
      loop.stop();
      console.error(e);
      error ||=
        "Unable to start WebGPU. Use a WebGPU-enabled browser on localhost or HTTPS.";
    });
    return () => {
      disposed = true;
      detail.abort();
      loop.stop();
      document.removeEventListener("pointerlockchange", pointerLockChanged);
      releaseMouse();
      sim?.free();
      audio.close();
      clicks.close();
    };
  });
</script>

<svelte:window
  onkeydown={keyDown}
  onclick={(e) => {
    const name = clickFor(e.target);
    if (name) click(name);
  }}
  oninput={(e) => {
    if (e.target instanceof HTMLInputElement && e.target.type === "range")
      click("tick");
  }}
  oncancelcapture={() => click("back")}
  onmousedown={mouseDown}
  onmousemove={mouseMove}
  onmouseup={(e) => {
    if (e.button === 0) dragging = mouseTrigger = false;
  }}
  oncontextmenu={(e) => {
    if (e.target === canvas && canSteer) e.preventDefault();
  }}
  onpointerdown={(e) => {
    markActivity();
    if (e.pointerType === "mouse") resumeAudio();
    if (hidden && e.target === canvas && !airshow) {
      e.preventDefault();
      toggleHud();
    }
  }}
  onpointerup={(e) => {
    markActivity();
    if (e.pointerType !== "mouse") resumeAudio();
  }}
  onkeyup={(e) => keys.delete(e.code)}
  onblur={() => {
    keys.clear();
    if (ready && !crashed && !menu && !photo && !airshow && !sandbox) paused = true;
  }}
/>
<svelte:document
  onvisibilitychange={() => {
    if (document.hidden && ready && !stopped && !crashed && !sandbox) pause();
  }}
  onfullscreenchange={() => (fullscreen = !!document.fullscreenElement)}
/>
<canvas
  bind:this={canvas}
  width={output.width}
  height={output.height}
  class={{ hidden: hidden && !airshow, flyable: canSteer }}
  aria-label="Coastal jet flight simulator"
></canvas>
{#if camera === 1 && !following && !menu && !crashed && !photo}
  <div class={["cabin", { dark }]}></div>
{/if}
{#if idleShowcase && !menu && !photo}
  <div class="showcase-banner">
    <strong>Cinematic camera</strong>
    <span>Move or press any key to return to flight</span>
  </div>
{/if}
{#if airshow && !menu && !photo}
  <div class="showcase-banner airshow-banner">
    <strong>{airshowDogfight ? "Dogfight showcase" : "Formation flyby"}</strong>
    <span>
      {airshowCount}
      {airshowCount === 1 ? "fighter" : "fighters"} · Esc to exit
    </span>
    {#if paused}<button onclick={pause}>Resume</button>{/if}
    <button onclick={openMenu}>Exit airshow</button>
  </div>
{/if}
{#if !ready}
  <Loading steps={loading} {error} />
{:else if sandbox}
  <Sandbox
    controls={sandbox}
    {pins}
    pick={(x, y) => sim?.pickComponent(x, y) ?? -1}
    fly={flySandbox}
    exit={openMenu}
    reset={startSandbox}
    release={(chaff) => sim?.release(chaff)}
    flares={stores?.flares}
    chaff={stores?.chaff}
  />
{:else if blackout}
  <section class="blackout" aria-label="Fatal impact">
    <h1>Flight ended</h1>
    <button class="primary" onclick={() => reset(current)}>Restart</button>
    <button onclick={openMenu}>Main menu</button>
  </section>
{:else if photo && sim && flight}
  <PhotoMode
    bind:this={studio}
    bind:capture
    {sim}
    {canvas}
    {flight}
    phase={clock.phase}
    portrait={photo === "home" || (camera === 1 && !following)}
    onclose={closePhoto}
  />
{:else}
  {#if report && !help && !menu}
    <div inert={hidden} style:visibility={hidden ? "hidden" : "visible"}>
      <FlightReport
        {report}
        {replay}
        onstart={reset}
        onretry={() => reset(current)}
        onmenu={openMenu}
      />
    </div>
  {:else if hud && !hidden && !help && !menu}
    {#if settings.markers && camera < 2 && !following && !stores?.total}
      {#if !gunsight || !settings.armed}
        <svg
          class="sight"
          aria-label="Nose direction"
          style:left={cues[0] * 100 + "%"}
          style:top={cues[1] * 100 + "%"}
          style:transform={"translate(-50%,-50%) rotate(" + cues[2] + "rad)"}
          viewBox="0 0 108 36"
          fill="none"
          stroke="var(--amber)"
          stroke-width="2.5"
        >
          <path d="M1 18H34l6 6M107 18H74l-6 6M54 1v7" />
          <circle cx="54" cy="18" r="1.5" fill="var(--amber)" stroke="none" />
        </svg>
      {/if}
      <svg
        class="flight-path"
        aria-label="Flight path over ground"
        style:left={cues[3] * 100 + "%"}
        style:top={cues[4] * 100 + "%"}
        viewBox="0 0 40 28"
        fill="none"
        stroke="currentColor"
        stroke-width="2"
      >
        <circle cx="20" cy="14" r="7" />
        <path d="M1 14h12M27 14h12M20 7V0" />
      </svg>
    {/if}

    {#if !following}
      <Hud {hud} disabled={stopped} onaction={operate} />
    {/if}
    {#if stores?.fleet && !following && !telemetry && !settingsOpen}
      <FleetHud
        fleet={stores.fleet}
        heading={hud.heading}
        markers={settings.markers && !stopped}
      />
    {/if}
    {#if !stopped}
      {#if stores && !following && camera < 2 && (gunsight || stores.total)}
        <CombatHud
          state={stores}
          {cues}
          aiming={gunsight}
          armed={settings.armed && !hud.onGround}
        />
      {/if}
      {#if stores && (settings.armed || stores.canFollow || stores.total) && !telemetry}
        <Stores
          state={stores}
          {following}
          armed={settings.armed}
          ground={hud.onGround}
          fps={settings.showFps}
          onaction={operate}
        />
      {/if}
      {#if stores?.threat}
        {const threat = $derived(stores.threat)}
        <div class={["hint", "threat", { inbound: threat.phase === 3 }]}>
          <span role="alert">
            <svg
              width="20"
              height="20"
              viewBox="-12 -12 24 24"
              aria-hidden="true"
            >
              <circle r="10" fill="none" stroke="currentColor" opacity=".6" />
              <path
                d="M0 -8 5 5 0 3 -5 5Z"
                fill="currentColor"
                transform={"rotate(" + (threat.bearing * 180) / Math.PI + ")"}
              />
            </svg>
            <strong>{threat.label}</strong>
          </span>
          <span>{threat.source}</span>
          <span>{threat.clock} o’clock · {threat.distance}</span>
          {#if threat.phase === 3}
            <span>
              {#if stores[threat.counter]}
                <kbd>{label(threat.counter)}</kbd>
                {threat.counter === "flares" ? "Flares" : "Chaff"}
              {:else}
                {threat.counter === "flares" ? "No flares" : "No chaff"}
              {/if}
            </span>
          {/if}
        </div>
      {/if}
      {#if stores?.job && !following && !telemetry}
        <div class="hint service" role="status">
          <span>{stores.job}</span>
          <progress value={stores.jobProgress} aria-label={stores.job}
          ></progress>
          {#if hud.deck === "secured"}
            <button onclick={lineUp}>
              <kbd>{label("carrier")}</kbd> Line up
            </button>
          {/if}
        </div>
      {:else if hud.leftWing || hud.rightWing || hud.engineDamage || hud.faults}
        <div class="hint engine-alert" role="status">
          {#if hud.faults & 1}<span>Left aileron jammed</span>{/if}
          {#if hud.faults & 2}<span>Right aileron jammed</span>{/if}
          {#if hud.faults & 4}<span>Fuel leak · {hud.fuelKg} kg left</span>{/if}
          {#if hud.faults & 8}<span>Nose gear stuck up</span>{/if}
          {#each [hud.leftWing, hud.rightWing] as stage, i}
            {#if stage}
              <span>
                {i ? "Right" : "Left"} wing {[
                  "",
                  "hit",
                  "damaged",
                  "critical",
                  "lost",
                ][stage]}
              </span>
            {/if}
          {/each}
          {#if hud.engineDamage}
            <span>
              {hud.leftEngine === 3 && hud.rightEngine === 3
                ? "Both engines out · Glide"
                : hud.leftEngine === 3 ? "Left engine out"
                : hud.rightEngine === 3 ? "Right engine out"
                : "Reduced thrust"}
            </span>
          {/if}
        </div>
      {:else if hud.ignition !== "normal"}
        <div class="hint engine-alert" role="alert">
          {#if hud.ignition === "flameout"}
            <span><TriangleAlert /> Flameout</span>
            <span>Descend below 49,000 ft to relight</span>
          {:else}
            <span class="relight"><RotateCw /> Relighting</span>
            <span>Starter engaged</span>
          {/if}
        </div>
      {:else if !following && hud.deck && camera < 2 && !telemetry}
        <div class="hint deck" role="status">
          {#if hud.deck === "ready"}
            <span>{roam ? "Free roam" : "CV-82"}</span>
            {#if hud.throttle >= 95}
              <span>Release <kbd>{label("brakes")}</kbd> to launch</span>
            {:else}
              <span>Hold <kbd>{label("morePower")}</kbd> to launch</span>
            {/if}
            <button onclick={toggleHelp}>
              <kbd>{label("help")}</kbd> Controls
            </button>
            {#if !roam}
              <button onclick={() => reset("dogfight")}>
                <kbd>{label("dogfight")}</kbd> Dogfight
              </button>
            {/if}
          {:else if hud.deck === "launch"}
            <span>Catapult launch</span>
            {#if !hud.onGround && hud.gearDown}<span>
                <kbd>{label("gear")}</kbd> Gear up
              </span>{/if}
          {:else}
            <span>
              {stores?.serviced ? "Ready to launch" : `Wire ${hud.wire} caught`}
            </span>
            {#if hud.deck === "secured"}
              <button onclick={lineUp}>
                <kbd>{label("carrier")}</kbd> Line up
              </button>
            {/if}
          {/if}
        </div>
      {:else if stores?.fleet?.zone && !stores.threat && !following && !telemetry}
        <div class="hint zone" role="alert">
          <span><TriangleAlert />Hostile airspace</span>
          <span>{stores.fleet.zone}</span>
          {#if stores.fleet.watching}<span>Fighter launching</span>{/if}
          {#if !captured}<span>Click the sky to steer</span>{/if}
        </div>
      {:else if !stores?.threat && canSteer && !captured && !telemetry && !hud.carrier && camera < 2}
        <div class="hint dogfight">
          <span>Click the sky to steer · Esc frees the mouse</span>
        </div>
      {:else if !stores?.threat && showFlightTip && gunsight && !telemetry && stores?.total && !stores.seeking && !stores.canFollow}
        <div class="hint dogfight">
          <span>{captured ? "Mouse to steer" : "Click to steer"}</span>
          <span>Hold <kbd>A / D</kbd> to turn hard</span>
          <span><kbd>Z</kbd> Fine aim</span>
          <span>Left click to fire</span>
          <span>Right click to lock</span>
        </div>
      {:else if !stores?.threat && !following && hud.carrier && settings.markers && camera < 2 && !telemetry && !stores?.seeking && !stores?.canFollow}
        <div class="hint approach" aria-label="Carrier approach">
          <span>{hud.carrier.site} deck</span>
          <span>{hud.carrier.range}</span>
          <span
            class={{
              correct: hud.carrier.cue === "On glide",
              adjust: hud.carrier.final,
            }}
          >
            {hud.carrier.cue}
          </span>
        </div>
      {:else if !following && hud.onGround && camera === 0 && !telemetry}
        {#if hud.speed < 0.5 && hud.throttle < 0.5}
          <div class="hint">
            <span>Hold <kbd>{label("morePower")}</kbd> to throttle up</span>
            <button onclick={toggleHelp}>
              <kbd>{label("help")}</kbd> Controls
            </button>
          </div>
        {:else if hud.throttle >= 50 && hud.speed >= 100}
          <div class="hint">
            <span>
              <kbd>
                {label(settings.invertPitch ? "pitchForward" : "pitchBack")}
              </kbd>
              {hud.speed < 155 ? "Pull up at 155 kt" : "Pull up to lift off"}
            </span>
          </div>
        {/if}
      {/if}
      <nav aria-label="View and menu">
        <button class="camera" title="Cycle camera (C)" onclick={cycle}>
          <Camera />
          <span>
            {following
              ? stores?.followed
                ? "Missile"
                : "Launch"
              : cameras[camera]}
          </span>
        </button>
        <button
          title="Photo mode (Shift + P or F8)"
          aria-keyshortcuts="Shift+P F8"
          onclick={openPhoto}
        >
          <Aperture />
        </button>
        <button
          title={settings.sound ? "Mute (M)" : "Enable sound (M)"}
          onclick={() => (settings.sound = !settings.sound)}
        >
          {#if settings.sound}<Volume2 />{:else}<VolumeX />{/if}
        </button>
        <button title="Controls (H)" aria-keyshortcuts="H" onclick={toggleHelp}>
          <Keyboard />
        </button>
        <button
          title="Hide interface (U) · Press U or click to restore"
          aria-keyshortcuts="U"
          onclick={toggleHud}
        >
          <EyeOff />
        </button>
        <button
          title={fullscreen ? "Exit fullscreen" : "Fullscreen"}
          onclick={expand}
        >
          {#if fullscreen}<Minimize />{:else}<Maximize />{/if}
        </button>
        <button
          title="Settings (G)"
          aria-keyshortcuts="G"
          onclick={openSettings}
        >
          <Gear />
        </button>
        <button title="Pause (Space)" onclick={pause}>
          <Pause fill="currentColor" />
        </button>
      </nav>
    {/if}
    {#if notice}
      <button
        class="notice"
        aria-label="Dismiss: {notice}"
        onclick={() => (notice = "")}
      >
        {notice}<X />
      </button>
    {/if}
    {#if telemetry && !settingsOpen}
      <Telemetry data={telemetry} trend={hud.trend} />
    {/if}
    {#if settings.showFps && !settingsOpen}
      <div class="fps">{fps || "–"} FPS</div>
    {/if}
  {/if}
  {#if settingsOpen}
    <Settings
      bind:settings
      {resolution}
      {saved}
      onclose={() => (settingsOpen = false)}
    />
  {:else if help}
    <Controls {keys} invertPitch={settings.invertPitch} onclose={toggleHelp} />
  {:else if menu && tuning}
    <JetSetup
      close={() => (tuning = false)}
      apply={async (values) => {
        flight = await loadFlight(values);
        flight.sky = sky;
        tuning = false;
        openMenu();
      }}
    />
  {:else if menu}
    <MainMenu
      bind:page={menu}
      onjet={() => (tuning = true)}
      bind:enemies={settings.enemies}
      bind:weather={settings.weather}
      bind:time={settings.time}
      onroam={startRoam}
      onstart={startScenario}
      onphoto={openPhoto}
      oncontrols={toggleHelp}
      onsettings={openSettings}
      onairshow={startAirshow}
      onsandbox={startSandbox}
    />
  {:else if paused && !hidden}
    <PauseMenu
      onresume={pause}
      oncontrols={toggleHelp}
      onsettings={openSettings}
      onhide={toggleHud}
      onphoto={openPhoto}
      onrestart={() => reset(current)}
      onmenu={openMenu}
      armed={settings.armed}
      onloadout={loadout}
    />
  {/if}
{/if}

<style>
  .blackout {
    position: fixed;
    inset: 0;
    display: grid;
    place-content: center;
    grid-template-columns: min(220px, 80vw);
    gap: 10px;
    background: #000;
  }
  .blackout h1 {
    text-align: center;
    font-size: 24px;
    font-weight: 500;
    margin: 0 0 16px;
  }
  .blackout button {
    height: 44px;
  }
  .showcase-banner {
    position: fixed;
    left: 50%;
    bottom: 28px;
    display: flex;
    align-items: center;
    gap: 12px;
    max-width: calc(100vw - 32px);
    padding: 9px 13px;
    transform: translateX(-50%);
    background: #0b1319d9;
    border: var(--border);
    border-radius: 3px;
    color: var(--muted);
    font-size: 13px;
    pointer-events: none;
  }
  .showcase-banner strong {
    color: white;
    font: 15px var(--instrument);
  }
  .airshow-banner {
    pointer-events: auto;
  }
  .airshow-banner button {
    height: 30px;
    padding: 0 10px;
    color: white;
  }
  @media (max-width: 640px) {
    .showcase-banner {
      bottom: 16px;
      flex-wrap: wrap;
      justify-content: center;
    }
  }
</style>
