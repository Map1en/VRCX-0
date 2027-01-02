// @vitest-environment jsdom

import {
    act,
    cleanup,
    fireEvent,
    render,
    screen,
    waitFor
} from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { AppToastOptions } from '@/services/toastService';

const mocks = vi.hoisted(() => ({
    toastError: vi.fn(),
    toastSuccess: vi.fn(),
    confirm: vi.fn(),
    deleteAllCache: vi.fn(),
    getCacheSize: vi.fn(),
    openDataFolder: vi.fn(),
    readConfig: vi.fn()
}));

vi.mock('react-i18next', async (importOriginal) => ({
    ...(await importOriginal<typeof import('react-i18next')>()),
    useTranslation: () => ({ t: (key: string) => key })
}));

vi.mock('@/services/toastService', () => ({
    toast: {
        add: (options: AppToastOptions) => {
            switch (options.type) {
                case 'error':
                    return mocks.toastError(options);
                case 'success':
                    return mocks.toastSuccess(options);
                default:
                    throw new Error('Unhandled toast type: ' + options.type);
            }
        }
    }
}));

vi.mock('@/platform/tauri/bindings', () => ({
    commands: {
        appOpenVrcAppDataFolder: mocks.openDataFolder,
        assetBundleDeleteAllCache: mocks.deleteAllCache,
        assetBundleGetCacheSize: mocks.getCacheSize
    }
}));

vi.mock('@/services/shellIntegrationService', () => ({
    openExternalLink: vi.fn(),
    openFolderSelectorDialog: vi.fn(),
    readVrchatConfigFileSafe: mocks.readConfig,
    vrchatCacheLocationWouldChange: vi.fn(),
    writeVrchatConfigFile: vi.fn(),
    writeVrchatConfigFileWithCacheCleanup: vi.fn()
}));

import { useModalStore } from '@/state/modalStore';
import { useRuntimeStore } from '@/state/runtimeStore';

import { VRChatConfigDialog } from './VRChatConfigDialog';

describe('VRChatConfigDialog cache cleanup', () => {
    beforeEach(() => {
        vi.clearAllMocks();
        useRuntimeStore.getState().resetRuntimeState();
        useModalStore.setState({ confirm: mocks.confirm });
        mocks.confirm.mockResolvedValue({ ok: true, reason: 'ok' });
        mocks.getCacheSize.mockResolvedValue(45 * 1024 ** 3);
        mocks.deleteAllCache.mockResolvedValue(undefined);
        mocks.openDataFolder.mockResolvedValue(true);
        mocks.readConfig.mockResolvedValue('{}');
    });

    afterEach(cleanup);

    it('refuses to delete the whole cache while VRChat is running', async () => {
        useRuntimeStore.getState().setGameState({ isGameRunning: true });
        render(<VRChatConfigDialog open onOpenChange={vi.fn()} />);
        const button = await screen.findByRole('button', {
            name: 'dialog.config_json.delete_cache'
        });
        await waitFor(() => expect(button).toHaveProperty('disabled', false));

        fireEvent.click(button);

        await waitFor(() =>
            expect(mocks.toastError).toHaveBeenCalledWith(
                expect.objectContaining({
                    title: 'dialog.config_json.close_vrchat_before_cleanup'
                })
            )
        );
        expect(mocks.confirm).not.toHaveBeenCalled();
        expect(mocks.deleteAllCache).not.toHaveBeenCalled();
    });

    it('deletes the whole cache after confirmation while VRChat is closed', async () => {
        render(<VRChatConfigDialog open onOpenChange={vi.fn()} />);
        const button = await screen.findByRole('button', {
            name: 'dialog.config_json.delete_cache'
        });
        await waitFor(() => expect(button).toHaveProperty('disabled', false));

        fireEvent.click(button);

        await waitFor(() => expect(mocks.deleteAllCache).toHaveBeenCalled());
        expect(mocks.confirm).toHaveBeenCalled();
    });

    it('explains a broken configuration until the user fixes the file', async () => {
        const detail =
            'Invalid VRChat config JSON: trailing comma at line 4 column 1';
        mocks.readConfig.mockRejectedValueOnce(new Error(detail));
        render(<VRChatConfigDialog open onOpenChange={vi.fn()} />);

        const alert = await screen.findByRole('alert');
        expect(alert.textContent).toContain(detail);
        const retry = screen.getByRole('button', {
            name: 'common.action.retry'
        });
        await waitFor(() => expect(retry).toHaveProperty('disabled', false));
        expect(
            screen.getByRole('button', { name: 'dialog.config_json.save' })
        ).toHaveProperty('disabled', true);
        expect(
            screen.queryByRole('button', {
                name: 'dialog.config_json.sweep_cache'
            })
        ).toBeNull();

        fireEvent.click(
            screen.getByRole('button', {
                name: 'dialog.config_json.open_config_folder'
            })
        );
        expect(mocks.openDataFolder).toHaveBeenCalled();

        fireEvent.click(retry);

        await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
        await waitFor(() =>
            expect(
                screen.getByRole('button', { name: 'dialog.config_json.save' })
            ).toHaveProperty('disabled', false)
        );
        expect(
            screen.getByRole('button', {
                name: 'dialog.config_json.sweep_cache'
            })
        ).toBeTruthy();
    });

    it('keeps saving disabled while a reopened dialog is still loading', async () => {
        const save = () =>
            screen.getByRole('button', { name: 'dialog.config_json.save' });
        const dialog = (open: boolean) => (
            <VRChatConfigDialog open={open} onOpenChange={vi.fn()} />
        );
        const { rerender } = render(dialog(true));
        await waitFor(() => expect(save()).toHaveProperty('disabled', false));

        let finishRefresh: (size: number) => void = () => {};
        mocks.getCacheSize
            .mockReturnValueOnce(
                new Promise<number>((resolve) => {
                    finishRefresh = resolve;
                })
            )
            .mockReturnValueOnce(new Promise<number>(() => {}));
        const refresh = screen.getByRole('button', {
            name: 'dialog.config_json.refresh'
        });
        fireEvent.click(refresh);
        rerender(dialog(false));
        rerender(dialog(true));
        await act(async () => finishRefresh(1024 ** 3));

        expect(mocks.readConfig).toHaveBeenCalledTimes(2);
        expect(save()).toHaveProperty('disabled', true);
    });
});
