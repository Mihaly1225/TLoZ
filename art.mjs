import {slashEnd, swordOffset, windup} from './combat.mjs';
import {terrainAt, worldHeight, worldWidth} from './world.mjs';

export const pixelScale = 2;
const halfPixel = 1 / pixelScale;
const snap = value => Math.round(value * pixelScale) / pixelScale;

export function paintRect(ctx, color, x, y, w, h) {
  ctx.fillStyle = color;
  ctx.fillRect(snap(x), snap(y), w, h);
}

function polygon(ctx, color, points) {
  ctx.beginPath();
  ctx.moveTo(snap(points[0][0]), snap(points[0][1]));
  for (const [x, y] of points.slice(1)) ctx.lineTo(snap(x), snap(y));
  ctx.closePath();
  ctx.fillStyle = color;
  ctx.fill();
}

export function paintGround(ctx, world, sample) {
  const trail = ['#383d44', '#3f4449', '#45484b', '#4b4d50'];
  const flagstones = ['#505154', '#55565c', '#595a5d', '#606164'];
  const courtyard = ['#3c4048', '#42454d', '#484851', '#4e4d55'];
  const tile = 12;
  for (let y = 0; y < worldHeight; y += tile) {
    for (let x = 0; x < worldWidth; x += tile) {
      const forest = terrainAt(world, x + 6, y + 6);
      const paved = world.paths.some(([left, top, w, h]) =>
        x + 6 >= left && x + 6 < left + w && y + 6 >= top && y + 6 < top + h);
      const variation = sample(x, y);
      const color = forest ? (paved ? trail : forest.ground) : (paved ? flagstones : courtyard);
      paintRect(ctx, color[Math.floor(variation * 4)], x, y, tile, tile);
      if (paved || !forest) {
        const seam = sample(x, y, 7) < .5 ? 4 : 8;
        paintRect(ctx, '#232731', x, y + 11.5, 12, halfPixel);
        paintRect(ctx, '#272b33', x + seam, y, halfPixel, 11.5);
        paintRect(ctx, '#ffffff17', x + 1, y + 1, seam - 1, halfPixel);
        paintRect(ctx, '#ffffff14', x + seam + 1, y + 1, 10.5 - seam, halfPixel);
        paintRect(ctx, '#15192344', x + 1, y + 9.5, 10, halfPixel);
        if (variation > .48) {
          paintRect(ctx, '#171d2655', x + 8, y + 4, .5, 3.5);
          paintRect(ctx, '#191f2966', x + 7, y + 7, 1.5, .5);
          paintRect(ctx, '#ece8d72b', x + 8.5, y + 4, .5, 2);
        }
      }
      for (let i = 0; i < 8; i++) {
        const a = sample(x, y, i + 8);
        const b = sample(y, x, i + 16);
        paintRect(ctx, i % 2 ? '#ede8cd1b' : '#151c2640', x + .5 + a * 10, y + .5 + b * 10, i % 3 === 0 ? 1.5 : .5, .5);
      }
      if (forest && !paved && variation > .48) {
        const tuft = x + 2 + sample(x, y, 4) * 6;
        paintRect(ctx, forest.leaves[3], tuft + 1, y + 6, .5, 3.5);
        paintRect(ctx, forest.leaves[2], tuft + .5, y + 7, .5, 1);
        paintRect(ctx, forest.leaves[2], tuft + 1.5, y + 5.5, .5, 1.5);
        if (variation > .94) {
          paintRect(ctx, '#daa189b0', tuft, y + 6, 1.5, .5);
          paintRect(ctx, '#eeddb4bd', tuft + 1.5, y + 4.5, .5, .5);
        }
      }
    }
  }
}

// Hair has multiple tones at the native half-unit pixel grid.
const hair = [
  '......OOOOOOOO......',
  '....OOHHWWWHHOO.....',
  '...OHHHWWWWWWHSO....',
  '..OHWWWWWWWHWHHSO...',
  '..OHWWWWWWWHHHSSO...',
  '.OHWWWHWWHHHHSSSO...',
  'OHWWHHWWHSSHHSSSO...',
  'OHWWHWWHSOHHHSHSO...',
  'OHWHWWHHSSHSHHHSO...',
  '..OOHWHHOSSHHHOO....',
  '...OHHHOSHSSOO......',
  '..OHHSOSSOOO........',
  '..OHOOOO............',
  '.OOO................',
];
const hairColor = {O: '#20202d', H: '#c6c6d5', W: '#f7f1ec', S: '#8b8b9f'};

function drawSword(ctx, x, y, angle, lights) {
  const midX = x + Math.cos(angle) * 11;
  const midY = y + Math.sin(angle) * 11;
  let reflection;
  let intensity = 0;
  for (const source of lights) {
    const value = (1 - Math.hypot(source.x - midX, source.y - midY) / 62) * source.strength;
    if (value <= intensity) continue;
    reflection = source;
    intensity = value;
  }
  ctx.save();
  ctx.translate(snap(x), snap(y));
  ctx.rotate(angle);
  polygon(ctx, '#171b28', [[-4, -1.8], [2, -1.8], [3, -2.6], [17.5, -1.7], [22, 0], [17.5, 1.9], [3, 2.4], [2, 1.8], [-4, 1.8]]);
  polygon(ctx, '#c2c9d6', [[1, -1.4], [17.5, -1.1], [21, 0], [17, 1.1], [1, 1.5]]);
  paintRect(ctx, '#5b677c', 3, .4, 14.5, .75);
  paintRect(ctx, '#fff4dd', 4, -1, 12, .5);
  if (reflection) {
    const position = Math.cos(angle) * (reflection.x - x) + Math.sin(angle) * (reflection.y - y);
    const gleam = Math.max(4, Math.min(17, position));
    const gradient = ctx.createLinearGradient(gleam - 4, 0, gleam + 4, 0);
    const rgb = reflection.tint.join(',');
    gradient.addColorStop(0, `rgba(${rgb},0)`);
    gradient.addColorStop(.5, `rgba(${rgb},${intensity})`);
    gradient.addColorStop(1, `rgba(${rgb},0)`);
    paintRect(ctx, gradient, Math.max(2, gleam - 4), -.5, Math.min(19, gleam + 4) - Math.max(2, gleam - 4), 1);
  }
  paintRect(ctx, '#7f6655', -4, -.8, 5, 1.5);
  paintRect(ctx, '#d3af7b', -.5, -2.5, 1.5, 5);
  paintRect(ctx, '#f6d79d', 0, -2, .5, 4);
  ctx.restore();
}

function drawTrail(ctx, x, y, angle, age) {
  if (age < windup || age > slashEnd + .11) return;
  const head = angle + swordOffset(Math.min(age, slashEnd));
  const tail = angle + swordOffset(Math.max(windup, Math.min(age, slashEnd) - .07));
  const alpha = age <= slashEnd ? 1 : 1 - (age - slashEnd) / .11;
  const steps = 14;
  for (let i = 0; i <= steps; i++) {
    const fraction = i / steps;
    const a = tail + (head - tail) * fraction;
    const radius = 29 + fraction * 4;
    const dx = Math.cos(a);
    const dy = Math.sin(a);
    paintRect(ctx, `rgba(212,161,103,${alpha * fraction * .55})`, x + dx * (radius - 2), y + dy * (radius - 2), 3, 2);
    paintRect(ctx, `rgba(255,239,191,${alpha * fraction})`, x + dx * radius, y + dy * radius, 1.5, 1);
  }
}

export function paintHero(ctx, hero, angle, lights, sheen) {
  const {attack} = hero;
  const swordAngle = attack ? attack.angle + swordOffset(attack.age) : angle + .62;
  const faced = attack?.angle ?? angle;
  const facingX = Math.cos(faced);
  const facingY = Math.sin(faced);
  const stride = attack ? 0 : Math.sin(hero.step * 2) * 2;
  const lean = attack ? swordOffset(attack.age) * 1.8 : 0;
  const bodyX = snap(hero.x + facingX * lean);
  const bodyY = snap(hero.y - Math.abs(stride) * .6);
  const flip = facingX < 0;
  const rear = facingY < -.64;
  const handX = bodyX + Math.cos(swordAngle) * (attack ? 12 : 8);
  const handY = bodyY - 8 + Math.sin(swordAngle) * (attack ? 9 : 6);
  const shoulderX = bodyX + (handX < bodyX ? -4 : 4);
  const shoulderY = bodyY - 9;

  for (const side of [-1, 1]) {
    const boot = bodyX + side * 2.7;
    const foot = bodyY + stride * side;
    paintRect(ctx, '#1a1b29', boot - 1.7, foot - 6, 3.5, 6);
    paintRect(ctx, '#525968', boot - 1, foot - 5.5, 2, 3);
    paintRect(ctx, '#282433', boot - 1.7, foot - 1.5, 4, 1.5);
    paintRect(ctx, '#9298a4', boot - 1, foot - 4.3, .5, 2);
  }

  polygon(ctx, '#181b25', [[bodyX - 5, bodyY - 12], [bodyX + 5, bodyY - 12], [bodyX + 5.5, bodyY - 5], [bodyX + 4, bodyY - 3], [bodyX - 4, bodyY - 3], [bodyX - 5.5, bodyY - 5]]);
  polygon(ctx, '#41474b', [[bodyX - 4, bodyY - 11], [bodyX + 4, bodyY - 11], [bodyX + 3, bodyY - 5], [bodyX - 3, bodyY - 5]]);
  paintRect(ctx, '#727c83', bodyX - 4.5, bodyY - 10.5, 2.5, 2);
  paintRect(ctx, '#969da6', bodyX - 4, bodyY - 10.5, 2, .5);
  paintRect(ctx, '#747b87', bodyX + 2, bodyY - 10.5, 2.5, 2);
  paintRect(ctx, '#303440', bodyX - 3, bodyY - 7.5, 7, .5);
  paintRect(ctx, '#292631', bodyX - 4, bodyY - 5.5, 8, 1.5);
  paintRect(ctx, '#b49b78', bodyX -.5, bodyY - 5.5, 1.5, 1);
  sheen(bodyX - 4.5, bodyY - 10, 9, .75, lights);

  if (attack) drawTrail(ctx, bodyX, bodyY - 7, attack.angle, attack.age);
  for (let step = 0; step <= 8; step++) {
    const ratio = step / 8;
    const x = shoulderX + (handX - shoulderX) * ratio;
    const y = shoulderY + (handY - shoulderY) * ratio + Math.sin(ratio * Math.PI) * 1.5;
    paintRect(ctx, '#1b1e2a', x - 1.2, y - 1, 2.5, 2);
    paintRect(ctx, '#626a76', x - .5, y - .5, 1, 1);
  }
  drawSword(ctx, handX, handY, swordAngle, lights);
  paintRect(ctx, '#a5a3a9', handX - .5, handY - .5, 1.5, 1);

  const headY = bodyY - 13.5 - Math.abs(lean) * .3;
  if (!rear) {
    paintRect(ctx, '#2c2630', bodyX - 2.5, headY + .5, 6, 4.5);
    paintRect(ctx, '#d1ab96', bodyX - 2, headY + 1, 5, 3.5);
    paintRect(ctx, '#f0cdb0', bodyX - .5, headY + 2, 2.5, 1.5);
    paintRect(ctx, '#413949', bodyX + (flip ? -2 : 2), headY + 1.5, 1, .5);
  }
  for (const [row, line] of hair.entries()) {
    for (let col = 0; col < line.length; col++) {
      const color = hairColor[line[col]];
      if (color) paintRect(ctx, color, bodyX + (col - 10) * (flip ? -.5 : .5), headY - 4.5 + row * .5, .5, .5);
    }
  }
  if (rear) {
    paintRect(ctx, '#a7a6b9', bodyX - 2.5, headY + 1.5, 5, 2);
    paintRect(ctx, '#efedf0', bodyX - 1.5, headY + 1.5, .5, 1.5);
    paintRect(ctx, '#cac7d5', bodyX + .5, headY + 1.5, 1, 1);
  }
}
