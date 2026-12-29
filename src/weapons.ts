const callsigns = ["Talon 1", "Talon 2", "Talon 3"];
const missileFields = 22;
const contactFields = 8;
const combatFields = 13;
// Match support_cues in crates/vector/src/weapons/service.rs.
const supportFields = 8;
const jobs = [
  undefined,
  "Repairing",
  "Loading missiles",
  "Loading ammunition",
  "Loading flares and chaff",
];
const threatFields = 4;
// Match HEADER, FIELDS and FLEET in crates/vector/src/{weapons/fleet,carrier}.rs.
const fleetHeader = 4;
const shipFields = 8;
export const ships = [
  { name: "Resolute", hull: "CV-82" },
  { name: "Dauntless", hull: "CV-83" },
  { name: "Corvus", hull: "TC-1" },
  { name: "Vulture", hull: "TC-2" },
];
const fleetFields = fleetHeader + ships.length * shipFields;
export const weaponFields =
  missileFields +
  threatFields +
  fleetFields +
  supportFields +
  combatFields +
  callsigns.length * contactFields;
const sections = ["Waist", "Bow", "Island", "Stern"];
const targets = ["South", "North", "Corvus", "Vulture", ...callsigns];
const sides = [undefined, "friendly", "hostile", "disabled"] as const;

function readFleet(data: Float32Array) {
  const [session, zone, radius, watching] = data;
  if (!session) return;
  const present = [];
  for (const [i, ship] of ships.entries()) {
    const start = fleetHeader + i * shipFields;
    const [side, x, y, range, bearing, east, south, aircraft] = data.subarray(
      start,
      start + shipFields,
    );
    const status = sides[side];
    if (status)
      present.push({
        ...ship,
        status,
        x,
        y,
        range,
        bearing,
        east,
        south,
        aircraft,
      });
  }
  return {
    war: session === 2,
    zone: ships[zone]?.name,
    radius,
    watching: !!watching,
    ships: present,
    won: session === 2 && !present.some((s) => s.status === "hostile"),
  };
}

export function readWeapons(
  frame: Float32Array,
  damage = 0,
  nextStation?: number,
) {
  const [flares, chaff, decoyed, job, jobProgress, serviced, parked] =
    frame.subarray(-weaponFields, supportFields - weaponFields);
  const combat = frame.subarray(supportFields - weaponFields, -missileFields);
  const [
    health,
    ammo,
    spool,
    strikes,
    hit,
    hurt,
    down,
    total,
    kills,
    cursorX,
    cursorY,
    enemyGun,
    enemyPan,
  ] = combat;
  const contacts = [];
  for (let i = 0; i < total; i++) {
    const start = combatFields + i * contactFields;
    const [x, y, range, hp, leadX, leadY, aligned, bearing] = combat.subarray(
      start,
      start + contactFields,
    );
    if (hp > 0)
      contacts.push({
        name: callsigns[i],
        x,
        y,
        range,
        hp,
        leadX,
        leadY,
        aligned: !!aligned,
        bearing,
      });
  }
  const [
    fired,
    seeking,
    target,
    progress,
    cooldown,
    x,
    y,
    range,
    impacts,
    hits,
    result,
    distance,
    pan,
    camera,
    remaining,
    speed,
    motor,
    motorPan,
    fire,
    firePan,
    section,
    followed,
  ] = frame.subarray(-missileFields);
  const [phase, shooter, bearing, metres] = combat.subarray(-threatFields);
  const threat = phase
    ? {
        phase,
        label: ["", "Enemy locking on", "Enemy lock", "Missile inbound"][phase],
        source:
          callsigns[shooter] ?? ships[shooter - callsigns.length + 2]?.name,
        // Fighters carry heat seekers. Ships fire radar missiles.
        counter: (shooter < callsigns.length ? "flares" : "chaff") as
          "flares" | "chaff",
        bearing,
        clock: (Math.round((bearing * 6) / Math.PI) + 12) % 12 || 12,
        distance:
          metres >= 1000
            ? (metres / 1000).toFixed(1) + " km"
            : Math.round(metres) + " m",
        metres,
      }
    : undefined;
  const fleet = readFleet(
    combat.subarray(-threatFields - fleetFields, -threatFields),
  );
  const lost = [(damage & 255) === 4, ((damage >> 8) & 255) === 4];
  const rack = [0, 1, 2, 3].map(
    (i) => !lost[i % 2] && i >= (nextStation ?? fired),
  );
  const loaded = rack.filter(Boolean).length;
  return {
    flares,
    chaff,
    decoyed,
    job: jobs[job],
    jobProgress,
    serviced,
    parked: !!parked,
    fleet,
    threat,
    rack,
    loaded,
    health,
    ammo,
    spool,
    strikes,
    hit,
    hurt,
    down,
    total,
    kills,
    cursorX,
    cursorY,
    enemyGun,
    enemyPan,
    contacts,
    fired,
    seeking: !!seeking,
    target: targets[target],
    airTarget: target >= ships.length,
    progress,
    locked: progress === 1,
    ready: progress === 1 && cooldown === 0 && loaded > 0,
    x,
    y,
    range,
    impacts,
    hits,
    result,
    distance,
    pan,
    canFollow: !!camera,
    remaining,
    speed,
    motor,
    motorPan,
    fire,
    firePan,
    section: sections[section],
    followed: sections[followed] ?? callsigns[followed - sections.length],
    hitName: targets[result - 1],
  };
}

export type WeaponState = ReturnType<typeof readWeapons>;
