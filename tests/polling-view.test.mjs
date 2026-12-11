import test from 'node:test';
import assert from 'node:assert/strict';
import { pollingRateSegments, signalThresholdOptions } from '../src/polling-view.js';

test('signal reminder offers 50–95 percent thresholds including the default', () => {
  assert.deepEqual(signalThresholdOptions(), [50, 55, 60, 65, 70, 75, 80, 85, 90, 95]);
});

test('polling chart maps target rate to target grid and uses actual timestamps', () => {
  const points = pollingRateSegments([
    { atMs: 99_900, hz: 1000 },
    { atMs: 100_000, hz: 1000 },
  ], 1000, 100_000);
  assert.deepEqual(points, ['882.6,129.0 884.0,129.0']);
});

test('polling chart leaves long idle gaps disconnected', () => {
  const points = pollingRateSegments([
    { atMs: 1_000, hz: 1000 },
    { atMs: 3_000, hz: 1000 },
    { atMs: 3_250, hz: 1000 },
  ], 1000, 3_250);
  assert.deepEqual(points, ['880.5,129.0 884.0,129.0']);
  assert.deepEqual(pollingRateSegments([], 1000), []);
});
