import axe from 'axe-core';

/**
 * Runs axe-core and returns the violations in a readable form. jsdom cannot compute
 * colours, so contrast is checked separately in tokens.test.ts.
 */
export async function axeViolations(node: Element): Promise<string[]> {
  const results = await axe.run(node, { rules: { 'color-contrast': { enabled: false } } });
  return results.violations.map(
    ({ id, nodes }) => `${id}: ${nodes.map(({ html }) => html).join(' | ')}`,
  );
}
