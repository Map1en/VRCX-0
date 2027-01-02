// @vitest-environment jsdom

import { act, cleanup, renderHook, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { usePreferencesStore } from '@/state/preferencesStore';
import { useRuntimeStore } from '@/state/runtimeStore';

const mocks = vi.hoisted(() => ({
    getTranslationConfig: vi.fn(),
    translationCacheKey: vi.fn(),
    readTranslation: vi.fn(),
    setTranslationShowOriginal: vi.fn(),
    writeTranslation: vi.fn(),
    translateTextDetailed: vi.fn()
}));

vi.mock('@/repositories/translationCache', () => ({
    translationCacheKey: mocks.translationCacheKey,
    readTranslation: mocks.readTranslation,
    setTranslationShowOriginal: mocks.setTranslationShowOriginal,
    writeTranslation: mocks.writeTranslation
}));

vi.mock('@/services/translationService', () => ({
    getTranslationConfig: mocks.getTranslationConfig,
    translateTextDetailed: mocks.translateTextDetailed
}));

import { useTextTranslation } from './useTextTranslation';

afterEach(cleanup);

describe('useTextTranslation', () => {
    beforeEach(() => {
        vi.clearAllMocks();
        mocks.getTranslationConfig.mockResolvedValue({
            enabled: true,
            bioLanguage: 'ja',
            type: 'google',
            key: 'key',
            endpointId: '',
            endpoint: '',
            model: '',
            prompt: ''
        });
    });

    it('goes from idle to loading to translated on translate()', async () => {
        mocks.translateTextDetailed.mockResolvedValue({
            text: 'こんにちは',
            detectedSourceLang: 'en'
        });

        const { result } = renderHook(() =>
            useTextTranslation({ source: 'Hello', entityId: 'user-1' })
        );

        expect(result.current.status).toBe('idle');
        expect(result.current.mode).toBe('original');
        expect(result.current.canTranslate).toBe(true);

        await act(async () => {
            await result.current.translate();
        });

        expect(result.current.status).toBe('translated');
        expect(result.current.mode).toBe('translation');
        expect(result.current.isTranslated).toBe(true);
        expect(result.current.visibleText).toBe('こんにちは');
        expect(result.current.detectedLang).toBe('en');
        expect(mocks.translateTextDetailed).toHaveBeenCalledTimes(1);
    });

    it('reuses the cached translation and does not refetch on toggle', async () => {
        mocks.translateTextDetailed.mockResolvedValue({
            text: 'こんにちは',
            detectedSourceLang: 'en'
        });

        const { result } = renderHook(() =>
            useTextTranslation({ source: 'Hello', entityId: 'user-1' })
        );

        await act(async () => {
            await result.current.translate();
        });
        expect(mocks.translateTextDetailed).toHaveBeenCalledTimes(1);

        act(() => {
            result.current.showOriginal();
        });
        expect(result.current.mode).toBe('original');
        expect(result.current.visibleText).toBe('Hello');

        act(() => {
            result.current.showTranslation();
        });
        expect(result.current.mode).toBe('translation');
        expect(result.current.visibleText).toBe('こんにちは');
        expect(mocks.translateTextDetailed).toHaveBeenCalledTimes(1);

        await act(async () => {
            await result.current.translate();
        });
        expect(mocks.translateTextDetailed).toHaveBeenCalledTimes(1);
    });

    it('classifies network errors', async () => {
        mocks.translateTextDetailed.mockRejectedValue(
            new Error('Failed to fetch')
        );

        const { result } = renderHook(() =>
            useTextTranslation({ source: 'Hello', entityId: 'user-1' })
        );

        await act(async () => {
            await result.current.translate();
        });

        expect(result.current.status).toBe('error');
        expect(result.current.errorKind).toBe('network');
    });

    it('classifies generic errors', async () => {
        mocks.translateTextDetailed.mockRejectedValue(
            new Error('Translation API error: 500')
        );

        const { result } = renderHook(() =>
            useTextTranslation({ source: 'Hello', entityId: 'user-1' })
        );

        await act(async () => {
            await result.current.translate();
        });

        expect(result.current.status).toBe('error');
        expect(result.current.errorKind).toBe('generic');
    });

    it('classifies unsupported/disabled errors', async () => {
        mocks.translateTextDetailed.mockRejectedValue(
            new Error('Translation API disabled.')
        );

        const { result } = renderHook(() =>
            useTextTranslation({ source: 'Hello', entityId: 'user-1' })
        );

        await act(async () => {
            await result.current.translate();
        });

        expect(result.current.status).toBe('error');
        expect(result.current.errorKind).toBe('unsupported');
    });

    it('disables translation for empty or too-short source text', async () => {
        const { result: emptyResult } = renderHook(() =>
            useTextTranslation({ source: '', entityId: 'user-1' })
        );
        expect(emptyResult.current.canTranslate).toBe(false);

        const { result: shortResult } = renderHook(() =>
            useTextTranslation({ source: 'a', entityId: 'user-1' })
        );
        expect(shortResult.current.canTranslate).toBe(false);

        const { result: symbolsResult } = renderHook(() =>
            useTextTranslation({ source: '!!', entityId: 'user-1' })
        );
        expect(symbolsResult.current.canTranslate).toBe(false);

        const { result: validResult } = renderHook(() =>
            useTextTranslation({ source: 'Hi', entityId: 'user-1' })
        );
        expect(validResult.current.canTranslate).toBe(true);
    });

    it('resets translation state when the source or entity changes', async () => {
        mocks.translateTextDetailed.mockResolvedValue({
            text: 'こんにちは',
            detectedSourceLang: 'en'
        });

        const { result, rerender } = renderHook(
            (props: { source: string; entityId: string }) =>
                useTextTranslation(props),
            { initialProps: { source: 'Hello', entityId: 'user-1' } }
        );

        await act(async () => {
            await result.current.translate();
        });
        expect(result.current.isTranslated).toBe(true);

        rerender({ source: 'Bonjour', entityId: 'user-1' });
        expect(result.current.mode).toBe('original');
        expect(result.current.status).toBe('idle');
        expect(result.current.isTranslated).toBe(false);
        expect(result.current.visibleText).toBe('Bonjour');
    });
});

describe('saved descriptions', () => {
    const initialPrefs = usePreferencesStore.getState();
    const initialRuntime = useRuntimeStore.getState();
    const bio = {
        source: 'Hello',
        entityId: 'usr_other',
        scope: 'friend'
    } as const;
    const entry = { text: '你好', detectedSourceLang: 'en' };

    beforeEach(() => {
        vi.clearAllMocks();
        useRuntimeStore
            .getState()
            .setAuthBootstrap({ currentUserId: 'usr_me' });
        usePreferencesStore.setState({
            translationAPI: true,
            bioLanguage: 'zh-CN'
        });
        mocks.translationCacheKey.mockResolvedValue({
            key: 'user',
            stamp: 'version'
        });
        mocks.readTranslation.mockResolvedValue(null);
        mocks.setTranslationShowOriginal.mockResolvedValue(undefined);
        mocks.writeTranslation.mockResolvedValue(undefined);
        mocks.translateTextDetailed.mockResolvedValue(entry);
    });

    afterEach(() => {
        usePreferencesStore.setState(initialPrefs);
        useRuntimeStore.setState(initialRuntime);
    });

    it('saves a friend on demand and restores it without another translation', async () => {
        const first = renderHook(() => useTextTranslation(bio));
        await act(() => first.result.current.translate());
        expect(mocks.writeTranslation).toHaveBeenCalledWith(
            expect.anything(),
            entry
        );
        first.unmount();
        mocks.readTranslation.mockResolvedValue(entry);
        const { result } = renderHook(() => useTextTranslation(bio));
        await waitFor(() =>
            expect(result.current.visibleText).toBe(entry.text)
        );
        expect(result.current.targetLang).toBe('zh-CN');
        act(() => result.current.showOriginal());
        expect(result.current.visibleText).toBe(bio.source);
        await waitFor(() =>
            expect(mocks.setTranslationShowOriginal).toHaveBeenCalledWith(
                { key: 'user', stamp: 'version' },
                true
            )
        );
    });

    it.each(['friend', 'nonFriend', 'world'] as const)(
        'restores the original for %s and reuses the translation when selected again',
        async (scope) => {
            usePreferencesStore.setState({
                translationPersistNonFriends: true,
                translationPersistWorlds: true
            });
            mocks.readTranslation.mockResolvedValue({
                ...entry,
                showOriginal: true
            });
            const { result } = renderHook(() =>
                useTextTranslation({ ...bio, scope })
            );
            await waitFor(() =>
                expect(result.current.status).toBe('translated')
            );
            expect(result.current.visibleText).toBe(bio.source);
            expect(result.current.isTranslated).toBe(false);
            await act(() => result.current.translate());
            expect(result.current.visibleText).toBe(entry.text);
            expect(mocks.translateTextDetailed).not.toHaveBeenCalled();
            expect(mocks.writeTranslation).not.toHaveBeenCalled();
            expect(mocks.setTranslationShowOriginal).toHaveBeenCalledWith(
                { key: 'user', stamp: 'version' },
                false
            );
        }
    );

    it('remembers the last choice if the first write finishes after closing the dialog', async () => {
        const pending = Promise.withResolvers<void>();
        mocks.writeTranslation.mockReturnValueOnce(pending.promise);
        const { result, unmount } = renderHook(() => useTextTranslation(bio));
        act(() => {
            void result.current.translate();
        });
        await waitFor(() =>
            expect(result.current.visibleText).toBe(entry.text)
        );
        act(() => result.current.showOriginal());
        await act(() => result.current.translate());
        act(() => result.current.showOriginal());
        unmount();
        expect(mocks.setTranslationShowOriginal).not.toHaveBeenCalled();
        pending.resolve();
        await waitFor(() =>
            expect(
                mocks.setTranslationShowOriginal.mock.calls.map(
                    ([, original]) => original
                )
            ).toEqual([true, false, true])
        );
    });

    it.each(['nonFriend', 'world'] as const)(
        'only persists %s after opting in',
        async (scope) => {
            const { result } = renderHook(() =>
                useTextTranslation({ ...bio, scope })
            );
            await act(() => result.current.translate());
            expect(result.current.visibleText).toBe(entry.text);
            expect(mocks.readTranslation).not.toHaveBeenCalled();
            expect(mocks.writeTranslation).not.toHaveBeenCalled();
            act(() =>
                usePreferencesStore.setState(
                    scope === 'world'
                        ? { translationPersistWorlds: true }
                        : { translationPersistNonFriends: true }
                )
            );
            await act(() => result.current.translate());
            expect(mocks.writeTranslation).toHaveBeenCalledTimes(1);
        }
    );

    it('honors both parent switches and the friend preference', async () => {
        usePreferencesStore.setState({ translationAPI: false });
        const { result } = renderHook(() => useTextTranslation(bio));
        expect(result.current.canTranslate).toBe(false);
        act(() =>
            usePreferencesStore.setState({
                translationAPI: true,
                translationPersistence: false
            })
        );
        await act(() => result.current.translate());
        act(() =>
            usePreferencesStore.setState({
                translationPersistence: true,
                translationPersistFriends: false
            })
        );
        await act(() => result.current.translate());
        expect(mocks.translationCacheKey).not.toHaveBeenCalled();
        expect(result.current.visibleText).toBe(entry.text);
    });

    it('ignores a late lookup after changing the description or language', async () => {
        const late = Promise.withResolvers<typeof entry>();
        mocks.readTranslation.mockReturnValueOnce(late.promise);
        const { result, rerender } = renderHook(
            (source: string) => useTextTranslation({ ...bio, source }),
            { initialProps: String(bio.source) }
        );
        await waitFor(() =>
            expect(mocks.readTranslation).toHaveBeenCalledOnce()
        );
        rerender('New description');
        act(() => usePreferencesStore.setState({ bioLanguage: 'de' }));
        await act(async () => {
            late.resolve(entry);
        });
        expect(result.current.visibleText).toBe('New description');
        expect(result.current.targetLang).toBe('de');
        const versions = mocks.translationCacheKey.mock.calls.map(
            ([, version]) => version
        );
        expect(new Set(versions).size).toBe(3);
        expect(mocks.translateTextDetailed).not.toHaveBeenCalled();
    });
});
