import { describe, expect, it } from 'vitest';

import { offlinePresence, onlinePresence } from '@/test/presenceFixtures';

import {
    buildWorldDialogDisplayInstanceRows,
    customInstanceDescription,
    friendOnlyWorldInstanceRows,
    instanceRowCreatorUserId,
    worldDialogInstanceViewer
} from './worldDialogInstanceRows';

const anonymousViewer = { ageVerified: false, languages: [] };

describe('worldDialogInstanceRows', () => {
    it('takes the public instance owner from the fetched instance details', () => {
        expect(
            instanceRowCreatorUserId(
                { creatorUserId: '', creatorGroupId: '' },
                {
                    type: 'public',
                    ownerId: 'usr_00000000-0000-0000-0000-000000000001'
                }
            )
        ).toBe('usr_00000000-0000-0000-0000-000000000001');
        expect(
            instanceRowCreatorUserId(
                { creatorUserId: 'usr_listed', creatorGroupId: '' },
                { ownerId: 'usr_00000000-0000-0000-0000-000000000001' }
            )
        ).toBe('usr_listed');
        expect(
            instanceRowCreatorUserId(
                { creatorUserId: '', creatorGroupId: 'grp_team' },
                { ownerId: 'grp_team' }
            )
        ).toBe('');
    });

    it('lists each unlisted friend instance of the world once so its details can be fetched', () => {
        const rows = friendOnlyWorldInstanceRows({
            friendsById: {
                usr_a: {
                    id: 'usr_a',
                    $presence: onlinePresence(
                        'wrld_test:12345~group(grp_owner)~groupAccessType(public)'
                    )
                },
                usr_b: {
                    id: 'usr_b',
                    $presence: onlinePresence(
                        'wrld_test:12345~group(grp_owner)~groupAccessType(public)'
                    )
                },
                usr_listed: {
                    id: 'usr_listed',
                    $presence: onlinePresence('wrld_test:public')
                },
                usr_elsewhere: {
                    id: 'usr_elsewhere',
                    $presence: onlinePresence('wrld_other:12345')
                },
                usr_offline: {
                    id: 'usr_offline',
                    $presence: offlinePresence
                }
            },
            instanceRows: [{ id: 'public', location: 'wrld_test:public' }],
            world: { id: 'wrld_test' }
        });

        expect(rows).toEqual([
            expect.objectContaining({
                id: '12345~group(grp_owner)~groupAccessType(public)',
                location:
                    'wrld_test:12345~group(grp_owner)~groupAccessType(public)',
                users: [],
                creatorGroupId: 'grp_owner',
                creatorUserId: ''
            })
        ]);
    });

    it('shows the friends inside a friend instance that is absent from the searched world profile', () => {
        const friendsById = {
            usr_friend: {
                id: 'usr_friend',
                displayName: 'Friend',
                $presence: onlinePresence(
                    'wrld_test:friends-room~friends(usr_owner)~region(jp)'
                )
            },
            usr_roommate: {
                id: 'usr_roommate',
                displayName: 'Roommate',
                $presence: onlinePresence(
                    'wrld_test:friends-room~friends(usr_owner)~region(jp)'
                )
            },
            usr_other_world: {
                id: 'usr_other_world',
                displayName: 'Elsewhere',
                $presence: onlinePresence(
                    'wrld_other:friends-room~friends(usr_owner)'
                )
            }
        };
        const world = { id: 'wrld_test', capacity: 40 };
        const listedInstanceRows = [
            {
                id: 'public',
                location: 'wrld_test:public',
                occupants: 1,
                users: []
            }
        ];
        const result = buildWorldDialogDisplayInstanceRows({
            creatorGroupsById: {},
            currentInstanceDetails: {},
            friendsById,
            instanceRows: [
                ...listedInstanceRows,
                ...friendOnlyWorldInstanceRows({
                    friendsById,
                    instanceRows: listedInstanceRows,
                    world
                })
            ],
            viewer: anonymousViewer,
            isInstanceLocation: false,
            normalizedWorldId: 'wrld_test',
            world
        });

        expect(result.displayInstanceRows).toHaveLength(2);
        expect(result.displayInstanceRows[0]).toMatchObject({
            id: 'friends-room~friends(usr_owner)~region(jp)',
            location: 'wrld_test:friends-room~friends(usr_owner)~region(jp)',
            creatorUserId: 'usr_owner'
        });
        expect(
            result.displayInstanceRows[0].users.map((user) => user.id)
        ).toEqual(['usr_friend', 'usr_roommate']);
    });

    it('lists the current instance first, then instances with more friends', () => {
        const friendIn = (id: string, location: string) => ({
            id,
            displayName: id,
            $presence: onlinePresence(location)
        });
        const result = buildWorldDialogDisplayInstanceRows({
            creatorGroupsById: {},
            currentInstanceDetails: {},
            currentLocation: 'wrld_test:current',
            friendsById: {
                usr_a: friendIn('usr_a', 'wrld_test:two'),
                usr_b: friendIn('usr_b', 'wrld_test:two'),
                usr_c: friendIn('usr_c', 'wrld_test:one')
            },
            instanceRows: [
                { id: 'empty', location: 'wrld_test:empty', users: [] },
                { id: 'one', location: 'wrld_test:one', users: [] },
                { id: 'current', location: 'wrld_test:current', users: [] },
                { id: 'quiet', location: 'wrld_test:quiet', users: [] },
                { id: 'two', location: 'wrld_test:two', users: [] }
            ],
            viewer: anonymousViewer,
            isInstanceLocation: false,
            normalizedWorldId: 'wrld_test',
            world: { id: 'wrld_test', capacity: 40 }
        });

        expect(
            result.displayInstanceRows.map((instance) => instance.id)
        ).toEqual(['current', 'two', 'one', 'empty', 'quiet']);
    });

    it.each([
        {
            state: 'its details have not loaded',
            opened: '999',
            details: {}
        },
        {
            state: 'it is missing from the public list',
            opened: '999~hidden(usr_owner)',
            details: { instance: { n_users: 3 } }
        },
        {
            state: 'it is listed with fewer players',
            opened: 'quiet',
            details: {}
        }
    ])('lists the opened instance first when $state', ({ opened, details }) => {
        const location = `wrld_test:${opened}`;
        const result = buildWorldDialogDisplayInstanceRows({
            creatorGroupsById: {},
            currentInstanceDetails: { location, ...details },
            currentLocation: 'wrld_test:current',
            friendsById: {
                usr_friend: {
                    id: 'usr_friend',
                    $presence: onlinePresence('wrld_test:friend')
                }
            },
            instanceRows: [
                { id: 'busy', location: 'wrld_test:busy', n_users: 20 },
                { id: 'quiet', location: 'wrld_test:quiet', n_users: 1 },
                { id: 'friend', location: 'wrld_test:friend', n_users: 5 },
                { id: 'current', location: 'wrld_test:current', n_users: 5 }
            ],
            viewer: anonymousViewer,
            isInstanceLocation: true,
            normalizedWorldId: location,
            world: { id: 'wrld_test', capacity: 40 }
        });

        expect(
            result.displayInstanceRows.map((instance) => instance.id)
        ).toEqual([
            opened,
            ...['current', 'friend', 'busy', 'quiet'].filter(
                (id) => id !== opened
            )
        ]);
    });

    it('does not mark the opened instance as current without a local location', () => {
        const result = buildWorldDialogDisplayInstanceRows({
            creatorGroupsById: {},
            currentInstanceDetails: {},
            currentLocation: '',
            friendsById: {},
            instanceRows: [
                {
                    id: '123',
                    location: 'wrld_test:123',
                    users: []
                }
            ],
            viewer: anonymousViewer,
            isInstanceLocation: true,
            normalizedWorldId: 'wrld_test:123',
            world: { id: 'wrld_test', capacity: 40 }
        });

        expect(result.displayInstanceRows[0]?.isCurrentInstance).toBe(false);
    });

    it('injects live current instance details and merges friends in the same instance', () => {
        const result = buildWorldDialogDisplayInstanceRows({
            creatorGroupsById: {
                grp_live: {
                    id: 'grp_live',
                    name: 'Live Group',
                    iconUrl: 'https://images.example/group.png'
                }
            },
            currentInstanceDetails: {
                location:
                    'wrld_test:live~group(grp_live)~groupAccessType(public)',
                instance: {
                    id: 'live~group(grp_live)~groupAccessType(public)',
                    userCount: 2,
                    capacity: 12,
                    groupId: 'grp_live',
                    users: [{ id: 'usr_inside', displayName: 'Inside' }]
                },
                ownerGroup: {
                    id: 'grp_live',
                    name: 'Runtime Group'
                }
            },
            currentLocation:
                'wrld_test:live~group(grp_live)~groupAccessType(public)&shortName=live-short',
            friendsById: {
                usr_friend: {
                    id: 'usr_friend',
                    displayName: 'Friend',
                    $presence: onlinePresence(
                        'wrld_test:live~group(grp_live)~groupAccessType(public)'
                    )
                },
                usr_elsewhere: {
                    id: 'usr_elsewhere',
                    displayName: 'Elsewhere',
                    $presence: onlinePresence('wrld_other:1')
                }
            },
            instanceRows: [
                {
                    id: 'public',
                    location: 'wrld_test:public',
                    occupants: 1,
                    users: []
                }
            ],
            viewer: anonymousViewer,
            isInstanceLocation: true,
            normalizedWorldId:
                'wrld_test:live~group(grp_live)~groupAccessType(public)',
            world: {
                id: 'wrld_test',
                capacity: 40
            },
            worldDialogShortName: 'live-short'
        });

        expect(result.creatorGroupKey).toBe('grp_live');
        expect(result.displayInstanceRows[0]).toMatchObject({
            id: 'live~group(grp_live)~groupAccessType(public)',
            location: 'wrld_test:live~group(grp_live)~groupAccessType(public)',
            shortName: 'live-short',
            occupants: 2,
            playerCount: 2,
            capacity: 12,
            creatorGroupId: 'grp_live',
            creatorGroup: {
                id: 'grp_live',
                name: 'Live Group'
            },
            isCurrentInstance: true
        });
        expect(
            result.displayInstanceRows[0].users.map((user) => user.id)
        ).toEqual(['usr_inside', 'usr_friend']);
        expect(result.displayInstanceRows[1]).toMatchObject({
            id: 'public',
            location: 'wrld_test:public',
            isCurrentInstance: false
        });
    });

    it.each([
        { userCount: 1, expected: ['usr_owner', 'usr_left', 'usr_observed'] },
        { userCount: 0, expected: ['usr_observed'] }
    ])(
        'lists the players VRChat reports only while its live count is above zero ($userCount)',
        ({ userCount, expected }) => {
            const location = 'wrld_test:live~hidden(usr_owner)~region(jp)';
            const result = buildWorldDialogDisplayInstanceRows({
                creatorGroupsById: {},
                currentInstanceDetails: {
                    location,
                    instance: {
                        n_users: 2,
                        userCount,
                        users: [
                            { id: 'usr_owner', displayName: 'Owner' },
                            { id: 'usr_left', displayName: 'Left' }
                        ]
                    },
                    playerSnapshot: {
                        players: [
                            { userId: 'usr_observed', displayName: 'Observed' }
                        ]
                    }
                },
                friendsById: {
                    usr_left: {
                        id: 'usr_left',
                        displayName: 'Left',
                        $presence: onlinePresence('private')
                    }
                },
                instanceRows: [],
                viewer: anonymousViewer,
                isInstanceLocation: true,
                normalizedWorldId: location,
                world: { id: 'wrld_test', capacity: 16 }
            });

            expect(
                result.displayInstanceRows[0].users.map((user) => user.id)
            ).toEqual(expected);
        }
    );

    it('dedupes a player snapshot row against a friend row for the same user', () => {
        const result = buildWorldDialogDisplayInstanceRows({
            creatorGroupsById: {},
            currentInstanceDetails: {
                location:
                    'wrld_test:live~group(grp_live)~groupAccessType(public)',
                instance: {
                    id: 'live~group(grp_live)~groupAccessType(public)',
                    userCount: 1,
                    capacity: 12,
                    groupId: 'grp_live'
                },
                playerSnapshot: {
                    context: { playerCount: 1 },
                    players: [
                        {
                            id: 'id:usr_dup',
                            userId: 'usr_dup',
                            displayName: 'Dup',
                            joinedAt: '2024-01-01T00:00:00Z'
                        }
                    ]
                }
            },
            friendsById: {
                usr_dup: {
                    id: 'usr_dup',
                    displayName: 'Dup',
                    $presence: onlinePresence(
                        'wrld_test:live~group(grp_live)~groupAccessType(public)'
                    )
                }
            },
            instanceRows: [],
            viewer: anonymousViewer,
            isInstanceLocation: true,
            normalizedWorldId:
                'wrld_test:live~group(grp_live)~groupAccessType(public)',
            world: {
                id: 'wrld_test',
                capacity: 40
            }
        });

        const users = result.displayInstanceRows[0].users;
        expect(users).toHaveLength(1);
        expect(users[0]).toMatchObject({
            id: 'usr_dup',
            userId: 'usr_dup',
            joinedAt: '2024-01-01T00:00:00Z'
        });
        expect(users[0].$location_at).toBeUndefined();
    });

    it('restores name-only Busy and Ask Me friends in the current instance', () => {
        const location =
            'wrld_test:live~group(grp_live)~groupAccessType(public)';
        const result = buildWorldDialogDisplayInstanceRows({
            creatorGroupsById: {},
            currentInstanceDetails: {
                location,
                instance: {
                    id: 'live~group(grp_live)~groupAccessType(public)',
                    groupId: 'grp_live'
                },
                playerSnapshot: {
                    context: { playerCount: 2 },
                    players: [
                        { userId: '', displayName: 'Busy Friend' },
                        { userId: '', displayName: 'Ask Friend' }
                    ]
                }
            },
            friendsById: {
                usr_busy: {
                    id: 'usr_busy',
                    displayName: 'Busy Friend',
                    status: 'busy',
                    $presence: onlinePresence('private')
                },
                usr_ask: {
                    id: 'usr_ask',
                    displayName: 'Ask Friend',
                    status: 'ask me',
                    $presence: onlinePresence('private')
                }
            },
            instanceRows: [],
            viewer: anonymousViewer,
            isInstanceLocation: true,
            normalizedWorldId: location,
            world: {
                id: 'wrld_test',
                capacity: 40
            }
        });

        expect(
            result.displayInstanceRows[0].users.map((user) => user.id)
        ).toEqual(['usr_busy', 'usr_ask']);
    });

    it('removes an offline friend from stale instance and player snapshots', () => {
        const location = 'wrld_test:live';
        const result = buildWorldDialogDisplayInstanceRows({
            creatorGroupsById: {},
            currentInstanceDetails: {
                location,
                instance: {
                    id: 'live',
                    users: [
                        { id: 'usr_departed', displayName: 'Departed Friend' }
                    ]
                },
                playerSnapshot: {
                    context: { playerCount: 1 },
                    players: [
                        { id: 'usr_departed', displayName: 'Departed Friend' }
                    ]
                }
            },
            currentLocation: location,
            friendsById: {
                usr_departed: {
                    id: 'usr_departed',
                    $presence: offlinePresence
                }
            },
            instanceRows: [],
            viewer: anonymousViewer,
            isInstanceLocation: true,
            normalizedWorldId: location,
            world: { id: 'wrld_test', capacity: 40 }
        });

        expect(result.displayInstanceRows[0].users).toEqual([]);
    });

    it('drops a friend from a stale instance row after they move elsewhere', () => {
        const result = buildWorldDialogDisplayInstanceRows({
            creatorGroupsById: {},
            currentInstanceDetails: {},
            currentLocation: 'wrld_current:123',
            friendsById: {
                usr_departed: {
                    id: 'usr_departed',
                    $presence: onlinePresence('wrld_elsewhere:456')
                }
            },
            instanceRows: [
                {
                    id: '123',
                    location: 'wrld_current:123',
                    users: [
                        { id: 'usr_departed', displayName: 'Departed Friend' }
                    ]
                }
            ],
            viewer: anonymousViewer,
            isInstanceLocation: true,
            normalizedWorldId: 'wrld_current:123',
            world: { id: 'wrld_current', capacity: 40 }
        });

        expect(result.displayInstanceRows[0].users).toEqual([]);
    });

    it('ranks joinable instances in the viewer language by listed population', () => {
        const result = buildWorldDialogDisplayInstanceRows({
            creatorGroupsById: {},
            currentInstanceDetails: {},
            friendsById: {},
            instanceRows: [
                {
                    id: 'small-en',
                    location: 'wrld_test:small-en',
                    n_users: 3,
                    languageRatio: { en: 1 },
                    users: []
                },
                {
                    id: 'big-en',
                    location: 'wrld_test:big-en',
                    n_users: 20,
                    languageRatio: { en: 0.9, ja: 0.1 },
                    users: []
                },
                {
                    id: 'mixed-ja',
                    location: 'wrld_test:mixed-ja',
                    n_users: 5,
                    languageRatio: { en: 0.6, ja: 0.4 },
                    users: []
                },
                {
                    id: 'zh',
                    location: 'wrld_test:zh',
                    n_users: 4,
                    languageRatio: { 'zh-CN': 0.75, en: 0.25 },
                    users: []
                },
                {
                    id: 'adult',
                    location: 'wrld_test:adult~ageGate',
                    n_users: 30,
                    languageRatio: { 'zh-CN': 1 },
                    users: []
                },
                {
                    id: 'full',
                    location: 'wrld_test:full',
                    n_users: 40,
                    languageRatio: { 'zh-CN': 1 },
                    users: []
                },
                {
                    id: 'unknown',
                    location: 'wrld_test:unknown',
                    n_users: 2,
                    users: []
                }
            ],
            isInstanceLocation: false,
            normalizedWorldId: 'wrld_test',
            viewer: worldDialogInstanceViewer({
                tags: ['system_trust_known', 'language_zho', 'language_jpn']
            }),
            world: { id: 'wrld_test', capacity: 40 }
        });

        expect(
            result.displayInstanceRows.map((instance) => instance.id)
        ).toEqual([
            'zh',
            'big-en',
            'mixed-ja',
            'small-en',
            'unknown',
            'full',
            'adult'
        ]);
    });

    it('keeps age-gated instances in place for an age-verified viewer', () => {
        const result = buildWorldDialogDisplayInstanceRows({
            creatorGroupsById: {},
            currentInstanceDetails: {},
            friendsById: {},
            instanceRows: [
                {
                    id: 'quiet',
                    location: 'wrld_test:quiet',
                    n_users: 2,
                    users: []
                },
                {
                    id: 'adult',
                    location: 'wrld_test:adult~ageGate',
                    n_users: 12,
                    users: []
                }
            ],
            isInstanceLocation: false,
            normalizedWorldId: 'wrld_test',
            viewer: worldDialogInstanceViewer({ ageVerified: true }),
            world: { id: 'wrld_test', capacity: 40 }
        });

        expect(
            result.displayInstanceRows.map((instance) => instance.id)
        ).toEqual(['adult', 'quiet']);
    });
});

describe('customInstanceDescription', () => {
    const worldDescription =
        "The scene was recreated from <Some Nights> by Noa-. This map holds many memories for me. Unfortunately, when Noa deleted their account, all their works disappeared along with it. Though I'll never understand why they made that choice, I'll keep this.";

    it('hides the truncated copy of the world description VRChat stores on instances', () => {
        expect(
            customInstanceDescription(
                "The scene was recreated from ≺Some Nights≻ by Noa-․ This map holds many memories for me․ Unfortunately‚ when Noa deleted their account‚ all their works disappeared along with it․ Though I'll never und",
                worldDescription
            )
        ).toBe('');
    });

    it('keeps a description the host wrote, with VRChat symbols restored', () => {
        expect(
            customInstanceDescription(
                'Chill and sleepǃ Mics off after 2am․',
                worldDescription
            )
        ).toBe('Chill and sleep! Mics off after 2am.');
    });
});
