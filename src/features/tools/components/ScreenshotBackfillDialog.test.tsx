// @vitest-environment jsdom

import { act, cleanup, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { handleScreenshotBackfillProgressEvent } from '@/services/screenshotBackfillService';

import { ScreenshotBackfillDialog } from './ScreenshotBackfillDialog';

const commands = vi.hoisted(() => ({
    appGetScreenshotFolderTree: vi.fn(),
    appScreenshotBackfillAccounts: vi.fn(),
    appPickScreenshotBackfillFolder: vi.fn(),
    appPreviewScreenshotBackfill: vi.fn(),
    appRunScreenshotBackfill: vi.fn(),
    appCancelScreenshotBackfill: vi.fn()
}));
vi.mock('@/platform/tauri/bindings', () => ({ commands }));
vi.mock('react-i18next', () => ({
    useTranslation: () => ({
        t: (key: string, options?: Record<string, unknown>) => {
            const name = key.split('.').at(-1);
            return options?.count === undefined
                ? name
                : `${name} ${String(options.count)}`;
        }
    })
}));
const folder = (path: string, parentPath: string | null) => ({
    path,
    name: path.split('/').at(-1) ?? path,
    imageCount: 1,
    totalImageCount: 1,
    parentPath,
    latestModifiedAt: null
});
const tree = {
    rootPath: '/photos',
    folders: [folder('/photos/sub', '/photos')]
};
const report = {
    id: 4,
    directory: '/photos/sub',
    eligible: 3,
    skipped: 2,
    noHistory: 2,
    missingTime: 0,
    hasPlayers: 0,
    unknownAuthor: 0,
    unsupported: 0,
    damaged: 0,
    written: 0,
    failed: 0,
    remaining: 0
};

afterEach(() => {
    cleanup();
    vi.clearAllMocks();
});

async function choose(
    user: ReturnType<typeof userEvent.setup>,
    name: string,
    option: string | RegExp
) {
    await user.click(await screen.findByRole('combobox', { name }));
    await user.click(await screen.findByRole('option', { name: option }));
}

describe('screenshot backfill', () => {
    it('walks from setup through review and a stopped write to the result', async () => {
        commands.appScreenshotBackfillAccounts.mockResolvedValue({
            usr_a: 'Alice',
            usr_b: 'Bob'
        });
        commands.appPreviewScreenshotBackfill.mockResolvedValue(report);
        let finish!: (value: unknown) => void;
        commands.appRunScreenshotBackfill.mockReturnValue(
            new Promise((resolve) => {
                finish = resolve;
            })
        );
        commands.appCancelScreenshotBackfill.mockResolvedValue(null);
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
        expect(screen.getByText('check').closest('button')?.disabled).toBe(
            true
        );
        await choose(user, 'account', /Bob/);
        expect(screen.getByText('/photos')).toBeTruthy();
        expect(screen.queryByText('cloud')).toBeNull();
        await user.click(screen.getByRole('combobox', { name: 'folder' }));
        expect(
            (await screen.findAllByRole('option')).map(
                (option) => option.textContent
            )
        ).toEqual(['main', 'archive · external']);
        await user.click(
            screen.getByRole('option', { name: 'archive · external' })
        );
        expect(screen.getByText('/archive')).toBeTruthy();
        expect(screen.getByText('cloud')).toBeTruthy();
        await user.click(screen.getByRole('switch'));
        await user.click(screen.getByText('check'));

        await screen.findByText('review_ready 3');
        expect(commands.appPreviewScreenshotBackfill).toHaveBeenCalledWith(
            '/archive',
            false,
            'usr_b'
        );
        expect(screen.getByText('review_checked 5')).toBeTruthy();
        expect(screen.getByText('noHistory')).toBeTruthy();
        expect(screen.queryByText('missingTime')).toBeNull();
        expect(screen.getByText('historyHint')).toBeTruthy();
        expect(screen.getByText('privacy')).toBeTruthy();
        expect(commands.appRunScreenshotBackfill).not.toHaveBeenCalled();

        await user.click(screen.getByText('write 3'));
        await screen.findByText('writing_title');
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
        expect(screen.getByText('1 / 3')).toBeTruthy();
        await user.click(screen.getByText('stop'));
        expect(commands.appCancelScreenshotBackfill).toHaveBeenCalledWith(4);
        expect(screen.getByText('cancelling')).toBeTruthy();

        await act(async () => {
            finish({ ...report, written: 1, remaining: 2 });
        });
        await screen.findByText('done_title 1');
        expect(screen.getByText('remaining')).toBeTruthy();
        expect(screen.queryByText('failed')).toBeNull();
    });

    it('uses the only account and browses for a folder before checking', async () => {
        commands.appScreenshotBackfillAccounts.mockResolvedValue({
            usr_a: 'Alice'
        });
        commands.appGetScreenshotFolderTree.mockResolvedValue(tree);
        commands.appPickScreenshotBackfillFolder.mockResolvedValue(
            '/elsewhere'
        );
        let previewed!: (value: unknown) => void;
        commands.appPreviewScreenshotBackfill.mockReturnValue(
            new Promise((resolve) => {
                previewed = resolve;
            })
        );
        const user = userEvent.setup();
        render(<ScreenshotBackfillDialog />);
        await user.click(screen.getByText('title'));
        await screen.findByText('author_single');
        await user.click(screen.getByText('browse'));
        await screen.findByText('/elsewhere');
        expect(
            screen.getByRole('combobox', { name: 'folder' }).textContent
        ).toContain('elsewhere');
        expect(screen.getByText('cloud')).toBeTruthy();
        expect(commands.appPreviewScreenshotBackfill).not.toHaveBeenCalled();

        await user.click(screen.getByText('check'));
        await screen.findByText('checking');
        act(() => {
            handleScreenshotBackfillProgressEvent({
                id: 11,
                processed: 50,
                total: 200
            });
        });
        expect(screen.getByText('50 / 200')).toBeTruthy();
        await act(async () => {
            previewed({ ...report, eligible: 0 });
        });
        await screen.findByText('review_none');
        expect(commands.appPreviewScreenshotBackfill).toHaveBeenCalledWith(
            '/elsewhere',
            true,
            'usr_a'
        );
        expect(screen.queryByText('privacy')).toBeNull();
        expect(screen.queryByText(/^write/)).toBeNull();
    });
});
