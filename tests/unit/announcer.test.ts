import { describe, expect, it } from 'vitest';
import { Announcer } from '../../src/lib/announcer.svelte';

describe('Announcer', () => {
  it('starts without a message', () => {
    expect(new Announcer().current).toBeNull();
  });

  it('keeps the latest message with its politeness', () => {
    const announcer = new Announcer();

    announcer.polite('Gespeichert');
    expect(announcer.current).toMatchObject({ text: 'Gespeichert', politeness: 'polite' });

    announcer.assertive('Fehler');
    expect(announcer.current).toMatchObject({ text: 'Fehler', politeness: 'assertive' });
  });

  it('gives every message a new id, so repeated texts are announced again', () => {
    const announcer = new Announcer();

    announcer.polite('Gespeichert');
    const first = announcer.current?.id;
    announcer.polite('Gespeichert');

    expect(announcer.current?.id).not.toBe(first);
  });

  it('shows silent messages, but never over an error', () => {
    const announcer = new Announcer();

    announcer.show('Alles gespeichert.');
    expect(announcer.current).toMatchObject({ text: 'Alles gespeichert.', politeness: 'off' });

    announcer.polite('Teams ist dabei.');
    announcer.show('Alles gespeichert.');
    expect(announcer.current?.politeness).toBe('off');

    announcer.assertive('Nicht gespeichert.');
    announcer.show('Alles gespeichert.');
    expect(announcer.current).toMatchObject({
      text: 'Nicht gespeichert.',
      politeness: 'assertive',
    });
  });
});
