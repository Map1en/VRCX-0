import { beforeEach, describe, expect, it } from 'vitest';

import { SOLID_USER_STATUS_DOT_CLASS_NAMES } from '@/shared/utils/friendStatus';
import { useShellStore } from '@/state/shellStore';
import { activePresence } from '@/test/presenceFixtures';

import type { UserDialogAvatarReleaseStatus } from './userDialogListOptions';
import {
    buildUserDialogListViewData,
    buildUserDialogGroupSummary,
    buildUserDialogProfileSummary,
    buildUserDialogTabs,
    formatUserDialogTabCount
} from './userDialogViewData';

describe('userDialogViewData', () => {
    beforeEach(() => {
        useShellStore.setState({
            dateCulture: 'en-gb',
            dateIsoFormat: true,
            dateHour12: false
        });
    });

    it('builds the tabs available for the viewed user', () => {
        const otherUserTabs = buildUserDialogTabs({
            isCurrentUser: false,
            currentUserHasSharedConnectionsOptOut: false
        });
        const currentUserTabs = buildUserDialogTabs({
            isCurrentUser: true,
            currentUserHasSharedConnectionsOptOut: false
        });

        expect(otherUserTabs.map((tab) => tab.value)).toEqual([
            'info',
            'instance-history',
            'feed',
            'mutual',
            'groups',
            'worlds',
            'favorite-worlds',
            'avatars',
            'activity',
            'json'
        ]);
        expect(currentUserTabs.map((tab) => tab.value)).toEqual([
            'info',
            'instance-history',
            'groups',
            'worlds',
            'avatars',
            'json'
        ]);
    });

    it('prepares visible list rows from remote data, search, and sort choices', () => {
        const viewData = buildUserDialogListViewData({
            loadedTabs: {},
            profile: {
                groups: [{ id: 'grp_profile', name: 'Profile Group' }],
                worlds: [
                    { id: 'wrld_tree', name: 'Treehouse' },
                    { id: 'wrld_club', name: 'Club' }
                ],
                favoriteWorlds: [
                    { id: 'wrld_profile_fav', name: 'Profile Favorite' }
                ],
                avatars: [{ id: 'avtr_profile', name: 'Profile Avatar' }],
                bioLinks: ['https://example.test/profile']
            },
            remoteData: {
                groups: [
                    { id: 'grp_beta', name: 'Beta Group', memberCount: 2 },
                    { id: 'grp_alpha', name: 'Alpha Group', memberCount: 3 }
                ],
                mutual: [
                    { id: 'usr_alice', displayName: 'Alice' },
                    { id: 'usr_bob', displayName: 'Bob' }
                ],
                favoriteWorlds: [
                    { id: 'wrld_remote_fav', name: 'Remote Favorite' },
                    { id: 'wrld_other', name: 'Other World' }
                ],
                avatars: [
                    { id: 'avtr_z', name: 'Zulu', releaseStatus: 'private' },
                    { id: 'avtr_a', name: 'Alpha', releaseStatus: 'public' },
                    { id: 'avtr_b', name: 'Beta', releaseStatus: 'public' }
                ]
            },
            remoteStatus: {
                groups: 'ready',
                mutual: 'ready',
                'favorite-worlds': 'ready',
                avatars: 'ready'
            },
            friendsById: {
                usr_alice: {
                    id: 'usr_alice',
                    displayName: 'Alice Cached',
                    $friendNumber: 2
                }
            },
            search: {
                mutual: 'alice',
                groups: 'beta',
                worlds: 'tree',
                favoriteWorlds: 'remote',
                avatars: ''
            },
            mutualSort: 'alphabetical',
            groupSort: 'inGame',
            isCurrentUser: false,
            inGameGroupOrder: ['grp_beta'],
            effectiveAvatarReleaseStatus: 'public',
            avatarSort: 'name',
            currentUserHasSharedConnectionsOptOut: false
        });

        expect(viewData.effectiveGroupSort).toBe('alphabetical');
        expect(viewData.sortedProfileGroups.map((group) => group.id)).toEqual([
            'grp_alpha',
            'grp_beta'
        ]);
        expect(viewData.filteredProfileGroups.map((group) => group.id)).toEqual(
            ['grp_beta']
        );
        expect(
            viewData.visibleMutualFriends.map((friend) => friend.displayName)
        ).toEqual(['Alice']);
        expect(viewData.filteredProfileWorlds.map((world) => world.id)).toEqual(
            ['wrld_tree']
        );
        expect(
            viewData.filteredFavoriteWorlds.map((world) => world.id)
        ).toEqual(['wrld_remote_fav']);
        expect(
            viewData.visibleProfileAvatars.map((avatar) => avatar.id)
        ).toEqual(['avtr_a', 'avtr_b']);
        expect(viewData.bioLinks).toEqual(['https://example.test/profile']);
        expect(viewData.groupSearchActive).toBe(true);
    });

    it('keeps current-user avatar release filters predictable for all and private views', () => {
        const buildAvatarView = (
            effectiveAvatarReleaseStatus: UserDialogAvatarReleaseStatus
        ) =>
            buildUserDialogListViewData({
                loadedTabs: {},
                profile: {},
                remoteData: {
                    avatars: [
                        {
                            id: 'avtr_private',
                            name: 'Private Avatar',
                            releaseStatus: 'private'
                        },
                        {
                            id: 'avtr_public',
                            name: 'Public Avatar',
                            releaseStatus: 'public'
                        }
                    ]
                },
                remoteStatus: {
                    avatars: 'ready'
                },
                friendsById: {},
                search: {
                    mutual: '',
                    groups: '',
                    worlds: '',
                    favoriteWorlds: '',
                    avatars: ''
                },
                mutualSort: 'alphabetical',
                groupSort: 'inGame',
                isCurrentUser: true,
                inGameGroupOrder: [],
                effectiveAvatarReleaseStatus,
                avatarSort: 'name',
                currentUserHasSharedConnectionsOptOut: false
            });

        expect(
            buildAvatarView('all').visibleProfileAvatars.map(
                (avatar) => avatar.id
            )
        ).toEqual(['avtr_private', 'avtr_public']);
        expect(
            buildAvatarView('private').visibleProfileAvatars.map(
                (avatar) => avatar.id
            )
        ).toEqual(['avtr_private']);
    });

    it('summarizes profile stats, group sections, languages, and previous names for display', () => {
        const summary = buildUserDialogProfileSummary({
            profile: {
                id: 'usr_me',
                $presence: activePresence(),
                status: 'join me',
                previousDisplayNames: [{ displayName: 'Profile Name' }],
                tags: ['language_jpn'],
                $friendNumber: 42,
                mutualFriendCount: 4,
                last_activity: '2026-01-03T04:05:06',
                timeSpent: 2000,
                joinCount: 8
            },
            userStats: {
                timeSpent: 3000,
                lastSeen: '2026-01-02T03:04:05',
                joinCount: 9,
                previousDisplayNames: [
                    {
                        displayName: 'Old Name',
                        updated_at: '2026-01-02T03:04:05'
                    }
                ]
            },
            mutualFriends: [{ id: 'usr_one' }, { id: 'usr_two' }],
            isCurrentUser: true,
            vrchatConfigConstants: {
                GROUPS: {
                    MAX_OWNED: 3,
                    MAX_JOINED: 5,
                    MAX_JOINED_PLUS: 10
                }
            },
            currentUserSnapshot: {
                tags: ['system_supporter']
            }
        });

        expect(summary.previousDisplayNames).toEqual([
            { displayName: 'Old Name', updated_at: '2026-01-02T03:04:05' },
            { displayName: 'Profile Name', updated_at: '' }
        ]);
        expect(summary.previousDisplayNamesTitle).toBe(
            'Old Name - 2026-01-02 03:04:05\nProfile Name'
        );
        expect(summary.statusStateText).toBe('active / join me');
        expect(summary.userTimeSpent).toBe(3000);
        expect(summary.userJoinCount).toBe(9);
        expect(summary.lastSeen).toBe('2026-01-02T03:04:05');
        expect(summary.profileLanguages).toEqual([
            { key: 'jpn', value: '日本語' }
        ]);
        expect(summary.mutualFriendCount).toBe(4);
        expect(summary.friendNumber).toBe(42);
        expect(summary.presenceActivityAt).toBe('2026-01-03T04:05:06');
        expect(summary.relationshipHistory).toEqual([]);
    });

    it('shows the chosen status of a non-friend that VRChat reports as offline', () => {
        const summarize = (profile: Record<string, unknown>) =>
            buildUserDialogProfileSummary({
                profile: {
                    id: 'usr_other',
                    isFriend: false,
                    $presence: { kind: 'offline', sinceMs: null },
                    ...profile
                },
                userStats: {},
                isCurrentUser: false,
                vrchatConfigConstants: {},
                currentUserSnapshot: null
            });

        const online = summarize({ status: 'ask me' });
        expect(online.statusStateText).toBe('ask me');
        expect(online.statusDotClassName).toBe(
            SOLID_USER_STATUS_DOT_CLASS_NAMES['ask me']
        );
        for (const profile of [
            { status: 'offline' },
            { status: 'ask me', isFriend: true }
        ]) {
            expect(summarize(profile).statusDotClassName).toBe(
                SOLID_USER_STATUS_DOT_CLASS_NAMES.offline
            );
        }
    });

    it('splits own, mutual and remaining groups with their limits', () => {
        const groupSummary = buildUserDialogGroupSummary({
            profile: { id: 'usr_me' },
            sortedProfileGroups: [
                { id: 'grp_owned', name: 'Owned', ownerId: 'usr_me' },
                { id: 'grp_mutual', name: 'Mutual', mutualGroup: true },
                { id: 'grp_regular', name: 'Regular' }
            ],
            isCurrentUser: true,
            vrchatConfigConstants: {
                GROUPS: {
                    MAX_OWNED: 3,
                    MAX_JOINED: 5,
                    MAX_JOINED_PLUS: 10
                }
            },
            currentUserSnapshot: {
                tags: ['system_supporter']
            }
        });

        expect(
            groupSummary.userGroupSections.ownGroups.map((group) => group.id)
        ).toEqual(['grp_owned']);
        expect(groupSummary.userGroupSections.mutualGroups).toEqual([]);
        expect(
            groupSummary.userGroupSections.remainingGroups.map(
                (group) => group.id
            )
        ).toEqual(['grp_mutual', 'grp_regular']);
        expect(groupSummary.ownGroupCountText).toBe('1/3');
        expect(groupSummary.remainingGroupCountText).toBe('2/10');
    });

    it('keeps a known zero tab count and drops counts that could not be loaded', () => {
        expect(formatUserDialogTabCount('favorite-worlds', 0)).toEqual({
            text: '0',
            isZero: true
        });
        expect(formatUserDialogTabCount('groups', 73)).toEqual({
            text: '73',
            isZero: false
        });
        expect(formatUserDialogTabCount('avatars', undefined)).toBeNull();
        expect(formatUserDialogTabCount('groups', null)).toBeNull();
    });

    it('shows only plain group counts on another user profile', () => {
        const groupSummary = buildUserDialogGroupSummary({
            profile: { id: 'usr_other' },
            sortedProfileGroups: [
                { id: 'grp_owned', name: 'Owned', ownerId: 'usr_other' },
                { id: 'grp_regular', name: 'Regular' }
            ],
            isCurrentUser: false,
            vrchatConfigConstants: {
                GROUPS: {
                    MAX_OWNED: 5,
                    MAX_JOINED: 100,
                    MAX_JOINED_PLUS: 200
                }
            },
            currentUserSnapshot: null
        });

        expect(groupSummary.ownGroupCountText).toBe('1');
        expect(groupSummary.remainingGroupCountText).toBe('1');
    });

    it('merges current-user API history with locally observed names', () => {
        const summary = buildUserDialogProfileSummary({
            profile: {
                id: 'usr_me',
                displayName: 'Current Name'
            },
            userStats: {
                previousDisplayNames: [
                    {
                        displayName: 'API Recent Name',
                        updated_at: '2026-07-19T00:00:00.000Z'
                    }
                ]
            },
            isCurrentUser: true,
            vrchatConfigConstants: {},
            currentUserSnapshot: {
                pastDisplayNames: [
                    {
                        displayName: 'API Recent Name',
                        updated_at: '2026-07-20T15:02:17.251Z'
                    },
                    {
                        displayName: 'API Older Name',
                        updated_at: '2025-10-20T16:34:53.541Z'
                    },
                    {
                        displayName: 'Current Name',
                        updated_at: '2026-07-21T00:00:00.000Z'
                    }
                ]
            }
        });

        expect(summary.previousDisplayNames).toEqual([
            {
                displayName: 'API Recent Name',
                updated_at: '2026-07-20T15:02:17.251Z'
            },
            {
                displayName: 'API Older Name',
                updated_at: '2025-10-20T16:34:53.541Z'
            }
        ]);
    });
});
