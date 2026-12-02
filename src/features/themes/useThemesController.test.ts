// @vitest-environment jsdom

import { act, cleanup, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
    clearCommunityThemeOverrideCss: vi.fn(),
    deleteInstalledCommunityTheme: vi.fn(),
    confirm: vi.fn(),
    setThemeModePreference: vi.fn(),
    updateInstalledCommunityTheme: vi.fn(),
    runtimeOverrides: {} as Record<string, unknown>
}));

vi.mock('@/services/preferencesService', () => ({
    setThemeColorPreference: vi.fn(),
    setThemeModePreference: mocks.setThemeModePreference
}));

vi.mock('@/services/communityThemeService', () => ({
    clearCommunityThemeOverrideCss: mocks.clearCommunityThemeOverrideCss,
    deleteInstalledCommunityTheme: mocks.deleteInstalledCommunityTheme,
    disableCommunityThemeOverrideCss: vi.fn(),
    disableInstalledCommunityTheme: vi.fn(),
    enableInstalledCommunityTheme: vi.fn(),
    getCommunityThemeOverrideCssSnapshot: () => 'body { color: red; }',
    installCommunityTheme: vi.fn(),
    loadCatalog: () => Promise.resolve(),
    loadCommunityThemeStats: () => Promise.resolve({}),
    loadLocalCommunityThemePreview: vi.fn(),
    reportCommunityThemeInstall: vi.fn(),
    saveCommunityThemeOverrideCss: vi.fn(),
    startLocalCommunityThemePreviewWatch: vi.fn(),
    stopLocalCommunityThemePreview: vi.fn(),
    stopLocalCommunityThemePreviewWatch: vi.fn(),
    updateInstalledCommunityTheme: mocks.updateInstalledCommunityTheme
}));

vi.mock('@/services/toastService', () => ({
    toast: { add: vi.fn() }
}));

vi.mock('./useThemesRuntimeState', () => ({
    useThemesRuntimeState: () => ({
        themeMode: 'dark',
        themeColor: 'default',
        backgroundImageEnabled: false,
        backgroundImageMode: 'off',
        backgroundImageCustomSource: null,
        catalog: [],
        enabled: false,
        installedTheme: null,
        installedThemes: [],
        updates: [],
        localPreview: null,
        localPreviewWatch: { enabled: false, folderPath: '', error: '' },
        overrideCssLength: 20,
        loading: false,
        error: '',
        ...mocks.runtimeOverrides
    })
}));

import { useModalStore } from '@/state/modalStore';

import { useThemesController } from './useThemesController';

describe('useThemesController destructive actions', () => {
    beforeEach(() => {
        mocks.clearCommunityThemeOverrideCss.mockResolvedValue(undefined);
        mocks.deleteInstalledCommunityTheme.mockResolvedValue(undefined);
        useModalStore.setState({ confirm: mocks.confirm });
    });

    afterEach(() => {
        cleanup();
        vi.clearAllMocks();
    });

    it('keeps the theme and custom CSS when confirmation is cancelled', async () => {
        mocks.confirm.mockResolvedValue({ ok: false });
        const { result } = renderHook(() => useThemesController());

        await act(async () => {
            await result.current.deleteTheme('theme-a');
            await result.current.clearOverride();
        });

        expect(mocks.confirm).toHaveBeenCalledTimes(2);
        expect(mocks.deleteInstalledCommunityTheme).not.toHaveBeenCalled();
        expect(mocks.clearCommunityThemeOverrideCss).not.toHaveBeenCalled();
        expect(result.current.overrideDraft).toBe('body { color: red; }');
    });

    it('deletes the theme and clears custom CSS after confirmation', async () => {
        mocks.confirm.mockResolvedValue({ ok: true });
        const { result } = renderHook(() => useThemesController());

        await act(async () => {
            await result.current.deleteTheme('theme-a');
            await result.current.clearOverride();
        });

        expect(mocks.deleteInstalledCommunityTheme).toHaveBeenCalledWith(
            'theme-a'
        );
        expect(mocks.clearCommunityThemeOverrideCss).toHaveBeenCalled();
        expect(result.current.overrideDraft).toBe('');
    });
});

describe('useThemesController community theme mode switch', () => {
    function installedTheme(modeSwitch: boolean) {
        return {
            themeId: 'theme-a',
            themeName: 'Theme A',
            version: '1.0.0',
            sourceUrl: '',
            sha256: '',
            installedAt: '',
            updatedAt: '',
            darkMode: true,
            accentMode: false,
            modeSwitch
        };
    }

    afterEach(() => {
        cleanup();
        vi.clearAllMocks();
        mocks.runtimeOverrides = {};
    });

    it('lets the user change light or dark mode when the active theme declares modeSwitch', async () => {
        const theme = installedTheme(true);
        mocks.runtimeOverrides = {
            enabled: true,
            installedTheme: theme,
            installedThemes: [theme]
        };
        const { result } = renderHook(() => useThemesController());

        expect(result.current.themeModeSwitchable).toBe(true);
        await act(async () => {
            await result.current.updateThemeMode('light');
        });

        expect(mocks.setThemeModePreference).toHaveBeenCalledWith('light');
    });
});

describe('useThemesController update all', () => {
    afterEach(() => {
        cleanup();
        vi.clearAllMocks();
        mocks.runtimeOverrides = {};
    });

    it('updates every theme with an available update one after another', async () => {
        const order: string[] = [];
        let releaseFirst = () => {};
        mocks.updateInstalledCommunityTheme.mockImplementation(
            (themeId: string) => {
                order.push(`start:${themeId}`);
                if (themeId === 'theme-a') {
                    return new Promise<void>((resolve) => {
                        releaseFirst = () => {
                            order.push(`end:${themeId}`);
                            resolve();
                        };
                    });
                }
                order.push(`end:${themeId}`);
                return Promise.resolve();
            }
        );
        mocks.runtimeOverrides = {
            updates: [
                {
                    themeId: 'theme-a',
                    installedVersion: '1.0.0',
                    latestVersion: '1.1.0'
                },
                {
                    themeId: 'theme-b',
                    installedVersion: '2.0.0',
                    latestVersion: '2.1.0'
                }
            ]
        };
        const { result } = renderHook(() => useThemesController());

        let pending: Promise<void> = Promise.resolve();
        act(() => {
            pending = result.current.updateAllThemes();
        });
        await act(async () => {
            await Promise.resolve();
        });
        expect(order).toEqual(['start:theme-a']);

        await act(async () => {
            releaseFirst();
            await pending;
        });

        expect(order).toEqual([
            'start:theme-a',
            'end:theme-a',
            'start:theme-b',
            'end:theme-b'
        ]);
    });
});
