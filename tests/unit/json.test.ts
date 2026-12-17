import { describe, expect, it } from 'vitest';
import { jsonEqual } from '../../src/lib/json';

describe('jsonEqual', () => {
  it.each([
    ['equal primitives', 'a', 'a'],
    ['null', null, null],
    [
      'objects with another key order',
      { a: 1, b: [true, { c: null }] },
      { b: [true, { c: null }], a: 1 },
    ],
    ['empty containers', [], []],
  ])('accepts %s', (_, a, b) => {
    expect(jsonEqual(a, b)).toBe(true);
  });

  it.each([
    ['different primitives', 1, 2],
    ['null and an object', null, {}],
    ['an object and null', {}, null],
    ['a primitive and an object', 'a', { a: 1 }],
    ['an array and an object', [], {}],
    ['different lengths', [1], [1, 2]],
    ['different keys', { a: 1 }, { b: 1 }],
    ['different nested values', { a: [1, 2] }, { a: [1, 3] }],
  ])('rejects %s', (_, a, b) => {
    expect(jsonEqual(a, b)).toBe(false);
  });
});
