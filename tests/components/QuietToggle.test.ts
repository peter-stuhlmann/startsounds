import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import QuietToggle from '../../src/components/QuietToggle.svelte';

describe('QuietToggle', () => {
  it('is a switch named "Ruhemodus" that shows its state as text', () => {
    render(QuietToggle, { checked: false, onchange: vi.fn() });

    const toggle = screen.getByRole('switch', { name: 'Ruhemodus' });
    expect(toggle).not.toBeChecked();
    expect(toggle).toHaveTextContent('Aus');
    expect(toggle).not.toHaveAccessibleDescription();
  });

  it('explains what the quiet mode does while it is on', () => {
    render(QuietToggle, { checked: true, onchange: vi.fn() });

    const toggle = screen.getByRole('switch', { name: 'Ruhemodus' });
    expect(toggle).toBeChecked();
    expect(toggle).toHaveTextContent('An');
    expect(toggle).toHaveAccessibleDescription('Programme bleiben still. Testen geht trotzdem.');
  });

  it.each([
    [false, true],
    [true, false],
  ])('asks to switch from %s to %s', async (checked, expected) => {
    const onchange = vi.fn();
    render(QuietToggle, { checked, onchange });

    await userEvent.click(screen.getByRole('switch'));

    expect(onchange).toHaveBeenCalledWith(expected);
  });
});
