import { afterEach, describe, expect, it, vi } from 'vitest';
import { dropZoneAt } from '../../src/lib/drop-zone';

function stubElementFromPoint(element: Element | null) {
  const elementFromPoint = vi.fn<(x: number, y: number) => Element | null>(() => element);
  Object.defineProperty(document, 'elementFromPoint', {
    value: elementFromPoint,
    configurable: true,
  });
  return elementFromPoint;
}

describe('dropZoneAt', () => {
  afterEach(() => {
    document.body.innerHTML = '';
  });

  it('converts physical pixels to CSS pixels and finds the zone around the element', () => {
    document.body.innerHTML = `
      <fieldset data-drop-zone="start:rule-1"><label id="inner">Sound</label></fieldset>`;
    const elementFromPoint = stubElementFromPoint(document.getElementById('inner'));

    expect(dropZoneAt({ x: 300, y: 150 }, 1.5)).toBe('start:rule-1');
    expect(elementFromPoint).toHaveBeenCalledWith(200, 100);
  });

  it('returns null outside of any zone', () => {
    document.body.innerHTML = '<p id="outside">Text</p>';
    stubElementFromPoint(document.getElementById('outside'));

    expect(dropZoneAt({ x: 1, y: 1 }, 1)).toBeNull();
  });

  it('returns null outside of the document', () => {
    stubElementFromPoint(null);

    expect(dropZoneAt({ x: -5, y: -5 }, 1)).toBeNull();
  });
});
