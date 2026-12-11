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
            directories={[{ path, online: true, overlapsPrimary: false }]}
            scanRunning
            onChange={onChange}
        />
    );

    fireEvent.click(screen.getByRole('button', { name: copy.title }));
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
