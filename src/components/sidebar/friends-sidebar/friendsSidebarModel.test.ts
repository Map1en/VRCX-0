import { describe, expect, it } from 'vitest';

import { resolveSidebarStatusDotClassName } from '@/components/friends/friendStatusModel';
import {
    activePresence,
    offlinePresence,
    onlinePresence,
    pendingPresence
} from '@/test/presenceFixtures';

import {
    buildSameInstanceGroups,
    friendMatchesSidebarFilterQuery,
    normalizeSidebarFilterQuery,
    sortActiveRows,
    sortOfflineRows,
    sortRows
} from './friendsSidebarModel';

describe('friendsSidebarModel non-online sorting', () => {
    const prefs = {
        sidebarSortMethod1: 'Sort by Status',
        sidebarSortMethod2: 'Sort by Last Active',
        sidebarSortMethod3: 'Sort Alphabetically'
    } as const;

    it('keeps offline friends in place when a profile fetch changes their status or last activity', () => {
        const amy = {
            id: 'usr_amy',
            displayName: 'Amy',
            status: 'offline',
            last_activity: '2026-01-01T00:00:00Z',
            $presence: offlinePresence
        };
        const zed = {
            id: 'usr_zed',
            displayName: 'Zed',
            status: 'active',
            last_activity: '2026-06-01T00:00:00Z',
            $presence: offlinePresence
        };

        expect(sortOfflineRows([zed, amy], prefs).map((row) => row.id)).toEqual(
            ['usr_amy', 'usr_zed']
        );
    });

    it('keeps active friends in place when a profile fetch changes their last activity', () => {
        const amy = {
            id: 'usr_amy',
            displayName: 'Amy',
            status: 'active',
            last_activity: '2026-01-01T00:00:00Z',
            $presence: activePresence()
        };
        const zed = {
            id: 'usr_zed',
            displayName: 'Zed',
            status: 'active',
            last_activity: '2026-06-01T00:00:00Z',
            $presence: activePresence()
        };

        expect(sortActiveRows([zed, amy], prefs).map((row) => row.id)).toEqual([
            'usr_amy',
            'usr_zed'
        ]);
    });

    it('still sorts active friends by their live status', () => {
        const amy = {
            id: 'usr_amy',
            displayName: 'Amy',
            status: 'busy',
            $presence: activePresence()
        };
        const zed = {
            id: 'usr_zed',
            displayName: 'Zed',
            status: 'join me',
            $presence: activePresence()
        };

        expect(sortActiveRows([amy, zed], prefs).map((row) => row.id)).toEqual([
            'usr_zed',
            'usr_amy'
        ]);
    });
});

describe('friendsSidebarModel time in instance sorting', () => {
    it('orders online friends by their stay clock and keeps possibly offline friends last', () => {
        const friend = (id: string, pending = false) => ({
            id,
            displayName: id,
            $presence: pending
                ? pendingPresence('wrld_a:1')
                : onlinePresence('wrld_a:1')
        });
        const staySince: Record<string, number> = {
            usr_long: 1_000,
            usr_short: 5_000,
            usr_pending: 9_000
        };

        expect(
            sortRows(
                [
                    friend('usr_long'),
                    friend('usr_pending', true),
                    friend('usr_short')
                ],
                { sidebarSortMethod1: 'Sort by Time in Instance' },
                { staySinceMs: (friendId) => staySince[friendId] }
            ).map((row) => row.id)
        ).toEqual(['usr_short', 'usr_long', 'usr_pending']);
    });
});

describe('friendsSidebarModel filter query', () => {
    it('matches a fancy-font display name with a plain query', () => {
        const friend = { id: 'usr_a', displayName: 'Ｍ𝖆𝖕𝖑𝖊' };

        expect(
            friendMatchesSidebarFilterQuery(
                friend,
                normalizeSidebarFilterQuery(' map ')
            )
        ).toBe(true);
        expect(
            friendMatchesSidebarFilterQuery(
                friend,
                normalizeSidebarFilterQuery('other')
            )
        ).toBe(false);
    });
});

describe('friendsSidebarModel same-instance groups', () => {
    it('groups one friend with the current user but not a solo friend elsewhere', () => {
        const currentLocation = 'wrld_aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa:123';
        const otherLocation = 'wrld_bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb:456';
        const friendWithCurrentUser = {
            id: 'usr_1',
            displayName: 'With current user',
            $presence: onlinePresence(currentLocation),
            $location_at: 1
        };
        const soloElsewhere = {
            id: 'usr_2',
            displayName: 'Solo elsewhere',
            $presence: onlinePresence(otherLocation),
            $location_at: 1
        };

        expect(
            buildSameInstanceGroups(
                [friendWithCurrentUser, soloElsewhere],
                {},
                { location: currentLocation }
            )
        ).toEqual([
            {
                location: currentLocation,
                rows: [friendWithCurrentUser],
                isCurrentInstance: true
            }
        ]);
    });
});

describe('friendsSidebarModel status dot', () => {
    it('uses the solid status while online', () => {
        const friend = {
            id: 'usr_friend',
            status: 'busy',
            $presence: onlinePresence('wrld_local:1')
        };

        expect(resolveSidebarStatusDotClassName(friend)).toBe(
            'user-status-indicator busy bg-[var(--status-busy)]'
        );
    });

    it('uses the hollow status while only active', () => {
        const friend = {
            id: 'usr_friend',
            status: 'busy',
            $presence: activePresence()
        };

        expect(resolveSidebarStatusDotClassName(friend)).toBe(
            'user-status-indicator busy border-[var(--status-busy)] bg-background'
        );
    });

    it('shows a pending friend as offline', () => {
        const friend = {
            id: 'usr_friend',
            status: 'join me',
            $presence: pendingPresence()
        };

        expect(resolveSidebarStatusDotClassName(friend)).toBe(
            'user-status-indicator offline bg-[var(--status-offline)]'
        );
    });
});
