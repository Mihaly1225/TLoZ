import {paintGround, paintHero, paintRect, pixelScale} from './art.mjs';
import {attackDuration, slashEnd, sweptHit} from './combat.mjs';
import {amber, generateWorld, isBlocked, seedHash, teal, terrainAt, violet, worldHeight, worldWidth} from './world.mjs';

const canvas = document.querySelector('#view');
const ctx = canvas.getContext('2d');
const width = canvas.width / pixelScale;
const height = canvas.height / pixelScale;
const lightCanvas = document.createElement('canvas');
lightCanvas.width = canvas.width;
lightCanvas.height = canvas.height;
const light = lightCanvas.getContext('2d');
const groundCanvas = document.createElement('canvas');
groundCanvas.width = worldWidth * pixelScale;
groundCanvas.height = worldHeight * pixelScale;
const ground = groundCanvas.getContext('2d');
ground.setTransform(pixelScale, 0, 0, pixelScale, 0, 0);

const minimap = document.querySelector('#minimap');
const mapContext = minimap.getContext('2d');
const mapBackground = document.createElement('canvas');
mapBackground.width = minimap.width;
mapBackground.height = minimap.height;
const mapGround = mapBackground.getContext('2d');
const mapScale = minimap.width / worldWidth;
const camera = {x: 0, y: 0};

const ui = Object.fromEntries(
  ['health', 'quest', 'location', 'notice', 'overlay', 'chapter', 'heading', 'story', 'proceed', 'pause', 'seed-form', 'seed-field', 'seed', 'seed-code', 'new-world']
    .map(id => [id, document.getElementById(id)])
);

const keys = new Set();
const keyboard = new Set(['arrowup', 'arrowdown', 'arrowleft', 'arrowright', 'w', 'a', 's', 'd', ' ', 'e', 'escape']);
let seed, world, scenerySeed;
let hero, enemies, boss, seals, bossAwake, state, messageTime, elapsed, particles, pointer;

function makeEnemy(x, y, seal, boss = false) {
  return {x, y, homeX: x, homeY: y, seal, boss, hp: boss ? 8 : 2, hit: 0, windup: 0, cooldown: 0, lastAttack: null};
}

function randomSeed() {
  return crypto.getRandomValues(new Uint32Array(1))[0].toString(16).padStart(8, '0');
}

function normalizeSeed(value) {
  return (value ?? '').trim().slice(0, ui.seed.maxLength) || randomSeed();
}

function reset(nextSeed) {
  seed = nextSeed;
  world = generateWorld(seed);
  scenerySeed = seedHash(seed);
  ui['seed-code'].textContent = seed;
  hero = {...world.spawn, heading: -Math.PI / 2, hp: 5, hit: 0, attack: null, step: 0};
  enemies = world.guards.map(({x, y}, index) => makeEnemy(x, y, index));
  boss = makeEnemy(world.boss.x, world.boss.y, null, true);
  enemies.push(boss);
  bossAwake = false;
  seals = world.shrines.map(() => false);
  particles = [];
  pointer = null;
  messageTime = 0;
  elapsed = 0;
  ui.notice.hidden = true;
  paintGround(ground, world, rand);
  drawMapBackground();
  updateCamera();
  updateHud();
}

function regionName() {
  return terrainAt(world, hero.x, hero.y)?.name ?? 'Las ruinas de Avalón';
}

function showIntro(nextSeed) {
  reset(nextSeed);
  ui.seed.value = seed;
  showScreen('intro', 'CAPÍTULO I', 'El juramento de la ceniza',
    'Tras la caída de Arturo, el faro de Avalón se apagó. Aelwen, última guardiana de la Mesa, debe reunir tres sellos y devolver la luz al valle.', 'Comenzar');
}

function showScreen(next, chapter, heading, story, action) {
  state = next;
  keys.clear();
  ui.chapter.textContent = chapter;
  ui.heading.textContent = heading;
  ui.story.textContent = story;
  ui.proceed.textContent = action;
  ui.overlay.hidden = false;
  ui['seed-field'].hidden = next !== 'intro';
  ui['new-world'].hidden = next === 'intro' || next === 'won';
  ui.pause.disabled = next !== 'paused';
  ui.pause.textContent = next === 'paused' ? 'Reanudar' : 'Pausa';
  ui.proceed.focus();
}

function play() {
  state = 'playing';
  ui.overlay.hidden = true;
  ui.pause.disabled = false;
  ui.pause.textContent = 'Pausa';
  document.activeElement?.blur();
}

function togglePause() {
  if (state === 'paused') play();
  else if (state === 'playing') showScreen('paused', regionName(), 'En pausa', 'Tu avance se conserva durante la pausa.', 'Continuar');
}

function updateHud() {
  ui.health.textContent = '♥'.repeat(hero.hp) + '♡'.repeat(5 - hero.hp);
  ui.health.setAttribute('aria-label', `Salud: ${hero.hp} de 5`);
  const count = seals.filter(Boolean).length;
  ui.quest.textContent = count < seals.length
    ? `Sellos · ${count}/${seals.length}` : (boss.hp ? 'Derrota al guardián en las ruinas' : 'Enciende el faro');
  ui.location.textContent = regionName();
}

function say(message) {
  ui.notice.textContent = message;
  ui.notice.hidden = false;
  messageTime = 3.5;
}

function interact() {
  const index = world.shrines.findIndex(shrine => distance(hero, shrine) < 23);
  if (index !== -1) {
    const shrine = world.shrines[index];
    if (seals[index]) say(`El sello de ${shrine.name} ya está encendido.`);
    else if (enemies[index].hp > 0) say('Derrota a la sombra que custodia el sello.');
    else {
      seals[index] = true;
      hero.hp = Math.min(5, hero.hp + 1);
      burst(shrine.x, shrine.y - 8, shrine.tint, 24);
      bossAwake = seals.every(Boolean);
      say(bossAwake ? 'Los tres sellos despiertan al guardián de las ruinas del norte.' : `Has recuperado el sello de ${shrine.name}.`);
      updateHud();
    }
  } else if (distance(hero, world.beacon) < 24) {
    if (!bossAwake) say('El faro necesita los tres sellos dispersos por el valle.');
    else if (boss.hp > 0) say('El guardián aún encadena la llama.');
    else showScreen('won', 'FIN DEL CAPÍTULO', 'Amanece en Avalón', 'La llama vuelve a arder. Los pueblos del valle se reúnen bajo su luz y juran levantar una nueva Mesa.', 'Nuevo mundo');
  }
}

function pointerAngle(target = pointer) {
  if (!target) return hero.heading;
  const box = canvas.getBoundingClientRect();
  const x = camera.x + (target.clientX - box.left) * width / box.width;
  const y = camera.y + (target.clientY - box.top) * height / box.height;
  return Math.hypot(x - hero.x, y - hero.y) < 2 ? hero.heading : Math.atan2(y - hero.y, x - hero.x);
}

function startAttack(angle) {
  if (state !== 'playing' || hero.attack) return;
  hero.attack = {angle, age: 0};
}

function trigger(key) {
  if (key === 'escape') togglePause();
  if (state !== 'playing') return;
  if (key === 'e') interact();
  if (key === ' ') startAttack(pointerAngle());
}

canvas.addEventListener('pointermove', event => {
  if (event.pointerType !== 'touch') pointer = {clientX: event.clientX, clientY: event.clientY};
});
canvas.addEventListener('pointerleave', () => { pointer = null; });
canvas.addEventListener('pointerdown', event => {
  if (event.button !== 0) return;
  startAttack(pointerAngle(event));
});

document.addEventListener('keydown', event => {
  if (event.target instanceof HTMLInputElement || event.ctrlKey || event.metaKey || event.altKey) return;
  const key = event.key.toLowerCase();
  if (!keyboard.has(key) || (key === ' ' && event.target instanceof HTMLButtonElement)) return;
  event.preventDefault();
  keys.add(key);
  if (!event.repeat) trigger(key);
});
document.addEventListener('keyup', event => keys.delete(event.key.toLowerCase()));
window.addEventListener('blur', () => {
  keys.clear();
  pointer = null;
  if (state === 'playing') togglePause();
});
for (const button of document.querySelectorAll('[data-key]')) {
  const key = button.dataset.key;
  button.addEventListener('pointerdown', event => {
    event.preventDefault();
    button.setPointerCapture(event.pointerId);
    keys.add(key);
    if (key === ' ') startAttack(hero.heading);
    else trigger(key);
  });
  for (const type of ['pointerup', 'pointercancel', 'lostpointercapture']) {
    button.addEventListener(type, () => keys.delete(key));
  }
  button.addEventListener('click', event => {
    if (event.detail === 0) trigger(key);
  });
}
ui.pause.addEventListener('click', togglePause);
ui['new-world'].addEventListener('click', () => showIntro(randomSeed()));
ui['seed-form'].addEventListener('submit', event => {
  event.preventDefault();
  if (state === 'won') {
    showIntro(randomSeed());
    return;
  }
  if (state === 'intro') {
    const nextSeed = normalizeSeed(ui.seed.value);
    if (nextSeed !== seed) reset(nextSeed);
    const url = new URL(location.href);
    url.searchParams.set('semilla', seed);
    history.replaceState(null, '', url);
  }
  if (state === 'dead') reset(seed);
  play();
});

function distance(a, b) {
  return Math.hypot(a.x - b.x, a.y - b.y);
}

function move(actor, dx, dy, radius) {
  if (!isBlocked(world, actor.x + dx, actor.y, radius)) actor.x += dx;
  if (!isBlocked(world, actor.x, actor.y + dy, radius)) actor.y += dy;
}

function burst(x, y, tint, count) {
  for (let i = 0; i < count; i++) {
    const angle = Math.random() * Math.PI * 2;
    const speed = 12 + Math.random() * 46;
    particles.push({x, y, vx: Math.cos(angle) * speed, vy: Math.sin(angle) * speed, life: .25 + Math.random() * .45, tint});
  }
}

function clearStrike(a, b) {
  const steps = Math.ceil(distance(a, b) / 4);
  for (let i = 1; i < steps; i++) {
    if (isBlocked(world, a.x + (b.x - a.x) * i / steps, a.y + (b.y - a.y) * i / steps, 1)) return false;
  }
  return true;
}

function update(dt) {
  elapsed += dt;
  hero.hit = Math.max(0, hero.hit - dt);
  const attack = hero.attack;
  const previousAge = attack?.age ?? 0;
  if (attack) attack.age += dt;
  const dx = Number(keys.has('d') || keys.has('arrowright')) - Number(keys.has('a') || keys.has('arrowleft'));
  const dy = Number(keys.has('s') || keys.has('arrowdown')) - Number(keys.has('w') || keys.has('arrowup'));
  if (dx || dy) {
    hero.heading = Math.atan2(dy, dx);
    const speed = (attack && attack.age < slashEnd ? 66 : 104) * dt / Math.hypot(dx, dy);
    move(hero, dx * speed, dy * speed, 5);
    hero.step += dt * 12;
  } else hero.step = 0;
  const location = regionName();
  if (ui.location.textContent !== location) ui.location.textContent = location;
  if (messageTime > 0) {
    messageTime -= dt;
    if (messageTime <= 0) ui.notice.hidden = true;
  }
  for (const enemy of enemies) {
    if (enemy.hp <= 0 || (enemy.boss && !bossAwake)) continue;
    enemy.hit = Math.max(0, enemy.hit - dt);
    enemy.cooldown -= dt;
    const gap = distance(hero, enemy);
    if (attack && enemy.lastAttack !== attack && gap < (enemy.boss ? 43 : 38) &&
      sweptHit(attack, previousAge, Math.atan2(enemy.y - hero.y, enemy.x - hero.x), enemy.boss ? .34 : .22) &&
      clearStrike(hero, enemy)) {
      enemy.lastAttack = attack;
      enemy.hp -= 1;
      enemy.windup = 0;
      enemy.cooldown = .5;
      enemy.hit = .22;
      move(enemy, Math.cos(attack.angle) * 8, Math.sin(attack.angle) * 8, enemy.boss ? 9 : 5);
      burst(enemy.x, enemy.y - 8, enemy.hp ? amber : violet, enemy.hp ? 6 : 18);
      updateHud();
      continue;
    }
    if (enemy.hit) continue;
    const reach = enemy.boss ? 29 : 17;
    if (enemy.windup > 0) {
      enemy.windup -= dt;
      if (enemy.windup <= 0) {
        enemy.cooldown = enemy.boss ? .8 : .95;
        burst(enemy.x, enemy.y, amber, 7);
        if (gap < reach && hero.hit <= 0 && clearStrike(hero, enemy)) {
          hero.hp -= 1;
          hero.hit = .85;
          updateHud();
          if (!hero.hp) {
            showScreen('dead', 'EL JURAMENTO SIGUE EN PIE', 'Has caído', 'Los sellos aguardan un nuevo intento.', 'Reintentar');
            return;
          }
        }
      }
      continue;
    }
    if (gap < reach - 3 && enemy.cooldown <= 0 && clearStrike(hero, enemy)) {
      enemy.windup = enemy.boss ? .48 : .4;
      continue;
    }
    const home = {x: enemy.homeX, y: enemy.homeY};
    const nearHome = distance(hero, home) < (enemy.boss ? 147 : 85);
    const target = nearHome && gap < (enemy.boss ? 125 : 67) ? hero : home;
    const length = distance(enemy, target);
    if (length > 3 && (target !== hero || gap > reach - 5)) {
      const speed = (enemy.boss ? 42 : 34) * dt / length;
      move(enemy, (target.x - enemy.x) * speed, (target.y - enemy.y) * speed, enemy.boss ? 9 : 5);
    }
  }
  if (attack && attack.age >= attackDuration) hero.attack = null;
  particles = particles.filter(particle => particle.life > 0);
  for (const p of particles) {
    p.life -= dt;
    p.x += p.vx * dt;
    p.y += p.vy * dt;
  }
}

function rect(color, x, y, w, h) {
  paintRect(ctx, color, x, y, w, h);
}

function rand(x, y, salt = 0) {
  const hash = scenerySeed ^ (Math.imul(x + salt * 41, 374761393) + Math.imul(y + salt * 17, 668265263));
  return ((hash ^ (hash >>> 13)) >>> 0) % 997 / 997;
}

function shadow(x, y, radius) {
  ctx.fillStyle = '#10131b88';
  ctx.beginPath();
  ctx.ellipse(Math.round(x), Math.round(y), radius, radius * .42, 0, 0, Math.PI * 2);
  ctx.fill();
}

function tree(x, y, forest) {
  const [shade, crown, highlight, leafShade] = forest.leaves;
  const sway = Math.round(rand(x, y, 18) * 6) - 3;
  shadow(x + 3, y, 15);
  rect('#342e32', x - 3, y - 23, 6, 23);
  rect('#51403c', x - 3, y - 20, 2, 18);
  rect('#8f7051', x - 1, y - 19, .5, 15);
  rect('#242733', x + 2, y - 20, .5, 18);
  for (let row = 0; row < 12; row++) {
    const spread = 5 + Math.min(row, 11 - row) * 2.2 + rand(x, y + row, 4) * 2;
    const top = y - 42 + row * 2.7;
    rect(shade, x + sway - spread, top, spread * 2, 3.5);
    rect(crown, x + sway - spread + 1.5, top, spread * 2 - 4, 2);
    for (let j = 0; j < 8; j++) {
      const leaf = rand(x + row, y + j, 2);
      rect(row < 7 || j % 3 === 0 ? highlight : leafShade,
        x + sway - spread + 1 + leaf * (spread * 2 - 4), top + j % 4 * .5, j % 3 === 0 ? 2 : 1, .5);
    }
  }
}

function pool(x, y, w, h, time, lights) {
  rect('#161f29', x, y + 2, w, h - 4);
  rect('#203943', x + 2, y, w - 4, h);
  rect('#294951', x + 2, y + 3, w - 4, h - 6);
  const ripple = .5 + Math.sin(time * 2 + x) * .5;
  rect('#3c6269', x + 4 + ripple * (w - 14), y + 5, 5, 1);
  rect('#35565e', x + w * .42, y + h - 5, 7, 1);
  sheen(x + 3, y + h - 3, w - 6, 1, lights);
}

function masonry(x, y, w, h, lights) {
  rect('#151a24', x - 1, y, w + 2, h + 4);
  rect('#48505d', x, y, w, h - 3);
  for (let row = 0; row < h - 3; row += 7) {
    rect('#282e39', x, y + row, w, 1);
    for (let col = row % 2 ? 6 : 12; col < w; col += 12) {
      rect('#303642', x + col, y + row, 1, Math.min(7, h - row - 3));
    }
  }
  rect('#636b74', x, y, w, 2);
  for (let row = 2; row < h - 4; row += 3) {
    const width = 1 + rand(x, y + row, 5) * 3;
    const chip = x + 1 + rand(x, y + row, 9) * (w - 6);
    rect('#ffffff30', chip, y + row, width, .5);
    rect('#25293682', chip + .5, y + row + .5, width, .5);
  }
  sheen(x + 2, y + 2, w - 4, 2, lights);
}

function sheen(x, y, w, h, lights) {
  for (const source of lights) {
    const proximity = Math.max(0, 1 - Math.hypot(source.x - (x + w / 2), source.y - y) / 66);
    if (!proximity) continue;
    const highlight = Math.max(.05, Math.min(.95, (source.x - x) / w));
    const tint = source.tint.join(',');
    const reflection = ctx.createLinearGradient(x, 0, x + w, 0);
    reflection.addColorStop(0, `rgba(${tint},0)`);
    reflection.addColorStop(highlight, `rgba(${tint},${proximity * source.strength})`);
    reflection.addColorStop(1, `rgba(${tint},0)`);
    rect(reflection, x, y, w, h);
  }
}

function visible(x, y, margin = 48) {
  return x >= camera.x - margin && y >= camera.y - margin &&
    x <= camera.x + width + margin && y <= camera.y + height + margin;
}

function sources(time) {
  const list = world.lamps.map(({x, y}, index) => ({
    x, y: y - 10, tint: amber, radius: 46, strength: .72 + Math.sin(time * 11 + index * 4) * .1,
  }));
  world.shrines.forEach((shrine, index) => list.push({
    x: shrine.x, y: shrine.y - 10, tint: shrine.tint,
    radius: seals[index] ? 62 : 33, strength: seals[index] ? .94 : .54,
  }));
  list.push({
    x: world.beacon.x, y: world.beacon.y - 10, tint: teal, radius: boss.hp ? 43 : 95, strength: boss.hp ? .65 : .93,
  });
  return list.filter(source => visible(source.x, source.y, source.radius + 18));
}

function crystal(x, y, tint) {
  const rgb = tint.join(',');
  shadow(x, y + 1, 10);
  rect('#202637', x - 8, y - 3, 16, 5);
  rect('#6e7984', x - 7, y - 5, 14, 2);
  rect(`rgba(${rgb},.6)`, x - 5, y - 14, 10, 9);
  rect(`rgb(${rgb})`, x - 3, y - 18, 6, 13);
  rect('#fff3dd', x - 1, y - 17, 2, 7);
  rect('#273946', x + 2, y - 12, 2, 5);
}

function torch(x, y, time) {
  shadow(x, y, 6);
  rect('#29272e', x - 2, y - 10, 4, 10);
  rect('#b48360', x - 2, y - 10, 1, 8);
  rect('#ef8550', x - 3, y - 13, 6, 4);
  rect('#fff1bc', x - 1, y - 15 - Math.round(Math.sin(time * 13 + x)), 2, 5);
}

function drawHero(lights) {
  shadow(hero.x, hero.y, 8);
  if (hero.hit && Math.floor(hero.hit * 24) % 2) return;
  paintHero(ctx, hero, pointerAngle(), lights, sheen);
}

function drawEnemy(enemy, time, lights) {
  const {x, y, boss} = enemy;
  const size = boss ? 2 : 1;
  const bob = Math.round(Math.sin(time * 7 + enemy.homeX) * 1.2);
  shadow(x, y, 9 * size);
  if (enemy.windup > 0) {
    ctx.strokeStyle = '#ef917c';
    ctx.beginPath();
    ctx.ellipse(x, y, boss ? 29 : 17, boss ? 18 : 10, 0, 0, Math.PI * 2);
    ctx.stroke();
  }
  const top = y - 14 * size + bob;
  rect('#171723', x - 6 * size, top + 3 * size, 12 * size, 11 * size);
  rect(enemy.hit ? '#f3dfbc' : '#56607a', x - 4 * size, top, 8 * size, 10 * size);
  rect('#303044', x - 5 * size, top + 5 * size, 10 * size, 3 * size);
  rect(enemy.windup ? '#fff0b5' : '#e799ad', x - 3 * size, top + 6 * size, 6 * size, size);
  rect('#768293', x - 4 * size, top + 10 * size, 8 * size, 2 * size);
  rect('#b1acb1', x + 6 * size, top + 6 * size, 2 * size, 10 * size);
  sheen(x - 5 * size, top + 1, 10 * size, 2, lights);
  if (boss) {
    rect('#262332', x - 15, top - 6, 30, 2);
    rect('#e799ad', x - 15, top - 6, 30 * enemy.hp / 8, 2);
  }
}

function paintLight(lights) {
  light.resetTransform();
  light.clearRect(0, 0, lightCanvas.width, lightCanvas.height);
  light.setTransform(pixelScale, 0, 0, pixelScale, -camera.x * pixelScale, -camera.y * pixelScale);
  light.globalCompositeOperation = 'screen';
  for (const {x, y, radius, tint, strength} of lights) {
    const rgb = tint.join(',');
    const halo = light.createRadialGradient(x, y, 1, x, y, radius);
    halo.addColorStop(0, `rgba(${rgb},${strength * .67})`);
    halo.addColorStop(.24, `rgba(${rgb},${strength * .26})`);
    halo.addColorStop(1, `rgba(${rgb},0)`);
    light.fillStyle = halo;
    light.fillRect(x - radius, y - radius, radius * 2, radius * 2);
    const flare = light.createLinearGradient(x - 19, y, x + 19, y);
    flare.addColorStop(0, `rgba(${rgb},0)`);
    flare.addColorStop(.5, `rgba(${rgb},${strength * .9})`);
    flare.addColorStop(1, `rgba(${rgb},0)`);
    light.fillStyle = flare;
    light.fillRect(x - 19, y, 38, 1);
    light.fillStyle = `rgba(255,247,214,${strength * .65})`;
    light.fillRect(x, y - 3, 1, 7);
  }
  ctx.globalCompositeOperation = 'screen';
  ctx.drawImage(lightCanvas, 0, 0, width, height);
  ctx.globalCompositeOperation = 'source-over';
}

function updateCamera() {
  const follow = (position, span, limit) =>
    Math.round(Math.max(0, Math.min(limit - span, position - span / 2)) * pixelScale) / pixelScale;
  camera.x = follow(hero.x, width, worldWidth);
  camera.y = follow(hero.y, height, worldHeight);
}

function drawMapBackground() {
  mapGround.fillStyle = '#161b23';
  mapGround.fillRect(0, 0, minimap.width, minimap.height);
  for (let y = 0; y < minimap.height; y += 3) {
    for (let x = 0; x < minimap.width; x += 3) {
      const forest = terrainAt(world, x / mapScale, y / mapScale);
      paintRect(mapGround, forest?.ground[2] ?? '#595766', x, y, 3, 3);
    }
  }
  for (const [x, y, w, h] of world.paths) {
    paintRect(mapGround, '#7b7471', x * mapScale, y * mapScale, w * mapScale, h * mapScale);
  }
}

function drawMap() {
  mapContext.drawImage(mapBackground, 0, 0);
  mapContext.strokeStyle = '#d6cfab65';
  mapContext.strokeRect(camera.x * mapScale, camera.y * mapScale, width * mapScale, height * mapScale);
  const marker = (point, color, size) =>
    paintRect(mapContext, color, point.x * mapScale - size / 2, point.y * mapScale - size / 2, size, size);
  world.shrines.forEach((shrine, index) => {
    marker(shrine, seals[index] ? '#b3c3b677' : `rgb(${shrine.tint.join(',')})`, 3);
  });
  marker(world.beacon, bossAwake ? '#8ffce2' : '#88aaa6', 3.5);
  marker(hero, '#fff4c8', 3.5);
}

function drawBoundary() {
  for (let x = 10; x < worldWidth; x += 20) {
    if (visible(x, 28)) tree(x, 28 + rand(x, 4) * 7, terrainAt(world, x, 28));
    if (visible(x, worldHeight)) tree(x, worldHeight + rand(x, 9) * 7, terrainAt(world, x, worldHeight));
  }
  for (let y = 67; y < worldHeight; y += 22) {
    if (visible(13, y)) tree(13 + rand(8, y) * 7, y, terrainAt(world, 13, y));
    if (visible(worldWidth - 10, y)) tree(worldWidth - 10 + rand(3, y) * 6, y, terrainAt(world, worldWidth - 10, y));
  }
}

function render(time) {
  const lights = sources(time);
  ctx.setTransform(pixelScale, 0, 0, pixelScale, -camera.x * pixelScale, -camera.y * pixelScale);
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(groundCanvas, camera.x * pixelScale, camera.y * pixelScale, canvas.width, canvas.height,
    camera.x, camera.y, width, height);
  drawBoundary();
  for (const shrine of world.shrines) {
    if (visible(shrine.x, shrine.y)) crystal(shrine.x, shrine.y, shrine.tint);
  }
  if (visible(world.beacon.x, world.beacon.y)) {
    const {x, y} = world.beacon;
    masonry(x - 27, y - 24, 54, 23, lights);
    crystal(x, y, teal);
  }
  for (const {x, y} of world.lamps) {
    if (visible(x, y)) torch(x, y, time);
  }

  const actors = enemies.filter(enemy => enemy.hp > 0 && visible(enemy.x, enemy.y)).concat(hero);
  for (const obstacle of world.obstacles) {
    const {kind, bounds} = obstacle;
    const [left, top, w, h] = bounds;
    const x = left + w / 2;
    const y = top + h;
    if (!visible(x, y)) continue;
    if (kind === 'pool') pool(...bounds, time, lights);
    else actors.push({...obstacle, x, y});
  }
  actors.sort((a, b) => a.y - b.y);
  for (const actor of actors) {
    if (actor === hero) drawHero(lights);
    else if (actor.kind === 'tree') tree(actor.x, actor.y, actor.forest);
    else if (actor.kind === 'wall') masonry(...actor.bounds, lights);
    else drawEnemy(actor, time, lights);
  }
  for (const p of particles) {
    rect(`rgba(${p.tint.join(',')},${Math.min(1, p.life * 2)})`, p.x, p.y, 2, 2);
  }
  ctx.setTransform(pixelScale, 0, 0, pixelScale, 0, 0);
  const vignette = ctx.createRadialGradient(width / 2, height / 2, 92, width / 2, height / 2, 274);
  vignette.addColorStop(0, '#11122200');
  vignette.addColorStop(1, '#0a0b1a87');
  rect(vignette, 0, 0, width, height);
  paintLight(lights);
  drawMap();
}

showIntro(normalizeSeed(new URLSearchParams(location.search).get('semilla')));
let lastTime;
requestAnimationFrame(function frame(now) {
  const dt = Math.max(0, Math.min(.04, (now - (lastTime ?? now)) / 1000));
  lastTime = now;
  if (state === 'playing') {
    update(dt);
    updateCamera();
  }
  render(state === 'intro' ? now / 1000 : elapsed);
  requestAnimationFrame(frame);
});
