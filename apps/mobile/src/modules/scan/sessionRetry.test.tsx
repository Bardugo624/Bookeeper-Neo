import { act, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { t } from '@bookeeper/i18n';
import type { FakePlatform } from '../../platform/testing';
import { CODES, owned, shelfPlatform, world } from './shelfKit';
import { renderScan } from './testkit';

const read = (platform: FakePlatform, text: string) => act(() => platform.scanner.emit({ text, format: 'ean_13' }));

describe('retry after a shelf label', () => {
  it('retry_button_stays_after_a_row_label', async () => {
    const user = userEvent.setup();
    const w = world();
    owned(w, 1);
    w.failNext = [{ status: 500, code: 'boom' }];
    const { platform } = shelfPlatform(w);
    renderScan(platform, '/scan/shelf');
    await user.click(await screen.findByRole('button', { name: /Libreria/ }));
    await user.click(await screen.findByRole('button', { name: /Ripiano 1/ }));
    await screen.findByText(t('it', 'mscan.shelf.session.hint'));

    read(platform, CODES[0]!);
    await screen.findByText(`Non è andata a buon fine per l'ISBN ${CODES[0]}.`);
    read(platform, 'SH:1.2');
    expect(await screen.findByText("È l'etichetta di un ripiano: finisci prima questo.")).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Riprova' }));
    expect(await screen.findByText('Libro 1 · posto 1')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Riprova' })).toBeNull();
  });
});
