import { render, screen } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import StatusRegion from '../../src/components/StatusRegion.svelte';

describe('StatusRegion', () => {
  it('always renders both live regions, even without a message', () => {
    render(StatusRegion, { announcement: null });

    expect(screen.getByRole('status')).toBeEmptyDOMElement();
    expect(screen.getByRole('alert')).toBeEmptyDOMElement();
  });

  it('shows the auto-save hint only while there is no message', async () => {
    const hint = 'Änderungen werden automatisch gespeichert.';
    const { rerender } = render(StatusRegion, { announcement: null });

    expect(screen.getByText(hint)).toBeInTheDocument();

    await rerender({ announcement: { id: 1, text: 'Gespeichert', politeness: 'polite' } });

    expect(screen.queryByText(hint)).not.toBeInTheDocument();
  });

  it('shows silent messages in place of the hint, outside the live regions', () => {
    render(StatusRegion, {
      announcement: { id: 3, text: 'Alles gespeichert.', politeness: 'off' },
    });

    expect(screen.getByText('Alles gespeichert.')).toBeInTheDocument();
    expect(
      screen.queryByText('Änderungen werden automatisch gespeichert.'),
    ).not.toBeInTheDocument();
    expect(screen.getByRole('status')).toBeEmptyDOMElement();
    expect(screen.getByRole('alert')).toBeEmptyDOMElement();
  });

  it('puts polite messages into the status region', () => {
    render(StatusRegion, { announcement: { id: 1, text: 'Gespeichert', politeness: 'polite' } });

    expect(screen.getByRole('status')).toHaveTextContent('Gespeichert');
    expect(screen.getByRole('alert')).toBeEmptyDOMElement();
  });

  it('puts errors into the alert region', () => {
    render(StatusRegion, {
      announcement: { id: 2, text: 'Nicht gespeichert', politeness: 'assertive' },
    });

    expect(screen.getByRole('alert')).toHaveTextContent('Nicht gespeichert');
    expect(screen.getByRole('status')).toBeEmptyDOMElement();
  });

  it('replaces the text node for a repeated message, so it is announced again', async () => {
    const { rerender } = render(StatusRegion, {
      announcement: { id: 1, text: 'Gespeichert', politeness: 'polite' },
    });
    const first = screen.getByText('Gespeichert');

    await rerender({ announcement: { id: 2, text: 'Gespeichert', politeness: 'polite' } });

    expect(screen.getByText('Gespeichert')).not.toBe(first);
  });
});
