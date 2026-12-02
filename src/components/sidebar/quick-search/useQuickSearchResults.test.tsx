// @vitest-environment jsdom

import { act, cleanup, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { QuickSearchState } from '../quickSearch';

const mocks = vi.hoisted(() => ({
    loadQuickSearchResults: vi.fn()
}));

vi.mock('@/state/runtimeStore', () => ({
    useRuntimeStore: (
        selector: (state: {
            groupInstances: {
                endpoint: string;
                instances: unknown[];
                userId: string;
            };
        }) => unknown
    ) =>
        selector({
            groupInstances: {
                endpoint: '',
                instances: [],
                userId: ''
            }
        })
}));

vi.mock('../quickSearch', async (importOriginal) => {
    const actual = await importOriginal<typeof import('../quickSearch')>();
    return {
        ...actual,
        loadQuickSearchResults: mocks.loadQuickSearchResults
    };
});

import { createEmptyQuickSearchState } from '../quickSearch';
import { useQuickSearchResults } from './useQuickSearchResults';

function avatar(id: string, name: string) {
    return {
        id,
        type: 'avatar' as const,
        source: 'own',
        name,
        subtitle: '',
        imageUrl: '',
        seedData: null,
        memo: '',
        note: '',
        matchedField: 'name' as const,
        userColour: ''
    };
}

function friend(id: string, name: string) {
    return { ...avatar(id, name), type: 'friend' as const, source: 'friends' };
}

function renderAlphaSearch() {
    return renderHook(() =>
        useQuickSearchResults({
            currentUserId: 'usr_current',
            currentEndpoint: 'https://example.test',
            normalizedQuery: 'alpha',
            open: true
        })
    );
}

function mockLocalAndRemote(
    local: Promise<QuickSearchState>,
    remote: Promise<QuickSearchState>
) {
    mocks.loadQuickSearchResults.mockImplementation(
        (_query: string, includeRemote: boolean) =>
            includeRemote ? remote : local
    );
}

function deferredResults() {
    let resolve!: (state: QuickSearchState) => void;
    const promise = new Promise<QuickSearchState>((nextResolve) => {
        resolve = nextResolve;
    });
    return { promise, resolve };
}

describe('useQuickSearchResults', () => {
    beforeEach(() => {
        vi.useFakeTimers();
        mocks.loadQuickSearchResults.mockReset();
    });

    afterEach(() => {
        cleanup();
        vi.useRealTimers();
    });

    it('only queries the backend after typing settles', async () => {
        mocks.loadQuickSearchResults.mockResolvedValue(
            createEmptyQuickSearchState('ready')
        );
        const { rerender } = renderHook(
            ({ normalizedQuery }) =>
                useQuickSearchResults({
                    currentUserId: 'usr_current',
                    currentEndpoint: 'https://example.test',
                    normalizedQuery,
                    open: true
                }),
            { initialProps: { normalizedQuery: 'a' } }
        );
        await act(() => vi.advanceTimersByTimeAsync(100));
        rerender({ normalizedQuery: 'al' });
        await act(() => vi.advanceTimersByTimeAsync(100));
        rerender({ normalizedQuery: 'alpha' });
        await act(() => vi.advanceTimersByTimeAsync(249));
        expect(mocks.loadQuickSearchResults).not.toHaveBeenCalled();
        await act(() => vi.advanceTimersByTimeAsync(1));
        expect(mocks.loadQuickSearchResults.mock.calls).toEqual([
            ['alpha', false],
            ['alpha', true]
        ]);
    });

    it('cancels pending queries when closed or unmounted', async () => {
        const { rerender, unmount } = renderHook(
            ({ open }) =>
                useQuickSearchResults({
                    currentUserId: 'usr_current',
                    currentEndpoint: 'https://example.test',
                    normalizedQuery: 'alpha',
                    open
                }),
            { initialProps: { open: true } }
        );
        rerender({ open: false });
        await act(() => vi.advanceTimersByTimeAsync(300));
        expect(mocks.loadQuickSearchResults).not.toHaveBeenCalled();
        rerender({ open: true });
        unmount();
        await act(() => vi.advanceTimersByTimeAsync(300));
        expect(mocks.loadQuickSearchResults).not.toHaveBeenCalled();
    });

    it('does not invoke the backend while the dialog has no query', () => {
        const { result } = renderHook(() =>
            useQuickSearchResults({
                currentUserId: 'usr_current',
                currentEndpoint: 'https://example.test',
                normalizedQuery: '',
                open: true
            })
        );

        expect(result.current.status).toBe('idle');
        expect(result.current.searchingRemote).toBe(false);
        expect(mocks.loadQuickSearchResults).not.toHaveBeenCalled();
    });

    it('ignores a stale query after the active account changes', async () => {
        const first = deferredResults();
        const second = deferredResults();
        mocks.loadQuickSearchResults.mockImplementation(
            (query: string, includeRemote: boolean) => {
                if (!includeRemote) {
                    return new Promise(() => {});
                }
                return query === 'alpha' ? first.promise : second.promise;
            }
        );

        const { result, rerender } = renderHook(
            ({ currentUserId, currentEndpoint, normalizedQuery }) =>
                useQuickSearchResults({
                    currentUserId,
                    currentEndpoint,
                    normalizedQuery,
                    open: true
                }),
            {
                initialProps: {
                    currentUserId: 'usr_first',
                    currentEndpoint: 'https://first.example',
                    normalizedQuery: 'alpha'
                }
            }
        );
        await act(() => vi.advanceTimersByTimeAsync(250));

        rerender({
            currentUserId: 'usr_second',
            currentEndpoint: 'https://second.example',
            normalizedQuery: 'beta'
        });

        await act(async () => {
            first.resolve({
                ...createEmptyQuickSearchState('ready', 'stale'),
                ownAvatars: [
                    {
                        id: 'avtr_stale',
                        type: 'avatar',
                        source: 'own',
                        name: 'Stale',
                        subtitle: '',
                        imageUrl: '',
                        seedData: null,
                        memo: '',
                        note: '',
                        matchedField: 'name',
                        userColour: ''
                    }
                ]
            });
            await first.promise;
        });

        expect(result.current.status).toBe('running');
        expect(result.current.detail).toBe('');

        await act(() => vi.advanceTimersByTimeAsync(250));
        await act(async () => {
            second.resolve(createEmptyQuickSearchState('ready', 'current'));
            await second.promise;
        });

        expect(result.current.status).toBe('ready');
        expect(result.current.detail).toBe('current');
        expect(mocks.loadQuickSearchResults).toHaveBeenLastCalledWith(
            'beta',
            true
        );
    });

    it('keeps the previous results visible while the next query is loading', async () => {
        const first = deferredResults();
        const second = deferredResults();
        mocks.loadQuickSearchResults.mockImplementation(
            (query: string, includeRemote: boolean) => {
                if (!includeRemote) {
                    return new Promise(() => {});
                }
                return query === 'alp' ? first.promise : second.promise;
            }
        );
        const { result, rerender } = renderHook(
            ({ normalizedQuery }) =>
                useQuickSearchResults({
                    currentUserId: 'usr_current',
                    currentEndpoint: 'https://example.test',
                    normalizedQuery,
                    open: true
                }),
            { initialProps: { normalizedQuery: 'alp' } }
        );
        await act(() => vi.advanceTimersByTimeAsync(250));

        await act(async () => {
            first.resolve({
                ...createEmptyQuickSearchState('ready'),
                ownAvatars: [
                    {
                        id: 'avtr_alpha',
                        type: 'avatar',
                        source: 'own',
                        name: 'Alpha',
                        subtitle: '',
                        imageUrl: '',
                        seedData: null,
                        memo: '',
                        note: '',
                        matchedField: 'name',
                        userColour: ''
                    }
                ]
            });
            await first.promise;
        });

        rerender({ normalizedQuery: 'alph' });

        expect(result.current.status).toBe('running');
        expect(result.current.ownAvatars.map((item) => item.id)).toEqual([
            'avtr_alpha'
        ]);
    });

    it('shows local results before the remote sources finish', async () => {
        const local = deferredResults();
        const remote = deferredResults();
        mockLocalAndRemote(local.promise, remote.promise);
        const { result } = renderAlphaSearch();
        await act(() => vi.advanceTimersByTimeAsync(250));

        await act(async () => {
            local.resolve({
                ...createEmptyQuickSearchState('ready'),
                friends: [friend('usr_alpha', 'Alpha')]
            });
            await local.promise;
        });

        expect(result.current.status).toBe('ready');
        expect(result.current.friends.map((item) => item.id)).toEqual([
            'usr_alpha'
        ]);
        expect(result.current.ownAvatars).toEqual([]);
        expect(result.current.searchingRemote).toBe(true);

        await act(async () => {
            remote.resolve({
                ...createEmptyQuickSearchState('ready'),
                friends: [friend('usr_alpha', 'Alpha Renamed')],
                ownAvatars: [avatar('avtr_alpha', 'Alpha')]
            });
            await remote.promise;
        });

        expect(result.current.searchingRemote).toBe(false);
        expect(result.current.friends.map((item) => item.name)).toEqual([
            'Alpha Renamed'
        ]);
        expect(result.current.ownAvatars.map((item) => item.id)).toEqual([
            'avtr_alpha'
        ]);
    });

    it('keeps the local render when the remote results are identical', async () => {
        const local = deferredResults();
        const remote = deferredResults();
        mockLocalAndRemote(local.promise, remote.promise);
        const { result } = renderAlphaSearch();
        await act(() => vi.advanceTimersByTimeAsync(250));

        await act(async () => {
            local.resolve({
                ...createEmptyQuickSearchState('ready'),
                friends: [friend('usr_alpha', 'Alpha')]
            });
            await local.promise;
        });
        const localFriends = result.current.friends;

        await act(async () => {
            remote.resolve({
                ...createEmptyQuickSearchState('ready'),
                friends: [friend('usr_alpha', 'Alpha')]
            });
            await remote.promise;
        });

        expect(result.current.friends).toBe(localFriends);
    });

    it('ignores local results that arrive after the remote results', async () => {
        const local = deferredResults();
        const remote = deferredResults();
        mockLocalAndRemote(local.promise, remote.promise);
        const { result } = renderAlphaSearch();
        await act(() => vi.advanceTimersByTimeAsync(250));

        await act(async () => {
            remote.resolve({
                ...createEmptyQuickSearchState('ready'),
                ownAvatars: [avatar('avtr_alpha', 'Alpha')]
            });
            await remote.promise;
        });
        await act(async () => {
            local.resolve(createEmptyQuickSearchState('ready'));
            await local.promise;
        });

        expect(result.current.ownAvatars.map((item) => item.id)).toEqual([
            'avtr_alpha'
        ]);
    });
});
