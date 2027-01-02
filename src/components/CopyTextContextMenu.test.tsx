// @vitest-environment jsdom

import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({ copy: vi.fn() }));

vi.mock('react-i18next', async (importOriginal) => ({
    ...(await importOriginal<typeof import('react-i18next')>()),
    useTranslation: () => ({ t: (key: string) => key })
}));

vi.mock('@/services/clipboardService', () => ({
    copyTextToClipboard: mocks.copy
}));

import { CopyTextContextMenu } from './CopyTextContextMenu';

async function copyFromMenu() {
    fireEvent.contextMenu(screen.getByText('Full bio text'));
    fireEvent.click(
        await screen.findByRole('menuitem', { name: 'common.actions.copy' })
    );
    return mocks.copy.mock.calls.at(-1)?.[0];
}

function select(element: Element, start: number, end: number) {
    const range = document.createRange();
    const node = element.firstChild as Text;
    range.setStart(node, start);
    range.setEnd(node, end);
    const selection = window.getSelection();
    selection?.removeAllRanges();
    selection?.addRange(range);
}

describe('CopyTextContextMenu', () => {
    beforeEach(() => {
        mocks.copy.mockReset();
        window.getSelection()?.removeAllRanges();
        render(
            <>
                <p>Somewhere else</p>
                <CopyTextContextMenu text="Full bio text">
                    <p>Full bio text</p>
                </CopyTextContextMenu>
            </>
        );
    });
    afterEach(cleanup);

    it('copies the whole text when nothing is selected', async () => {
        expect(await copyFromMenu()).toBe('Full bio text');
    });

    it('copies only the selected part', async () => {
        select(screen.getByText('Full bio text'), 5, 8);
        expect(await copyFromMenu()).toBe('bio');
    });

    it('ignores a selection outside of the text', async () => {
        select(screen.getByText('Somewhere else'), 0, 9);
        expect(await copyFromMenu()).toBe('Full bio text');
    });

    it('leaves out text selected before the start of the text', async () => {
        const range = document.createRange();
        range.setStart(screen.getByText('Somewhere else').firstChild!, 0);
        range.setEnd(screen.getByText('Full bio text').firstChild!, 4);
        window.getSelection()?.addRange(range);

        expect(await copyFromMenu()).toBe('Full bio text');
    });
});
