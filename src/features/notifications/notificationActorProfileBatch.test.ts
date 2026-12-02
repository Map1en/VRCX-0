import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const repositoryMocks = vi.hoisted(() => ({
    getCachedUserProfiles: vi.fn()
}));

vi.mock('@/repositories/userProfileRepository', () => ({
    default: repositoryMocks
}));

import { loadNotificationActorProfile } from './notificationActorProfileBatch';

describe('loadNotificationActorProfile', () => {
    beforeEach(() => {
        vi.useFakeTimers();
        repositoryMocks.getCachedUserProfiles.mockReset();
    });

    afterEach(() => {
        vi.useRealTimers();
    });

    it('merges lookups from the same render into one batched request', async () => {
        repositoryMocks.getCachedUserProfiles.mockResolvedValue({
            usr_a: { id: 'usr_a', displayName: 'A' }
        });

        const first = loadNotificationActorProfile('usr_a');
        const repeated = loadNotificationActorProfile('usr_a');
        const missing = loadNotificationActorProfile('usr_missing');
        const missingResult = expect(missing).rejects.toThrow('usr_missing');
        await vi.runAllTimersAsync();

        await expect(first).resolves.toMatchObject({ displayName: 'A' });
        await expect(repeated).resolves.toMatchObject({ displayName: 'A' });
        await missingResult;
        expect(repositoryMocks.getCachedUserProfiles).toHaveBeenCalledTimes(1);
        expect(repositoryMocks.getCachedUserProfiles).toHaveBeenCalledWith([
            'usr_a',
            'usr_missing'
        ]);
    });
});
