import { describe, expect, it } from 'vitest';

import {
    offlinePresence,
    onlinePresence,
    travelingPresence
} from '@/test/presenceFixtures';

import {
    compareByLastActive,
    compareByLastSeen,
    compareByLocationAt,
    compareByPrivate,
    compareByStatus
} from './compare';

describe('compareByStatus', () => {
    it('returns 0 for identical statuses', () => {
        const a = { $presence: onlinePresence(), status: 'active' };
        const b = { $presence: onlinePresence(), status: 'active' };
        expect(compareByStatus(a, b)).toBe(0);
    });

    it('sorts offline state last regardless of status value', () => {
        const offline = { $presence: offlinePresence, status: 'join me' };
        const online = { $presence: onlinePresence(), status: 'busy' };
        expect(compareByStatus(offline, online)).toBeGreaterThan(0);
    });

    it('sorts online before offline in both directions (antisymmetric)', () => {
        const onlineBusy = { $presence: onlinePresence(), status: 'busy' };
        const offlineJoinMe = { $presence: offlinePresence, status: 'join me' };
        expect(compareByStatus(onlineBusy, offlineJoinMe)).toBeLessThan(0);
        expect(compareByStatus(offlineJoinMe, onlineBusy)).toBeGreaterThan(0);
        expect(compareByStatus(onlineBusy, offlineJoinMe)).toBe(
            -compareByStatus(offlineJoinMe, onlineBusy)
        );
    });

    it('orders by status priority when neither is offline state', () => {
        const joinMe = { $presence: onlinePresence(), status: 'join me' };
        const busy = { $presence: onlinePresence(), status: 'busy' };
        expect(compareByStatus(joinMe, busy)).toBeLessThan(0);
        expect(compareByStatus(busy, joinMe)).toBeGreaterThan(0);
    });

    it('ignores status between offline friends', () => {
        const joinMe = { $presence: offlinePresence, status: 'join me' };
        const busy = { $presence: offlinePresence, status: 'busy' };
        expect(compareByStatus(joinMe, busy)).toBe(0);
        expect(compareByStatus(busy, joinMe)).toBe(0);
    });
});

describe('compareByLastSeen', () => {
    it('sorts the most recently seen friend first', () => {
        const earlier = '2024-01-01T00:00:00Z';
        const later = '2024-01-02T00:00:00Z';
        expect(compareByLastSeen(later, earlier)).toBeLessThan(0);
        expect(compareByLastSeen(earlier, later)).toBeGreaterThan(0);
        expect(compareByLastSeen(earlier, earlier)).toBe(0);
    });

    it('sorts friends never seen after the ones seen', () => {
        expect(compareByLastSeen('2024-01-01T00:00:00Z', '')).toBeLessThan(0);
        expect(
            compareByLastSeen(undefined, '2024-01-01T00:00:00Z')
        ).toBeGreaterThan(0);
        expect(compareByLastSeen(undefined, '')).toBe(0);
    });
});

describe('compareByLastActive', () => {
    it('compares by last_activity when neither is online', () => {
        const recent = {
            $presence: offlinePresence,
            last_activity: '2024-01-02T00:00:00Z'
        };
        const older = {
            $presence: offlinePresence,
            last_activity: '2024-01-01T00:00:00Z'
        };
        expect(compareByLastActive(recent, older)).toBeLessThan(0);
    });

    it('ranks offline friends by when they were seen going offline', () => {
        const left = (time: string, last_activity: string) => ({
            $presence: { kind: 'offline', sinceMs: Date.parse(time) },
            last_activity
        });
        const justLeft = left('2024-01-05T00:00:00Z', '2024-01-01T00:00:00Z');
        const leftEarlier = left(
            '2024-01-04T00:00:00Z',
            '2024-01-03T00:00:00Z'
        );
        const offlineAtStartup = {
            $presence: offlinePresence,
            last_activity: '2024-01-02T00:00:00.000Z'
        };
        expect(
            [offlineAtStartup, leftEarlier, justLeft].sort(compareByLastActive)
        ).toEqual([justLeft, leftEarlier, offlineAtStartup]);

        const refreshed = {
            ...leftEarlier,
            last_activity: '2024-01-06T00:00:00.000Z'
        };
        expect(compareByLastActive(justLeft, refreshed)).toBeLessThan(0);
    });

    it('ranks online friends by when they came online, unknown last', () => {
        const onlineSince = (onlineSinceMs: number | null) => {
            const $presence = { ...onlinePresence(), onlineSinceMs };
            return { $presence };
        };
        const earlier = onlineSince(1_000);
        const later = onlineSince(2_000);
        const unknown = onlineSince(null);
        expect(compareByLastActive(later, earlier)).toBeLessThan(0);
        expect(compareByLastActive(earlier, later)).toBeGreaterThan(0);
        expect(compareByLastActive(earlier, unknown)).toBeLessThan(0);
        expect(compareByLastActive(unknown, earlier)).toBeGreaterThan(0);
        expect(compareByLastActive(unknown, onlineSince(null))).toBe(0);
    });
});

describe('compareByLocationAt', () => {
    it('returns 0 when both are traveling', () => {
        const a = { $presence: travelingPresence() };
        const b = { $presence: travelingPresence() };
        expect(compareByLocationAt(a, b, 1_000, 2_000)).toBe(0);
    });

    it('sorts traveling after non-traveling', () => {
        const traveling = { $presence: travelingPresence() };
        const real = { $presence: onlinePresence('wrld_abc:12345') };
        expect(compareByLocationAt(traveling, real)).toBeGreaterThan(0);
        expect(compareByLocationAt(real, traveling)).toBeLessThan(0);
    });

    it('sorts by the stay start ascending when neither is traveling', () => {
        const a = { $presence: onlinePresence('wrld_abc:1') };
        const b = { $presence: onlinePresence('wrld_abc:2') };
        expect(compareByLocationAt(a, b, 1_000, 2_000)).toBeLessThan(0);
        expect(compareByLocationAt(b, a, 2_000, 1_000)).toBeGreaterThan(0);
    });

    it('returns 0 for equal stay starts', () => {
        const a = { $presence: onlinePresence('wrld_abc:1') };
        const b = { $presence: onlinePresence('wrld_abc:2') };
        expect(compareByLocationAt(a, b, 1_000, 1_000)).toBe(0);
    });
});

describe('compareByPrivate', () => {
    it('sorts private location after non-private', () => {
        const priv = { $presence: onlinePresence('private') };
        const pub = { $presence: onlinePresence('wrld_abc:12345') };
        expect(compareByPrivate(priv, pub)).toBeGreaterThan(0);
        expect(compareByPrivate(pub, priv)).toBeLessThan(0);
    });

    it('returns 0 when both are private', () => {
        const a = { $presence: onlinePresence('private') };
        const b = { $presence: onlinePresence('private') };
        expect(compareByPrivate(a, b)).toBe(0);
    });

    it('returns 0 when neither is private', () => {
        const a = { $presence: onlinePresence('wrld_abc:1') };
        const b = { $presence: onlinePresence('wrld_abc:2') };
        expect(compareByPrivate(a, b)).toBe(0);
    });
});
