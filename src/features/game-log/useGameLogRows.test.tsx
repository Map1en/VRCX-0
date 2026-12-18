// @vitest-environment jsdom

import { act, cleanup, renderHook, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
    favorites: { favoriteFriendIds: [], localFriendFavorites: [] },
    liveEventCount: 0,
    queryGameLog: vi.fn(),
    queryGameLogSearchPage: vi.fn(),
    queryLatestSessions: vi.fn()
}));

vi.mock('@/lib/useThrottledValue', () => ({
    useThrottledValue: (value: number) => value
}));

vi.mock('@/repositories/gameLogRepository', () => ({
    canPageGameLogSearch: (search: string) =>
        search.trim() !== '' && !search.startsWith('wrld_'),
    default: {
        queryGameLog: mocks.queryGameLog,
        queryGameLogSearchPage: mocks.queryGameLogSearchPage,
        queryLatestSessions: mocks.queryLatestSessions
    }
}));

vi.mock('@/state/favoriteStore', () => ({
    useFavoriteStore: (
        selector: (state: {
            favoriteFriendIds: string[];
            localFriendFavorites: string[];
        }) => unknown
    ) => selector(mocks.favorites)
}));

vi.mock('@/state/preferencesStore', () => ({
    usePreferencesStore: (
        selector: (state: { gameLogDisabled: boolean }) => unknown
    ) => selector({ gameLogDisabled: false })
}));

vi.mock('@/state/runtimeStore', () => ({
    useRuntimeStore: (
        selector: (state: {
            auth: { currentUserId: string };
            runtimeEvents: { addGameLogEvent: { count: number } };
        }) => unknown
    ) =>
        selector({
            auth: { currentUserId: 'usr_self' },
            runtimeEvents: {
                addGameLogEvent: { count: mocks.liveEventCount }
            }
        })
}));

vi.mock('@/state/sessionStore', () => ({
    useSessionStore: (
        selector: (state: { isFavoritesLoaded: boolean }) => unknown
    ) => selector({ isFavoritesLoaded: true })
}));

import { getGameLogRowKey } from '@/components/game-log/gameLogRows';
import type {
    GameLogRow,
    GameLogSession
} from '@/components/game-log/gameLogTypes';

import { useGameLogRows } from './useGameLogRows';

function session(id: number): GameLogSession {
    return {
        id,
        created_at: `2026-09-03T00:${String(id).padStart(2, '0')}:00.000Z`,
        duration: 0,
        location: `wrld_test:${id}`,
        worldId: 'wrld_test',
        worldName: `World ${id}`,
        groupName: '',
        remote: false,
        playerDurationRows: [],
        events: []
    };
}

function joinRow(rowId: number): GameLogRow {
    return {
        rowId,
        created_at: `2026-09-03T00:${String(rowId).padStart(2, '0')}:00.000Z`,
        type: 'OnPlayerJoined',
        displayName: `Alpha ${rowId}`,
        userId: `usr_${rowId}`
    };
}

const cursorAt = (rowId: number) => ({
    createdAt: joinRow(rowId).created_at,
    sourceRank: 1,
    rowId
});

function deferred<T>() {
    let resolve: (value: T) => void = () => {};
    const promise = new Promise<T>((settle) => {
        resolve = settle;
    });
    return { promise, resolve };
}

const sessionOptions = {
    deferredSearchQuery: '',
    favoritesOnly: false,
    filters: [],
    loadAllSearchResults: false,
    preferencesReady: true,
    refreshToken: 0,
    sessionDateFrom: '',
    sessionDateTo: '',
    sessionLimit: 20,
    viewMode: 'sessions' as const
};

const searchTableOptions = {
    ...sessionOptions,
    deferredSearchQuery: 'Alpha',
    viewMode: 'table' as const
};

describe('useGameLogRows', () => {
    afterEach(cleanup);

    beforeEach(() => {
        mocks.liveEventCount = 0;
        mocks.queryGameLog.mockReset();
        mocks.queryGameLog.mockResolvedValue([]);
        mocks.queryGameLogSearchPage.mockReset();
        mocks.queryLatestSessions.mockReset();
        mocks.queryLatestSessions.mockResolvedValue([]);
    });

    it('loads the complete configured table result instead of one page', async () => {
        renderHook(() =>
            useGameLogRows({
                deferredSearchQuery: '',
                favoritesOnly: false,
                filters: [],
                loadAllSearchResults: false,
                preferencesReady: true,
                refreshToken: 0,
                sessionDateFrom: '',
                sessionDateTo: '',
                sessionLimit: 25,
                viewMode: 'table'
            })
        );

        await waitFor(() => expect(mocks.queryGameLog).toHaveBeenCalled());

        expect(mocks.queryGameLog).toHaveBeenCalledWith({
            currentUserId: 'usr_self',
            search: '',
            filters: [],
            favoriteUserIds: [],
            dateFrom: '',
            dateTo: '',
            limit: undefined
        });
    });

    it('refreshes only the live session head while the game log grows', async () => {
        const loaded = [3, 2, 1].map(session);
        mocks.queryLatestSessions.mockResolvedValueOnce(loaded);
        const { result, rerender } = renderHook(
            (options) => useGameLogRows(options),
            { initialProps: sessionOptions }
        );
        await waitFor(() => expect(result.current.sessions).toBe(loaded));

        const grown = { ...session(3), duration: 30_000 };
        mocks.queryLatestSessions.mockResolvedValueOnce([
            session(4),
            grown,
            session(2)
        ]);
        mocks.liveEventCount = 1;
        rerender(sessionOptions);

        await waitFor(() =>
            expect(result.current.sessions.map(({ id }) => id)).toEqual([
                4, 3, 2, 1
            ])
        );
        expect(mocks.queryLatestSessions).toHaveBeenLastCalledWith(
            expect.objectContaining({ limit: 3, liveHead: true })
        );
        expect(result.current.sessions[1]).toEqual(grown);
        expect(result.current.sessions[2]).toBe(loaded[1]);
        expect(result.current.loadStatus).toBe('ready');
    });

    it('defers live head refreshes until a load-more query finishes', async () => {
        mocks.queryLatestSessions.mockResolvedValueOnce([2, 1].map(session));
        const { result, rerender } = renderHook(
            (options) => useGameLogRows(options),
            { initialProps: sessionOptions }
        );
        await waitFor(() => expect(result.current.loadStatus).toBe('ready'));

        const loadMore = deferred<GameLogSession[]>();
        mocks.queryLatestSessions.mockReturnValueOnce(loadMore.promise);
        rerender({ ...sessionOptions, sessionLimit: 40 });
        await waitFor(() =>
            expect(mocks.queryLatestSessions).toHaveBeenCalledTimes(2)
        );

        mocks.liveEventCount = 1;
        rerender({ ...sessionOptions, sessionLimit: 40 });
        expect(mocks.queryLatestSessions).toHaveBeenCalledTimes(2);

        mocks.queryLatestSessions.mockResolvedValueOnce([3, 2].map(session));
        await act(async () => {
            loadMore.resolve([2, 1, 0].map(session));
        });

        await waitFor(() =>
            expect(result.current.sessions.map(({ id }) => id)).toEqual([
                3, 2, 1, 0
            ])
        );
        expect(mocks.queryLatestSessions).toHaveBeenNthCalledWith(
            3,
            expect.objectContaining({ limit: 3 })
        );
    });

    it('reloads the full table for live events outside the sessions view', async () => {
        const tableOptions = { ...sessionOptions, viewMode: 'table' as const };
        const { rerender } = renderHook((options) => useGameLogRows(options), {
            initialProps: tableOptions
        });
        await waitFor(() =>
            expect(mocks.queryGameLog).toHaveBeenCalledTimes(1)
        );

        mocks.liveEventCount = 1;
        rerender(tableOptions);

        await waitFor(() =>
            expect(mocks.queryGameLog).toHaveBeenCalledTimes(2)
        );
        expect(mocks.queryLatestSessions).not.toHaveBeenCalled();
    });

    it('coalesces table live reloads that arrive while a load is running', async () => {
        const tableOptions = { ...sessionOptions, viewMode: 'table' as const };
        const running = deferred<unknown[]>();
        mocks.queryGameLog.mockReturnValueOnce(running.promise);
        const { rerender } = renderHook((options) => useGameLogRows(options), {
            initialProps: tableOptions
        });
        await waitFor(() =>
            expect(mocks.queryGameLog).toHaveBeenCalledTimes(1)
        );

        for (let count = 1; count <= 3; count += 1) {
            mocks.liveEventCount = count;
            rerender(tableOptions);
        }
        expect(mocks.queryGameLog).toHaveBeenCalledTimes(1);

        await act(async () => {
            running.resolve([]);
        });

        await waitFor(() =>
            expect(mocks.queryGameLog).toHaveBeenCalledTimes(2)
        );
        await act(async () => {});
        expect(mocks.queryGameLog).toHaveBeenCalledTimes(2);
    });

    it('pages table search results with the returned cursor', async () => {
        mocks.queryGameLogSearchPage
            .mockResolvedValueOnce({
                rows: [joinRow(9), joinRow(8)],
                nextCursor: cursorAt(8)
            })
            .mockResolvedValueOnce({
                rows: [joinRow(8), joinRow(7)],
                nextCursor: null
            });
        const { result } = renderHook(() => useGameLogRows(searchTableOptions));
        await waitFor(() => expect(result.current.hasMore).toBe(true));

        expect(mocks.queryGameLogSearchPage).toHaveBeenCalledWith({
            currentUserId: 'usr_self',
            search: 'Alpha',
            filters: [],
            favoriteUserIds: [],
            cursor: null
        });
        expect(mocks.queryGameLog).not.toHaveBeenCalled();

        act(() => result.current.loadOlder());

        await waitFor(() => expect(result.current.hasMore).toBe(false));
        expect(mocks.queryGameLogSearchPage).toHaveBeenLastCalledWith(
            expect.objectContaining({ cursor: cursorAt(8) })
        );
        expect(result.current.rows.map((row) => row.rowId)).toEqual([9, 8, 7]);
    });

    it('loads every search match at once when the table needs a full sort', async () => {
        renderHook(() =>
            useGameLogRows({
                ...searchTableOptions,
                loadAllSearchResults: true
            })
        );

        await waitFor(() => expect(mocks.queryGameLog).toHaveBeenCalled());
        expect(mocks.queryGameLogSearchPage).not.toHaveBeenCalled();
    });

    it('prepends new matches on live events instead of reloading paged search results', async () => {
        mocks.queryGameLogSearchPage
            .mockResolvedValueOnce({
                rows: [joinRow(9), joinRow(8)],
                nextCursor: cursorAt(8)
            })
            .mockResolvedValueOnce({
                rows: [joinRow(10), joinRow(9)],
                nextCursor: cursorAt(9)
            });
        const { result, rerender } = renderHook(
            (options) => useGameLogRows(options),
            { initialProps: searchTableOptions }
        );
        await waitFor(() => expect(result.current.rows).toHaveLength(2));

        mocks.liveEventCount = 1;
        rerender(searchTableOptions);

        await waitFor(() =>
            expect(result.current.rows.map((row) => row.rowId)).toEqual([
                10, 9, 8
            ])
        );
        expect(result.current.hasMore).toBe(true);
        expect(mocks.queryGameLogSearchPage).toHaveBeenLastCalledWith(
            expect.objectContaining({ cursor: null })
        );
    });

    it('reloads paged search results when live matches outgrow one head page', async () => {
        mocks.queryGameLogSearchPage
            .mockResolvedValueOnce({
                rows: [joinRow(9), joinRow(8)],
                nextCursor: cursorAt(8)
            })
            .mockResolvedValueOnce({
                rows: [joinRow(12), joinRow(11)],
                nextCursor: cursorAt(11)
            })
            .mockResolvedValue({
                rows: [joinRow(12), joinRow(11)],
                nextCursor: cursorAt(11)
            });
        const { result, rerender } = renderHook(
            (options) => useGameLogRows(options),
            { initialProps: searchTableOptions }
        );
        await waitFor(() => expect(result.current.rows).toHaveLength(2));

        mocks.liveEventCount = 1;
        rerender(searchTableOptions);

        await waitFor(() =>
            expect(mocks.queryGameLogSearchPage).toHaveBeenCalledTimes(3)
        );
        await waitFor(() =>
            expect(result.current.rows.map((row) => row.rowId)).toEqual([
                12, 11
            ])
        );
    });

    it('keeps deleted rows out when a live head refresh still returns them', async () => {
        mocks.queryGameLogSearchPage
            .mockResolvedValueOnce({
                rows: [joinRow(9), joinRow(8)],
                nextCursor: cursorAt(8)
            })
            .mockResolvedValueOnce({
                rows: [joinRow(10), joinRow(9)],
                nextCursor: cursorAt(9)
            });
        const { result, rerender } = renderHook(
            (options) => useGameLogRows(options),
            { initialProps: searchTableOptions }
        );
        await waitFor(() => expect(result.current.rows).toHaveLength(2));

        act(() => result.current.removeRowByKey(getGameLogRowKey(joinRow(9))));
        mocks.liveEventCount = 1;
        rerender(searchTableOptions);

        await waitFor(() =>
            expect(result.current.rows.map((row) => row.rowId)).toEqual([10, 8])
        );
    });
});
