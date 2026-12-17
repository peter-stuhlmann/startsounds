import { render, screen, waitFor, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import App from '../../src/App.svelte';
import * as api from '../../src/lib/api';
import { axeViolations } from '../helpers/axe';
import { profile, rule, settings, sound, WORD } from '../helpers/fixtures';
import { backend, unlisten } from '../helpers/mock-api';

vi.mock(import('../../src/lib/api'), () => import('../helpers/mock-api'));

async function renderLoaded() {
  const view = render(App);
  await screen.findByRole('heading', { level: 1, name: 'SoundStarter' });
  return { ...view, user: userEvent.setup() };
}

describe('App', () => {
  it('says that it is loading', () => {
    vi.mocked(api.getSettings).mockReturnValue(new Promise(() => undefined));

    render(App);

    expect(screen.getByRole('status')).toHaveTextContent('Einstellungen werden geladen …');
  });

  it('shows the settings window with all sections', async () => {
    await renderLoaded();

    expect(screen.getByRole('banner')).toBeInTheDocument();
    expect(screen.getByRole('main')).toBeInTheDocument();
    expect(screen.getByRole('region', { name: 'Profil' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: 'Programme' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: 'Allgemein' })).toBeInTheDocument();
    expect(screen.getByRole('article', { name: 'Microsoft Teams' })).toBeInTheDocument();
    expect(screen.getByRole('switch', { name: 'Ruhemodus' })).not.toBeChecked();
  });

  it('has no accessibility violations', async () => {
    vi.mocked(api.getSettings).mockResolvedValue(
      settings({
        profiles: [
          profile({
            rules: [
              rule({ onExit: sound({ source: { kind: 'file', path: '/music/bye.ogg' } }) }),
              rule({ id: 'rule-word', program: WORD, onStart: null }),
            ],
          }),
        ],
      }),
    );
    const { container } = await renderLoaded();

    expect(await axeViolations(container)).toEqual([]);
  });

  it('saves the quiet mode and shows that without announcing it', async () => {
    const { user } = await renderLoaded();
    const statusBar = screen.getByRole('contentinfo');
    expect(statusBar).toHaveTextContent('Änderungen werden automatisch gespeichert.');

    await user.click(screen.getByRole('switch', { name: 'Ruhemodus' }));

    expect(screen.getByRole('switch', { name: 'Ruhemodus' })).toBeChecked();
    await waitFor(() => {
      expect(api.saveSettings).toHaveBeenCalledWith(expect.objectContaining({ quietMode: true }));
    });
    expect(await within(statusBar).findByText('Alles gespeichert.')).toBeInTheDocument();
    expect(within(statusBar).getByRole('status')).toBeEmptyDOMElement();
  });

  it('fetches the settings again once it listens, so no tray change is lost', async () => {
    vi.mocked(api.getSettings)
      .mockResolvedValueOnce(settings())
      .mockResolvedValueOnce(settings({ quietMode: true }));

    await renderLoaded();

    expect(await screen.findByText('Ruhemodus ist an.')).toBeInTheDocument();
    expect(screen.getByRole('switch', { name: 'Ruhemodus' })).toBeChecked();
    expect(vi.mocked(api.onSettingsChanged).mock.invocationCallOrder[0]).toBeLessThan(
      vi.mocked(api.getSettings).mock.invocationCallOrder[1] ?? 0,
    );
  });

  it('follows the tray menu and the playback state', async () => {
    const { container } = await renderLoaded();
    await waitFor(() => {
      expect(backend.settingsChanged).not.toBeNull();
    });

    backend.settingsChanged?.(settings({ activeProfileId: 'evening' }));
    expect(await screen.findByText('Profil „Feierabend“ ist jetzt aktiv.')).toBeInTheDocument();
    expect(screen.getByRole('combobox', { name: 'Aktives Profil' })).toHaveValue('evening');

    backend.playbackChanged?.(true);
    await waitFor(() => {
      expect(container.querySelector('.masthead .eq--playing')).not.toBeNull();
    });
  });

  it('unsubscribes when it goes away', async () => {
    const { unmount } = await renderLoaded();
    await waitFor(() => {
      expect(api.onCloseRequested).toHaveBeenCalled();
    });

    unmount();

    await waitFor(() => {
      expect(unlisten).toHaveBeenCalledTimes(4);
    });
  });

  it('explains a loading error and tries again on request', async () => {
    vi.mocked(api.getSettings).mockRejectedValueOnce({ code: 'x', message: 'Datei kaputt.' });
    render(App);
    const user = userEvent.setup();

    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Die Einstellungen lassen sich nicht laden: Datei kaputt.',
    );
    expect(screen.getByRole('heading', { level: 1, name: 'Hoppla.' })).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Erneut versuchen' }));

    expect(
      await screen.findByRole('heading', { level: 1, name: 'SoundStarter' }),
    ).toBeInTheDocument();
  });
});
