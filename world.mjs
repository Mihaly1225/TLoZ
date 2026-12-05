const columns = 26;
const rows = 20;
const spacing = 48;
const collisionCell = spacing * 2;
const collisionColumns = Math.ceil((columns + 1) / 2);

export const worldWidth = (columns + 1) * spacing;
export const worldHeight = (rows + 1) * spacing;
export const worldBorder = 24;

export const amber = [255, 167, 86];
export const teal = [98, 233, 209];
export const violet = [200, 153, 255];

const forests = [
  {
    name: 'El bosque de los juramentos',
    ground: ['#263836', '#293d38', '#2e423b', '#33473e'],
    leaves: ['#1a2c2e', '#28413b', '#415848', '#304b41'],
    wetness: .13,
  },
  {
    name: 'La arboleda de cobre',
    ground: ['#373430', '#3c3830', '#413d33', '#474237'],
    leaves: ['#2b292d', '#493632', '#866347', '#594334'],
    wetness: .04,
  },
  {
    name: 'La ciénaga del velo',
    ground: ['#25363a', '#293b41', '#30434a', '#354952'],
    leaves: ['#1a2931', '#293d43', '#465961', '#314953'],
    wetness: .4,
  },
];

export function seedHash(seed) {
  let hash = 2166136261;
  for (const character of seed) {
    hash = Math.imul(hash ^ character.codePointAt(0), 16777619);
  }
  return hash >>> 0;
}

function seededRandom(seed) {
  let state = seedHash(seed);
  return (min, max) => {
    state = (state + 0x6d2b79f5) >>> 0;
    let bits = Math.imul(state ^ (state >>> 15), state | 1);
    bits ^= bits + Math.imul(bits ^ (bits >>> 7), bits | 61);
    return min + Math.floor(((bits ^ (bits >>> 14)) >>> 0) / 2 ** 32 * (max - min + 1));
  };
}

const cellAt = (col, row) => row * columns + col;
const point = cell => ({x: spacing * (1 + cell % columns), y: spacing * (1 + Math.floor(cell / columns))});
const cells = Array.from({length: columns * rows}, (_, cell) => {
  const col = cell % columns;
  const row = Math.floor(cell / columns);
  return [
    ...(col > 0 ? [cell - 1] : []),
    ...(col < columns - 1 ? [cell + 1] : []),
    ...(row > 0 ? [cell - columns] : []),
    ...(row < rows - 1 ? [cell + columns] : []),
  ];
});

function corridor(a, b, padding = 13) {
  return [
    Math.min(a.x, b.x) - padding, Math.min(a.y, b.y) - padding,
    Math.abs(a.x - b.x) + padding * 2, Math.abs(a.y - b.y) + padding * 2,
  ];
}

function carveRoutes(anchors, roll) {
  const costs = new Map();
  for (const [cell, neighbors] of cells.entries()) {
    for (const neighbor of neighbors) {
      if (neighbor > cell) costs.set(cell * cells.length + neighbor, roll(1, 9));
    }
  }

  const [start, ...destinations] = anchors;
  const connected = new Set([start]);
  const paths = [corridor(point(start), point(start))];

  for (const target of destinations) {
    // Find a low-cost route back to any trail already carved.
    const costsTo = cells.map(() => Infinity);
    const previous = cells.map(() => -1);
    const open = new Set(cells.keys());
    costsTo[target] = 0;
    while (open.size) {
      let closest = -1;
      for (const cell of open) {
        if (closest === -1 || costsTo[cell] < costsTo[closest]) closest = cell;
      }
      if (connected.has(closest)) {
        for (let cell = closest; previous[cell] !== -1; cell = previous[cell]) {
          const next = previous[cell];
          paths.push(corridor(point(cell), point(next)));
          connected.add(next);
        }
        break;
      }
      open.delete(closest);
      for (const neighbor of cells[closest]) {
        const edge = Math.min(closest, neighbor) * cells.length + Math.max(closest, neighbor);
        const cost = costsTo[closest] + costs.get(edge);
        if (cost >= costsTo[neighbor]) continue;
        costsTo[neighbor] = cost;
        previous[neighbor] = closest;
      }
    }
  }

  for (const cell of connected) {
    for (const neighbor of cells[cell]) {
      if (cell < neighbor && connected.has(neighbor) && roll(1, 5) === 1) {
        paths.push(corridor(point(cell), point(neighbor)));
      }
    }
  }
  return {paths, trail: [...connected].map(point)};
}

function overlaps([x, y, w, h], [left, top, width, height]) {
  return x + w > left && left + width > x && y + h > top && top + height > y;
}

export function terrainAt(world, x, y) {
  const [left, top, w, h] = world.sanctuary;
  if (x >= left && x < left + w && y >= top && y < top + h) return null;
  const band = Math.floor((x + Math.sin(y / 115 + world.terrainPhase) * 88) / (worldWidth / 3));
  return world.forests[Math.max(0, Math.min(2, band))];
}

function indexObstacles(obstacles) {
  const buckets = Array.from({length: collisionColumns * Math.ceil(worldHeight / collisionCell)}, () => []);
  for (const {bounds} of obstacles) {
    const [left, top, w, h] = bounds;
    for (let row = Math.floor(top / collisionCell); row <= Math.floor((top + h) / collisionCell); row++) {
      for (let col = Math.floor(left / collisionCell); col <= Math.floor((left + w) / collisionCell); col++) {
        buckets[row * collisionColumns + col].push(bounds);
      }
    }
  }
  return buckets;
}

export function isBlocked(world, x, y, radius) {
  if (x - radius < worldBorder || x + radius > worldWidth - worldBorder ||
      y - radius < worldBorder || y + radius > worldHeight - worldBorder) return true;
  for (let row = Math.floor((y - radius) / collisionCell); row <= Math.floor((y + radius) / collisionCell); row++) {
    for (let col = Math.floor((x - radius) / collisionCell); col <= Math.floor((x + radius) / collisionCell); col++) {
      const bucket = world.collision[row * collisionColumns + col];
      if (bucket.some(([left, top, w, h]) =>
        x + radius > left && x - radius < left + w && y + radius > top && y - radius < top + h)) return true;
    }
  }
  return false;
}

function scatter(world, clearings, roll) {
  const reserved = [
    ...world.paths,
    ...clearings.map(p => corridor(p, p, 33)),
    ...world.lamps.map(p => corridor(p, p, 8)),
  ];
  for (let y = 43; y < worldHeight - 54; y += 36) {
    for (let x = 43; x < worldWidth - 58; x += 38) {
      const left = x + roll(-8, 8);
      const top = y + roll(-6, 6);
      const forest = terrainAt(world, x, y);
      if (roll(1, 10) > (forest ? 8 : 6)) continue;
      const kind = forest
        ? (roll(1, 100) <= forest.wetness * 75 ? 'pool' : roll(1, 6) < 6 ? 'tree' : 'wall')
        : 'wall';
      const bounds = kind === 'tree' ? [left, top, 12, 8] :
        kind === 'pool' ? [left, top, roll(20, 36), roll(11, 20)] :
        [left, top, roll(13, 29), roll(12, 24)];
      const [bx, by, w, h] = bounds;
      if (reserved.some(area => overlaps([bx - 5, by - 5, w + 10, h + 10], area))) continue;
      world.obstacles.push({kind, bounds, forest});
      reserved.push(bounds);
    }
  }
}

function trailLamps(trail, count, clearings, roll) {
  const available = trail.filter(node => clearings.every(p => Math.hypot(p.x - node.x, p.y - node.y) >= spacing));
  const lamps = [];
  while (lamps.length < count && available.length) {
    const [node] = available.splice(roll(0, available.length - 1), 1);
    lamps.push({x: node.x + (roll(0, 1) ? 16 : -16), y: node.y + 5});
  }
  return lamps;
}

export function generateWorld(seed) {
  const roll = seededRandom(seed);
  const shift = roll(0, forests.length - 1);
  const spawnCell = cellAt(roll(11, 14), 17);
  const altarCol = roll(9, 16);
  const altarCell = cellAt(altarCol, 1);
  const bossCell = cellAt(altarCol + roll(-1, 1), 3);
  const shrineCells = [
    cellAt(roll(3, 7), roll(7, 13)),
    cellAt(roll(18, 22), roll(7, 13)),
    cellAt(roll(10, 15), roll(6, 10)),
  ];
  const names = ['Valor', 'Memoria', 'Juramento'];
  const tints = [amber, teal, violet];
  // Shuffle which seal occupies each clearing.
  for (let i = names.length - 1; i > 0; i--) {
    const j = roll(0, i);
    [shrineCells[i], shrineCells[j]] = [shrineCells[j], shrineCells[i]];
  }
  const shrines = shrineCells.map((cell, index) => ({
    ...point(cell), name: names[index], tint: tints[index],
  }));
  const spawn = point(spawnCell);
  const beacon = point(altarCell);
  const boss = point(bossCell);
  const route = carveRoutes([
    spawnCell, ...shrineCells, bossCell, altarCell,
    cellAt(roll(3, 6), roll(2, 4)), cellAt(roll(19, 22), roll(3, 5)),
    cellAt(roll(3, 6), roll(16, 18)), cellAt(roll(20, 23), roll(16, 18)),
  ], roll);
  const world = {
    forests: [...forests.slice(shift), ...forests.slice(0, shift)],
    terrainPhase: roll(0, 628) / 100,
    sanctuary: [beacon.x - 116, 52, 232, 156],
    spawn, beacon, boss, shrines,
    guards: shrines.map(({x, y}) => ({x: x + roll(-16, 16), y: y + roll(19, 24)})),
    paths: route.paths,
    lamps: [
      {x: spawn.x - 22, y: spawn.y + 4},
      {x: beacon.x - 24, y: 104}, {x: beacon.x + 24, y: 104},
      {x: boss.x - 26, y: boss.y + 14}, {x: boss.x + 26, y: boss.y + 14},
      ...trailLamps(route.trail, 32, [spawn, beacon, boss, ...shrines], roll),
    ],
    obstacles: [],
  };
  scatter(world, [spawn, beacon, boss, ...shrines], roll);
  world.collision = indexObstacles(world.obstacles);
  return world;
}
