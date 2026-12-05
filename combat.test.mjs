import assert from 'node:assert/strict';
import test from 'node:test';
import {angleDifference, slashEnd, sweptHit, windup} from './combat.mjs';

test('diagonal attacks hit only during the part of the sweep that reaches the enemy', () => {
  const diagonal = -Math.PI * .75;
  assert.equal(sweptHit({angle: diagonal, age: windup - .001}, 0, diagonal, .22), false);
  assert.equal(sweptHit({angle: diagonal, age: windup + .02}, windup, diagonal, .22), false);
  assert.equal(sweptHit({angle: diagonal, age: .17}, .14, diagonal, .22), true);
  assert.equal(sweptHit({angle: diagonal, age: .17}, .14, diagonal + Math.PI, .22), false);
  assert.equal(sweptHit({angle: diagonal, age: slashEnd + .04}, slashEnd, diagonal, .22), false);
});

test('a sweep passes continuously across the wrap between +π and -π', () => {
  assert.ok(Math.abs(angleDifference(Math.PI - .05, -Math.PI + .05) + .1) < 1e-9);
  assert.equal(sweptHit({angle: Math.PI - .05, age: .17}, .14, -Math.PI + .05, .22), true);
});
