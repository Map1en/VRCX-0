// @vitest-environment jsdom

import {
    act,
    cleanup,
    fireEvent,
    render,
    screen,
    waitFor
} from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { handleScreenshotBackfillProgressEvent } from '@/services/screenshotBackfillService';

import { ScreenshotBackfillDialog } from './ScreenshotBackfillDialog';

async function choose(
    user: ReturnType<typeof userEvent.setup>,
    name: string,
    option: string | RegExp
) {
    await user.click(await screen.findByRole('combobox', { name }));
    await user.click(await screen.findByRole('option', { name: option }));
}

const commands = vi.hoisted(() => ({
    appGetScreenshotFolderTree: vi.fn(),
    appScreenshotBackfillAccounts: vi.fn(),
    appPreviewScreenshotBackfill: vi.fn(),
    appRunScreenshotBackfill: vi.fn(),
    appCancelScreenshotBackfill: vi.fn()
}));
vi.mock('@/platform/tauri/bindings', () => ({ commands }));
vi.mock('react-i18next', () => ({
    useTranslation: () => ({ t: (key: string) => key.split('.').at(-1) })
}));
const tree = {
    rootPath: '/photos',
    folders: [
        {
            path: '/photos/sub',
            name: 'sub',
            imageCount: 1,
            totalImageCount: 1,
            parentPath: '/photos',
            latestModifiedAt: null
        },
        {
            path: '/archive',
            name: 'archive',
            imageCount: 1,
            totalImageCount: 1,
            parentPath: null,
            latestModifiedAt: null
        }
    ]
};

afterEach(() => {
    cleanup();
    vi.clearAllMocks();
});

describe('screenshot backfill', () => {
    it('requires an explicit account and confirmation, then cancels the running batch', async () => {
        commands.appScreenshotBackfillAccounts.mockResolvedValue({
            usr_a: 'Alice',
            usr_b: 'Bob'
        });
        commands.appPreviewScreenshotBackfill.mockResolvedValue({
            id: 4,
            directory: '/photos/sub',
            eligible: 3,
            noHistory: 2
        });
        let finish!: (value: unknown) => void;
        commands.appRunScreenshotBackfill.mockReturnValue(
            new Promise((resolve) => {
                finish = resolve;
            })
        );
        const user = userEvent.setup();
        render(
            <ScreenshotBackfillDialog
                tree={tree}
                externalDirectories={[
                    { path: '/archive', online: true, overlapsPrimary: false }
                ]}
            />
        );
        await user.click(screen.getByText('title'));
        await screen.findByRole('combobox', { name: 'account' });
        expect(
            (screen.getByText('preview') as HTMLButtonElement).disabled
        ).toBe(true);
        await choose(user, 'account', /Bob/);
        await user.click(screen.getByRole('combobox', { name: 'folder' }));
        expect(
            await screen.findByRole('option', { name: 'external · /archive' })
        ).toBeTruthy();
        await user.click(screen.getByRole('option', { name: '/photos/sub' }));
        expect(screen.getByText('cloud')).toBeTruthy();
        fireEvent.click(screen.getByText('preview'));
        await screen.findByText('historyHint');
        expect(commands.appPreviewScreenshotBackfill).toHaveBeenCalledWith(
            '/photos/sub',
            'usr_b'
        );
        expect(commands.appRunScreenshotBackfill).not.toHaveBeenCalled();
        expect(screen.getByText('privacy')).toBeTruthy();
        fireEvent.click(screen.getByText('write'));
        await screen.findByText('writing');
        act(() => {
            handleScreenshotBackfillProgressEvent({
                id: 9,
                processed: 2,
                total: 3
            });
            handleScreenshotBackfillProgressEvent({
                id: 4,
                processed: 1,
                total: 3
            });
        });
        expect(screen.getByRole('status').textContent).toBe('writing 1 / 3');
        fireEvent.click(screen.getByText('cancel'));
        expect(commands.appCancelScreenshotBackfill).toHaveBeenCalledWith(4);
        finish({ id: 4, written: 1, failed: 0, skipped: 4, remaining: 2 });
        await screen.findByText('remaining');
        expect(screen.getByText('2')).toBeTruthy();
    });
    it('uses the only account and requests a one-time native folder selection', async () => {
        commands.appScreenshotBackfillAccounts.mockResolvedValue({
            usr_a: 'Alice'
        });
        commands.appPreviewScreenshotBackfill.mockResolvedValue(null);
        commands.appGetScreenshotFolderTree.mockResolvedValue(tree);
        const user = userEvent.setup();
        render(<ScreenshotBackfillDialog />);
        await user.click(screen.getByText('title'));
        await screen.findByText('Alice');
        expect(screen.getByText('author')).toBeTruthy();
        await choose(user, 'folder', 'custom');
        await user.click(screen.getByText('preview'));
        await waitFor(() =>
            expect(commands.appPreviewScreenshotBackfill).toHaveBeenCalledWith(
                null,
                'usr_a'
            )
        );
        expect(commands.appRunScreenshotBackfill).not.toHaveBeenCalled();
    });
});
