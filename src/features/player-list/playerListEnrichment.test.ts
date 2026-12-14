import { describe, expect, it } from 'vitest';

import { enrichPlayerListRows } from './playerListEnrichment';

describe('enrichPlayerListRows', () => {
    it('derives the current user trust level from raw auth tags', () => {
        const [row] = enrichPlayerListRows({
            clockNow: Date.parse('2026-05-01T00:00:00.000Z'),
            context: {},
            currentUserId: 'usr_self',
            currentUserSnapshot: {
                id: 'usr_self',
                displayName: 'Current User',
                tags: ['system_trust_veteran'],
                developerType: 'none'
            },
            favoriteFriendIds: new Set(),
            friendsById: {},
            playerSourceRows: [
                { userId: 'usr_self', displayName: 'Current User' }
            ]
        });

        expect(row.isCurrentUser).toBe(true);
        expect(row.trustLevel).toBe('Trusted User');
        expect(row.trustClass).toBe('x-tag-veteran');
        expect(row.trustSortNum).toBe(5);
    });

    it('marks only adult age verification as 18+', () => {
        const rows = enrichPlayerListRows({
            clockNow: Date.parse('2026-05-01T00:00:00.000Z'),
            context: {},
            currentUserId: 'usr_self',
            currentUserSnapshot: null,
            favoriteFriendIds: new Set(),
            friendsById: {},
            playerSourceRows: [
                { userId: 'usr_adult', displayName: 'Adult' },
                { userId: 'usr_minor', displayName: 'Minor' }
            ],
            profilesByUserId: {
                usr_adult: {
                    id: 'usr_adult',
                    ageVerified: true,
                    ageVerificationStatus: '18+'
                },
                usr_minor: {
                    id: 'usr_minor',
                    ageVerified: true,
                    ageVerificationStatus: 'verified'
                }
            }
        });

        expect(rows.map((row) => row.ageVerified)).toEqual([true, false]);
    });

    it('uses full profile fields while keeping fresher friend presence fields', () => {
        const [row] = enrichPlayerListRows({
            clockNow: Date.parse('2026-05-01T00:00:00.000Z'),
            context: {
                location: 'wrld_live:123',
                worldName: 'Live World'
            },
            currentUserId: 'usr_self',
            currentUserSnapshot: null,
            favoriteFriendIds: new Set(),
            friendsById: {
                usr_friend: {
                    id: 'usr_friend',
                    displayName: 'Friend',
                    status: 'join me',
                    statusDescription: 'Friend presence',
                    location: 'wrld_live:123',
                    bioLinks: []
                }
            },
            languageOptionsMap: new Map([
                ['jpn', { key: 'jpn', value: 'Japanese' }]
            ]),
            moderationByUserId: {},
            playerSourceRows: [
                {
                    userId: 'usr_friend',
                    displayName: 'Friend',
                    joinedAt: '2026-05-01T00:00:00.000Z'
                }
            ],
            profilesByUserId: {
                usr_friend: {
                    id: 'usr_friend',
                    displayName: 'Friend',
                    status: 'active',
                    statusDescription: 'Profile presence',
                    bioLinks: ['https://example.test/profile'],
                    tags: ['system_trust_trusted', 'language_jpn'],
                    $trustLevel: 'Known User',
                    $trustClass: 'x-tag-trusted',
                    $platform: 'standalonewindows',
                    last_platform: 'standalonewindows'
                }
            }
        });

        expect(row.status).toBe('join me');
        expect(row.statusDescription).toBe('Friend presence');
        expect(row.bioLinks).toEqual(['https://example.test/profile']);
        expect(row.languages).toEqual([{ key: 'jpn', value: 'Japanese' }]);
        expect(row.platformLabel).toBe('PC');
        expect(row.trustLevel).toBe('Known User');
    });

    it('shows stored profile bio links for friends whose user data has none', () => {
        const [friendRow, strangerRow] = enrichPlayerListRows({
            bioLinksByUserId: new Map([
                ['usr_friend', ['https://x.com/friend']]
            ]),
            clockNow: Date.parse('2026-05-01T00:00:00.000Z'),
            context: { location: 'wrld_live:123' },
            currentUserId: 'usr_self',
            currentUserSnapshot: null,
            favoriteFriendIds: new Set(),
            friendsById: {
                usr_friend: { id: 'usr_friend', displayName: 'Friend' }
            },
            playerSourceRows: [
                { userId: 'usr_friend', displayName: 'Friend' },
                { userId: 'usr_stranger', displayName: 'Stranger' }
            ],
            profilesByUserId: {
                usr_friend: { id: 'usr_friend', displayName: 'Friend' },
                usr_stranger: { id: 'usr_stranger', displayName: 'Stranger' }
            }
        });

        expect(friendRow.bioLinks).toEqual(['https://x.com/friend']);
        expect(strangerRow.bioLinks).toEqual([]);
    });

    it('summarizes local block and mute moderation for display emphasis', () => {
        const rows = enrichPlayerListRows({
            clockNow: Date.parse('2026-05-01T00:00:00.000Z'),
            context: {},
            currentUserId: 'usr_self',
            currentUserSnapshot: null,
            favoriteFriendIds: new Set(),
            friendsById: {},
            moderationByUserId: {
                usr_blocked: {
                    userId: 'usr_blocked',
                    block: true,
                    mute: false
                },
                usr_muted: {
                    userId: 'usr_muted',
                    block: false,
                    mute: true
                },
                usr_both: {
                    userId: 'usr_both',
                    block: true,
                    mute: true
                }
            },
            playerSourceRows: [
                { userId: 'usr_blocked', displayName: 'Blocked' },
                { userId: 'usr_muted', displayName: 'Muted' },
                { userId: 'usr_both', displayName: 'Both' },
                { id: 'display-only', displayName: 'Display Only' }
            ],
            profilesByUserId: {}
        });

        expect(rows[0].moderationSeverity).toBe('blocked');
        expect(rows[1].moderationSeverity).toBe('muted');
        expect(rows[2].moderationSeverity).toBe('blocked');
        expect(rows[3].moderationSeverity).toBe('');
    });
});
