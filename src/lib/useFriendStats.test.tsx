// @vitest-environment jsdom

import { act, cleanup, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { FriendStats } from '@/domain/friends/friendStats';
import { loadFriendStats } from '@/services/friendStatsService';
import { useFriendRosterStore } from '@/state/friendRosterStore';
import { useFriendStatsStore } from '@/state/friendStatsStore';
import { useRuntimeStore } from '@/state/runtimeStore';

import { useFriendStatsHydration } from './useFriendStats';

vi.mock('@/services/friendStatsService', () => ({
    loadFriendStats: vi.fn()
}));

function stats(joinCount: number): FriendStats {
    return { joinCount, mutualCount: 0, mutualOptedOut: false };
}

beforeEach(() => {
    vi.useFakeTimers();
    vi.mocked(loadFriendStats).mockReset().mockResolvedValue({});
    useFriendRosterStore.getState().resetRoster();
    useFriendStatsStore.getState().reset();
    useRuntimeStore.setState((state) => ({
        auth: { ...state.auth, currentUserId: 'usr_self' }
    }));
    useFriendRosterStore.getState().applyFriendPatches([
        { userId: 'usr_a', patch: { displayName: 'Alpha' } },
        { userId: 'usr_b', patch: { displayName: 'Bravo' } }
    ]);
});

afterEach(() => {
    cleanup();
    vi.useRealTimers();
});

describe('useFriendStatsHydration', () => {
    it('does not reload statistics when presence only changes display order', async () => {
        renderHook(() => useFriendStatsHydration(true));
        await act(() => vi.advanceTimersByTimeAsync(400));
        expect(loadFriendStats).toHaveBeenCalledTimes(1);
        expect(useFriendRosterStore.getState().orderedFriendIds).toEqual([
            'usr_a',
            'usr_b'
        ]);

        act(() => {
            useFriendRosterStore.getState().applyFriendPatch({
                userId: 'usr_b',
                presence: { rev: 1, view: { kind: 'active', platform: 'web' } }
            });
        });
        expect(useFriendRosterStore.getState().orderedFriendIds).toEqual([
            'usr_b',
            'usr_a'
        ]);
        await act(() => vi.advanceTimersByTimeAsync(1000));
        expect(loadFriendStats).toHaveBeenCalledTimes(1);
    });

    it('reloads only renamed and newly added friends and keeps the rest', async () => {
        vi.mocked(loadFriendStats).mockResolvedValueOnce({
            usr_a: stats(1),
            usr_b: stats(2)
        });
        renderHook(() => useFriendStatsHydration(true));
        await act(() => vi.advanceTimersByTimeAsync(400));

        vi.mocked(loadFriendStats).mockResolvedValueOnce({
            usr_a: stats(5)
        });
        act(() => {
            useFriendRosterStore.getState().applyFriendPatch({
                userId: 'usr_a',
                patch: { displayName: 'Renamed' }
            });
        });
        await act(() => vi.advanceTimersByTimeAsync(400));
        expect(loadFriendStats).toHaveBeenCalledTimes(2);
        expect(loadFriendStats).toHaveBeenLastCalledWith('usr_self', [
            { id: 'usr_a', displayName: 'Renamed' }
        ]);
        expect(useFriendStatsStore.getState().byUserId).toEqual({
            usr_a: stats(5),
            usr_b: stats(2)
        });

        act(() => {
            useFriendRosterStore.getState().applyFriendPatch({
                userId: 'usr_c',
                patch: { displayName: 'Charlie' }
            });
        });
        await act(() => vi.advanceTimersByTimeAsync(400));
        expect(loadFriendStats).toHaveBeenCalledTimes(3);
        expect(loadFriendStats).toHaveBeenLastCalledWith('usr_self', [
            { id: 'usr_c', displayName: 'Charlie' }
        ]);
    });

    it('drops statistics of removed friends without querying again', async () => {
        vi.mocked(loadFriendStats).mockResolvedValueOnce({
            usr_a: stats(1),
            usr_b: stats(2)
        });
        renderHook(() => useFriendStatsHydration(true));
        await act(() => vi.advanceTimersByTimeAsync(400));

        act(() => {
            useFriendRosterStore.getState().removeFriend('usr_b');
        });
        await act(() => vi.advanceTimersByTimeAsync(400));
        expect(loadFriendStats).toHaveBeenCalledTimes(1);
        expect(useFriendStatsStore.getState().byUserId).toEqual({
            usr_a: stats(1)
        });
    });
});
