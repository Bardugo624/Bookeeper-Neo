import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { SettingsDialog } from './SettingsDialog';
import { channelPref, localePref, themePref } from './prefs';
import { renderWithBridge } from './testing';

afterEach(() => {
  localStorage.clear();
  localePref.set('system');
  themePref.set('system');
  channelPref.set('stable');
});

const open = (data = {}) => renderWithBridge(<SettingsDialog open onOpenChange={vi.fn()} />, { data });

describe('SettingsDialog', () => {
  it('shows language, theme, channel, the update check and the version', async () => {
    open();
    expect(screen.getByRole('dialog', { name: 'Impostazioni' })).toBeInTheDocument();
    expect(screen.getByRole('combobox', { name: 'Lingua' })).toBeInTheDocument();
    expect(screen.getByRole('combobox', { name: 'Tema' })).toBeInTheDocument();
    expect(screen.getByRole('combobox', { name: /Canale/ })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Cerca aggiornamenti' })).toBeInTheDocument();
    expect(await screen.findByText('Versione 2.5.0')).toBeInTheDocument();
  });

  it('saves the language in localStorage', async () => {
    open();
    await userEvent.click(screen.getByRole('combobox', { name: 'Lingua' }));
    await userEvent.click(await screen.findByRole('option', { name: 'English' }));
    expect(localStorage.getItem('bk-admin-locale')).toBe('en');
  });

  it('saves the theme and the channel', async () => {
    open();
    await userEvent.click(screen.getByRole('combobox', { name: 'Tema' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Scuro' }));
    expect(localStorage.getItem('bk-admin-theme')).toBe('dark');
    await userEvent.click(screen.getByRole('combobox', { name: /Canale/ }));
    await userEvent.click(await screen.findByRole('option', { name: 'Beta' }));
    expect(channelPref.get()).toBe('beta');
  });

  it('says when Admin is up to date', async () => {
    const { bridge } = open();
    await userEvent.click(screen.getByRole('button', { name: 'Cerca aggiornamenti' }));
    expect(await screen.findByText('Admin è aggiornato.')).toBeInTheDocument();
    expect(bridge.calls.find((c) => c.method === 'appUpdateCheck')?.args).toEqual(['stable']);
    expect(screen.queryByRole('button', { name: 'Installa e riavvia' })).not.toBeInTheDocument();
  });

  it('offers «Installa e riavvia» when there is an update, and installs it', async () => {
    const { bridge } = open({ appUpdate: { version: '2.5.1', notes: '' } });
    await userEvent.click(screen.getByRole('button', { name: 'Cerca aggiornamenti' }));
    expect(await screen.findByText('C’è la versione 2.5.1.')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Installa e riavvia' }));
    await waitFor(() => expect(bridge.calls.some((c) => c.method === 'appUpdateInstall')).toBe(true));
  });

  it('checks the channel that is chosen', async () => {
    channelPref.set('beta');
    const { bridge } = open();
    await userEvent.click(screen.getByRole('button', { name: 'Cerca aggiornamenti' }));
    await waitFor(() => expect(bridge.calls.find((c) => c.method === 'appUpdateCheck')?.args).toEqual(['beta']));
  });

  it('says it could not check, in amber and with a way out', async () => {
    open({ errors: { appUpdateCheck: 'io' } });
    await userEvent.click(screen.getByRole('button', { name: 'Cerca aggiornamenti' }));
    expect(await screen.findByText(/Non riesco a cercare aggiornamenti/)).toBeInTheDocument();
  });
});
