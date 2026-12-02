import type { UserProfileRecord } from '@/domain/entities/user';
import userProfileRepository from '@/repositories/userProfileRepository';

type ProfileWaiter = {
    resolve(profile: UserProfileRecord): void;
    reject(error: unknown): void;
};

let pendingWaiters = new Map<string, ProfileWaiter[]>();
let flushScheduled = false;

async function flushActorProfiles() {
    const batch = pendingWaiters;
    pendingWaiters = new Map();
    flushScheduled = false;
    try {
        const profiles = await userProfileRepository.getCachedUserProfiles([
            ...batch.keys()
        ]);
        for (const [userId, waiters] of batch) {
            const profile = profiles[userId];
            for (const waiter of waiters) {
                if (profile) {
                    waiter.resolve(profile);
                } else {
                    waiter.reject(
                        new Error(`User profile unavailable: ${userId}`)
                    );
                }
            }
        }
    } catch (error) {
        for (const waiters of batch.values()) {
            for (const waiter of waiters) {
                waiter.reject(error);
            }
        }
    }
}

export function loadNotificationActorProfile(
    userId: string
): Promise<UserProfileRecord> {
    return new Promise((resolve, reject) => {
        const waiters = pendingWaiters.get(userId) ?? [];
        waiters.push({ resolve, reject });
        pendingWaiters.set(userId, waiters);
        if (!flushScheduled) {
            flushScheduled = true;
            setTimeout(() => {
                void flushActorProfiles();
            }, 0);
        }
    });
}
