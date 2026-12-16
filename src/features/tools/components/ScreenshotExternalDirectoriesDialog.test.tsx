// @vitest-environment jsdom

import {
    cleanup,
    fireEvent,
    render,
    screen,
    waitFor
} from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';

import en from '@/localization/en.json';
import { commands } from '@/platform/tauri/bindings';

import { ScreenshotExternalDirectoriesDialog } from './ScreenshotExternalDirectoriesDialog';

const copy = en.dialog.screenshot_metadata.external_directories;

vi.mock('react-i18next', () => ({
    useTranslation: () => ({
        t: (key: string, options?: { path: string }) => {
            const suffix = key.split('.').at(-1) as keyof typeof copy;
            return (copy[suffix] ?? key).replace(
                '{{path}}',
                options?.path ?? ''
            );
        }
    })
}));

vi.mock('@/platform/tauri/bindings', () => ({
    commands: { appRemoveScreenshotExternalDirectory: vi.fn() }
}));

afterEach(cleanup);

it('allows removing a folder during a scan and explains on-demand downloads', async () => {
    const path = '/photos/archive';
    const onChange = vi.fn(async () => {});
    vi.mocked(commands.appRemoveScreenshotExternalDirectory).mockResolvedValue(
        'updated'
    );
    render(
        <ScreenshotExternalDirectoriesDialog
            open
            onClose={vi.fn()}
            directories={[{ path, online: true, overlapsPrimary: false }]}
            scanRunning
            onChange={onChange}
        />
    );

    expect(
        screen.getByRole('dialog', {
            name: copy.title,
            description: copy.on_demand_hint
        })
    ).toBeTruthy();
    expect(
        screen.getByRole<HTMLButtonElement>('button', { name: copy.add })
            .disabled
    ).toBe(true);
    fireEvent.click(
        screen.getByRole('button', {
            name: copy.remove_directory.replace('{{path}}', path)
        })
    );
    expect(commands.appRemoveScreenshotExternalDirectory).toHaveBeenCalledWith(
        path
    );
    await waitFor(() => expect(onChange).toHaveBeenCalledOnce());
});

it('clears an earlier error when the dialog opens again', async () => {
    const path = '/photos/archive';
    vi.mocked(commands.appRemoveScreenshotExternalDirectory).mockRejectedValue(
        new Error('boom')
    );
    const dialog = (open: boolean) => (
        <ScreenshotExternalDirectoriesDialog
            open={open}
            onClose={vi.fn()}
            directories={[{ path, online: true, overlapsPrimary: false }]}
            scanRunning={false}
            onChange={vi.fn(async () => {})}
        />
    );
    const { rerender } = render(dialog(true));
    fireEvent.click(
        screen.getByRole('button', {
            name: copy.remove_directory.replace('{{path}}', path)
        })
    );
    await screen.findByText(copy.failed);
    rerender(dialog(false));
    rerender(dialog(true));
    expect(screen.queryByText(copy.failed)).toBeNull();
});
