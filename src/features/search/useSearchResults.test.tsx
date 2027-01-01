// @vitest-environment jsdom

import { act, renderHook } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { useRuntimeStore } from '@/state/runtimeStore';
import { useSessionStore } from '@/state/sessionStore';

import { resetSearchPageState } from './searchPageStore';
import { useSearchResults } from './useSearchResults';

const { getGroups, getUsers, getWorlds, toastAdd } = vi.hoisted(() => ({
    getGroups: vi.fn(),
    getUsers: vi.fn(),
    getWorlds: vi.fn(),
    toastAdd: vi.fn()
}));
vi.mock('@/repositories/vrchatSearchRepository', () => ({
    default: { getGroups, getUsers, getWorlds }
}));
vi.mock('@/repositories/avatarSearchProviderRepository', () => ({
    default: {}
}));
vi.mock('@/repositories/userProfileRepository', () => ({
    default: { normalize: (user: unknown) => user }
}));
vi.mock('@/repositories/worldProfileRepository', () => ({
    default: { normalize: (world: unknown) => world }
}));
vi.mock('@/services/toastService', () => ({ toast: { add: toastAdd } }));

const options = {
    activeTab: 'group' as const,
    avatarProviderEnabled: false,
    includeCommunityLabs: false,
    pageSizes: { user: 10, world: 10, avatar: 10, group: 20 },
    searchText: 'ocean',
    searchUserSortByLastLoggedIn: false,
    selectedAvatarProvider: '',
    selectedWorldCategory: '',
    setPageSize: vi.fn(),
    setSearchText: vi.fn(),
    setSelectedWorldCategory: vi.fn(),
    worldCategories: []
};

beforeEach(() => {
    resetSearchPageState();
    vi.clearAllMocks();
});

describe('search page session', () => {
    it('keeps results and pagination on remount without searching again', async () => {
        getGroups.mockResolvedValue({
            json: [{ id: 'grp_ocean', name: 'Ocean' }]
        });
        const first = renderHook(() => useSearchResults(options));
        await act(async () => first.result.current.handleSearch());
        await act(async () => first.result.current.pagination.onNext());
        first.unmount();
        const restored = renderHook(() => useSearchResults(options));
        expect(restored.result.current.groupResults).toEqual([
            { id: 'grp_ocean', name: 'Ocean' }
        ]);
        expect(restored.result.current.pagination.page).toBe(2);
        expect(restored.result.current.hasGroupSearched).toBe(true);
        expect(getGroups).toHaveBeenCalledTimes(2);
        restored.unmount();
    });

    it('searches with the tab page size and restarts from the first page when it changes', async () => {
        getGroups.mockResolvedValue({ json: [{ id: 'grp_ocean' }] });
        const { result, unmount } = renderHook(() => useSearchResults(options));
        await act(async () => result.current.handleSearch());
        await act(async () => result.current.pagination.onNext());
        expect(getGroups).toHaveBeenLastCalledWith({
            n: 20,
            offset: 20,
            query: 'ocean'
        });

        await act(async () => result.current.pagination.onPageSizeChange(50));

        expect(options.setPageSize).toHaveBeenCalledWith('group', 50);
        expect(getGroups).toHaveBeenLastCalledWith({
            n: 50,
            offset: 0,
            query: 'ocean'
        });
        unmount();
    });

    it.each(['user', 'world', 'group'] as const)(
        'stays on the shown page and retries the next one when a %s page fails',
        async (activeTab) => {
            const search = {
                user: getUsers,
                world: getWorlds,
                group: getGroups
            }[activeTab];
            search
                .mockResolvedValueOnce({ json: [{ id: 'first_page' }] })
                .mockRejectedValueOnce(new Error('rate limited'))
                .mockResolvedValueOnce({ json: [{ id: 'second_page' }] });
            const pageSize = options.pageSizes[activeTab];
            const { result, unmount } = renderHook(() =>
                useSearchResults({ ...options, activeTab })
            );
            await act(async () => result.current.handleSearch());

            await act(async () => result.current.pagination.onNext());
            expect(toastAdd).toHaveBeenCalledOnce();
            expect(result.current.pagination.page).toBe(1);

            await act(async () => result.current.pagination.onNext());
            expect(search.mock.lastCall?.[0]).toMatchObject({
                offset: pageSize
            });
            expect(result.current.pagination.page).toBe(2);
            unmount();
        }
    );

    it('finishes an in-flight search while the page is unmounted', async () => {
        const response = Promise.withResolvers<{ json: { id: string }[] }>();
        getGroups.mockReturnValue(response.promise);
        const first = renderHook(() => useSearchResults(options));
        act(() => first.result.current.handleSearch());
        first.unmount();
        await act(async () => response.resolve({ json: [{ id: 'grp_late' }] }));
        const restored = renderHook(() => useSearchResults(options));
        expect(restored.result.current.groupResults).toEqual([
            { id: 'grp_late' }
        ]);
        expect(restored.result.current.isGroupLoading).toBe(false);
        restored.unmount();
    });

    it.each(['logout', 'owner change'] as const)(
        'clears state and ignores late responses on %s',
        async (change) => {
            useSessionStore.getState().setLoggedIn(true);
            const response = Promise.withResolvers<{
                json: { id: string }[];
            }>();
            getGroups.mockReturnValue(response.promise);
            const first = renderHook(() => useSearchResults(options));
            act(() => first.result.current.handleSearch());
            first.unmount();
            if (change === 'logout') {
                useSessionStore.getState().setLoggedIn(false);
            } else {
                useRuntimeStore
                    .getState()
                    .setAuthBootstrap({ currentUserId: 'usr_next' });
            }
            await act(async () =>
                response.resolve({ json: [{ id: 'grp_old' }] })
            );
            const restored = renderHook(() => useSearchResults(options));
            expect(restored.result.current.groupResults).toEqual([]);
            expect(restored.result.current.hasGroupSearched).toBe(false);
            expect(restored.result.current.isGroupLoading).toBe(false);
            restored.unmount();
        }
    );
});
