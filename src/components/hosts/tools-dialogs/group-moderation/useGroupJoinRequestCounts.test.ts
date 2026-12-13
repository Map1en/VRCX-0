import { describe, expect, it } from 'vitest';

import { queryClient } from '@/lib/queryClient';

import {
    canCountGroupJoinRequests,
    formatGroupJoinRequestCount,
    invalidateGroupJoinRequestCount
} from './useGroupJoinRequestCounts';

describe('useGroupJoinRequestCounts', () => {
    it('counts join requests only where invites can be managed', () => {
        expect(canCountGroupJoinRequests(['group-invites-manage'])).toBe(true);
        expect(canCountGroupJoinRequests(['*'])).toBe(true);
        expect(canCountGroupJoinRequests(['group-members-manage'])).toBe(false);
    });

    it('caps the shown count at 99+', () => {
        expect(formatGroupJoinRequestCount(3)).toBe('3');
        expect(formatGroupJoinRequestCount(99)).toBe('99');
        expect(formatGroupJoinRequestCount(100)).toBe('99+');
    });

    it('marks only the given group count as stale', async () => {
        const changedKey = ['group-join-request-count', 'usr_me', '', 'grp_1'];
        const otherKey = ['group-join-request-count', 'usr_me', '', 'grp_2'];
        queryClient.setQueryData(changedKey, 3);
        queryClient.setQueryData(otherKey, 5);

        await invalidateGroupJoinRequestCount('grp_1');

        expect(queryClient.getQueryState(changedKey)?.isInvalidated).toBe(true);
        expect(queryClient.getQueryState(otherKey)?.isInvalidated).toBe(false);
    });
});
