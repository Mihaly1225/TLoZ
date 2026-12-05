export const windup = .08;
export const slashEnd = .23;
export const attackDuration = .39;
export const sweep = 1.02;

export function angleDifference(a, b) {
  return Math.atan2(Math.sin(a - b), Math.cos(a - b));
}

export function swordOffset(time) {
  if (time < windup) return -.28 - (sweep - .28) * (time / windup);
  if (time < slashEnd) return -sweep + 2 * sweep * (time - windup) / (slashEnd - windup);
  const settle = Math.min(1, (time - slashEnd) / (attackDuration - slashEnd));
  return sweep * (1 - settle) - .28 * settle;
}

export function sweptHit(attack, previous, angle, padding) {
  if (attack.age < windup || previous >= slashEnd) return false;
  const start = swordOffset(Math.max(windup, previous));
  const end = swordOffset(Math.min(slashEnd, attack.age));
  const difference = angleDifference(angle, attack.angle);
  return difference >= start - padding && difference <= end + padding;
}
