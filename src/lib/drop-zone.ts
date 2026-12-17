import type { PhysicalPoint } from './api';

/** Sound editors mark themselves as drop zones with `data-drop-zone="<slot key>"`. */
const DROP_ZONE_ATTRIBUTE = 'data-drop-zone';

/**
 * The drop zone under a point reported by Tauri. Tauri reports physical pixels,
 * the DOM works in CSS pixels.
 */
export function dropZoneAt(
  point: PhysicalPoint,
  devicePixelRatio: number,
  root: Document = document,
): string | null {
  const element = root.elementFromPoint(point.x / devicePixelRatio, point.y / devicePixelRatio);
  return element?.closest(`[${DROP_ZONE_ATTRIBUTE}]`)?.getAttribute(DROP_ZONE_ATTRIBUTE) ?? null;
}
