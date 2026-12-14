// @vitest-environment jsdom

import { act, cleanup, renderHook, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { commands } from '@/platform/tauri/bindings';
import { useFriendRosterStore } from '@/state/friendRosterStore';
import { useRuntimeStore } from '@/state/runtimeStore';

import { useFriendListRows } from './useFriendListRows';

vi.mock('@/platform/tauri/bindings', () => ({
    commands: { appFriendProfileBioList: vi.fn() }
}));
vi.mock('@/lib/useFriendStats', () => ({
    useFriendStatsById: () => ({}),
    useFriendStatsHydration: () => {}
}));
vi.mock('@/lib/useKnownUser', () => ({
    useKnownUserFacts: () => ({})
}));
vi.mock('@/repositories/memoPersistenceRepository', () => ({
    default: {
        getAllUserMemos: vi.fn(async () => []),
        getAllUserNotes: vi.fn(async () => [])
    }
}));

const input = {
    activeSearchFilterIds: new Set<string>(),
    favoritesOnly: false,
    searchQuery: ''
};

beforeEach(() => {
    vi.mocked(commands.appFriendProfileBioList).mockReset();
    useRuntimeStore.setState((state) => ({
        auth: { ...state.auth, currentUserId: 'usr_owner' }
    }));
    useFriendRosterStore.getState().resetRoster();
    useFriendRosterStore
        .getState()
        .applyFriendPatches([
            { userId: 'usr_friend', patch: { displayName: 'Friend' } }
        ]);
});
afterEach(cleanup);

describe('friend list profile bios', () => {
    it('reloads stored bio links once loading friend details finishes', async () => {
        vi.mocked(commands.appFriendProfileBioList).mockResolvedValueOnce([]);
        const { result } = renderHook(() => useFriendListRows(input));
        await waitFor(() =>
            expect(commands.appFriendProfileBioList).toHaveBeenCalledTimes(1)
        );
        expect(result.current.rosterRows[0]?.bioLinks).toBeUndefined();

        vi.mocked(commands.appFriendProfileBioList).mockResolvedValue([
            {
                userId: 'usr_friend',
                bio: 'hello',
                bioLinks: ['https://x.com/friend']
            }
        ]);
        act(() => {
            useRuntimeStore.getState().setFriendProfileLoadState({
                status: 'running'
            });
        });
        act(() => {
            useRuntimeStore.getState().setFriendProfileLoadState({
                status: 'completed'
            });
        });

        await waitFor(() =>
            expect(result.current.rosterRows[0]?.bioLinks).toEqual([
                'https://x.com/friend'
            ])
        );
    });
});
