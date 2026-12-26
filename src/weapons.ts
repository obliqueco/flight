const callsigns = ["Talon 1", "Talon 2", "Talon 3"];
const missileFields = 22;
const contactFields = 8;
const combatFields = 13;
export const weaponFields =
  missileFields + combatFields + callsigns.length * contactFields;
const sections = ["Waist", "Bow", "Island", "Stern"];
const targets = ["South", "North", ...callsigns];

export function readWeapons(frame: Float32Array) {
  const combat = frame.subarray(-weaponFields, -missileFields);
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
  return {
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
    airTarget: target >= 2,
    progress,
    locked: progress === 1,
    ready: progress === 1 && cooldown === 0 && fired < 4 && health > 0,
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
