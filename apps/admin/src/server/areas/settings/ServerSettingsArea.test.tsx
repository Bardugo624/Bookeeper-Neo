import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useLocation } from 'react-router';
import { describe, expect, it } from 'vitest';
import { rossiServer, ROSSI_ID } from '../../../bridge/scenarios/overview';
import { scenario as uninstallScenario } from '../../../bridge/scenarios/uninstall';
import { renderRoutes } from '../../../shell/testing';
import { ServerSettingsArea } from './ServerSettingsArea';

function Where() {
  const l = useLocation();
  return <output data-testid="where">{l.pathname + l.search}</output>;
}

const routes = [
  { path: '/server/:id/*', element: <ServerSettingsArea /> },
  { path: '/', element: <Where /> },
];
const at = `/server/${ROSSI_ID}/settings`;
const data = () => ({ servers: [rossiServer()] });

describe('ServerSettingsArea', () => {
  it('renames the server in the list', async () => {
    const { bridge } = renderRoutes(routes, at, { data: data() });
    const field = await screen.findByRole('textbox', { name: 'Nome nell’elenco' });
    expect(field).toHaveValue('Libreria Rossi');
    await userEvent.clear(field);
    await userEvent.type(field, 'Biblioteca Rossi{Enter}');
    await waitFor(() => expect(bridge.calls.find((c) => c.method === 'serverRename')?.args).toEqual([ROSSI_ID, 'Biblioteca Rossi']));
  });

  it('does not rename to nothing', async () => {
    const { bridge } = renderRoutes(routes, at, { data: data() });
    const field = await screen.findByRole('textbox', { name: 'Nome nell’elenco' });
    await userEvent.clear(field);
    await userEvent.tab();
    expect(bridge.calls.some((c) => c.method === 'serverRename')).toBe(false);
    expect(field).toHaveValue('Libreria Rossi');
  });

  it('puts the danger zone at the bottom, with both commands for an installed server', async () => {
    renderRoutes(routes, at, { data: data() });
    const zone = (await screen.findByRole('heading', { name: 'Zona pericolosa' })).closest('section')!;
    expect(within(zone).getByRole('button', { name: 'Togli da Bookeeper Admin' })).toBeInTheDocument();
    expect(within(zone).getByRole('button', { name: 'Disinstalla Bookeeper' })).toBeInTheDocument();
  });

  it('asks for a red confirmation to uninstall, with «Cancella anche la libreria» unchecked', async () => {
    const { bridge } = renderRoutes(routes, at, { data: data() });
    await userEvent.click(await screen.findByRole('button', { name: 'Disinstalla Bookeeper' }));
    const dialog = await screen.findByRole('dialog');
    expect(dialog.className).toMatch(/danger/);
    expect(within(dialog).getByRole('heading', { name: 'Disinstallare Bookeeper dalla VPS?' })).toBeInTheDocument();
    expect(within(dialog).getByText(/La libreria resta in \/opt\/bookeeper\/data/)).toBeInTheDocument();
    expect(within(dialog).getByRole('checkbox', { name: /Cancella anche la libreria/ })).not.toBeChecked();
    expect(within(dialog).getByText(/account delle 4 persone/)).toBeInTheDocument();
    expect(bridge.calls.some((c) => c.method === 'serverUninstall')).toBe(false);

    await userEvent.click(within(dialog).getByRole('button', { name: 'Disinstalla' }));
    await waitFor(() => expect(bridge.calls.find((c) => c.method === 'serverUninstall')?.args).toEqual([ROSSI_ID, false]));
    expect(await screen.findByTestId('where')).toHaveTextContent('/');
  });

  it('deletes the library too only when the box is ticked', async () => {
    const { bridge } = renderRoutes(routes, at, { data: data() });
    await userEvent.click(await screen.findByRole('button', { name: 'Disinstalla Bookeeper' }));
    const dialog = await screen.findByRole('dialog');
    await userEvent.click(within(dialog).getByRole('checkbox', { name: /Cancella anche la libreria/ }));
    await userEvent.click(within(dialog).getByRole('button', { name: 'Disinstalla' }));
    await waitFor(() => expect(bridge.calls.find((c) => c.method === 'serverUninstall')?.args).toEqual([ROSSI_ID, true]));
  });

  it('keeps the server and says why when the uninstall fails', async () => {
    renderRoutes(routes, at, {
      data: {
        ...data(),
        scripts: { serverUninstall: { events: [], outcome: { ok: false, error: 'command_failed', step: 'remove', rolledBack: false, detail: null } } },
      },
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Disinstalla Bookeeper' }));
    const dialog = await screen.findByRole('dialog');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Disinstalla' }));
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('Un comando sulla VPS è fallito');
    expect(screen.queryByTestId('where')).not.toBeInTheDocument();
  });

  it('opens the uninstall confirmation for `?confirm=uninstall`', async () => {
    renderRoutes(routes, uninstallScenario.route, { data: uninstallScenario.data });
    expect(await screen.findByRole('heading', { name: 'Disinstallare Bookeeper dalla VPS?' })).toBeInTheDocument();
  });

  it('the_uninstall_dialog_focuses_cancel', async () => {
    renderRoutes(routes, uninstallScenario.route, { data: uninstallScenario.data });
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByRole('button', { name: 'Annulla' })).toHaveFocus();
  });

  it('forgets the server with «Togli da Bookeeper Admin», after a red confirmation, and goes to the list', async () => {
    const { bridge } = renderRoutes(routes, at, { data: data() });
    await userEvent.click(await screen.findByRole('button', { name: 'Togli da Bookeeper Admin' }));
    const dialog = await screen.findByRole('dialog');
    expect(dialog.className).toMatch(/danger/);
    expect(within(dialog).getByText(/Il server resta acceso/)).toBeInTheDocument();
    expect(bridge.calls.some((c) => c.method === 'serverForget')).toBe(false);
    await userEvent.click(within(dialog).getByRole('button', { name: 'Togli' }));
    await waitFor(() => expect(bridge.calls.find((c) => c.method === 'serverForget')?.args).toEqual([ROSSI_ID]));
    expect(await screen.findByTestId('where')).toHaveTextContent('/');
  });

  it('gives a connected server only «Togli da Bookeeper Admin»', async () => {
    renderRoutes(routes, at, { data: { servers: [rossiServer({ origin: 'adopted' })] } });
    expect(await screen.findByRole('button', { name: 'Togli da Bookeeper Admin' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Disinstalla Bookeeper' })).not.toBeInTheDocument();
  });
});
