import assert from 'node:assert/strict';
import test from 'node:test';
import {generateWorld, isBlocked, worldHeight, worldWidth} from './world.mjs';

test('a seed reproduces the valley and different seeds vary its trails and objectives', () => {
  const layouts = Array.from({length: 32}, (_, index) => generateWorld(`Avalón-${index}`));
  assert.deepEqual(layouts[0], generateWorld('Avalón-0'));
  assert.equal(new Set(layouts.map(world => JSON.stringify(world.paths))).size, layouts.length);
  assert.equal(new Set(layouts.map(world => JSON.stringify(world.shrines))).size, layouts.length);
});

function reachable(world, radius) {
  const step = 6;
  const width = worldWidth / step;
  const height = worldHeight / step;
  const visited = new Uint8Array(width * height);
  const spawn = world.spawn.y / step * width + world.spawn.x / step;
  const queue = [spawn];
  visited[spawn] = 1;
  for (let index = 0; index < queue.length; index++) {
    const cell = queue[index];
    for (const next of [cell - 1, cell + 1, cell - width, cell + width]) {
      if (visited[next]) continue;
      const x = (next % width) * step;
      const y = Math.floor(next / width) * step;
      if (isBlocked(world, x, y, radius)) continue;
      visited[next] = 1;
      queue.push(next);
    }
  }
  return ({x, y}) => Boolean(visited[Math.round(y / step) * width + Math.round(x / step)]);
}

test('all objectives share a walkable world across 128 seeds', () => {
  for (let index = 0; index < 128; index++) {
    const seed = `Avalón-${index}`;
    const world = generateWorld(seed);
    const route = reachable(world, 9);
    for (const target of [...world.shrines, ...world.guards, world.boss, world.beacon]) {
      assert.ok(route(target), `Unreachable objective in ${seed}: ${JSON.stringify(target)}`);
    }
  }
});
