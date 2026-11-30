import { describe, expect, it } from 'vitest';

import { favoriteFriendGroupNames } from './useFavoriteFriendGroupNames';

describe('favoriteFriendGroupNames', () => {
    const state = {
        favoriteFriendGroups: [
            { key: 'friend:group_0', name: 'group_0', displayName: 'Best' }
        ],
        localFriendFavoriteGroups: [
            {
                id: 1,
                kind: 'friend' as const,
                name: 'Event Cast',
                shared: false
            },
            { id: 2, kind: 'friend' as const, name: 'Watch', shared: false }
        ],
        localFriendFavorites: {
            '1': ['usr_friend', 'usr_stranger'],
            '2': ['usr_stranger']
        },
        remoteFavoritesByObjectId: {
            usr_friend: { $groupKey: 'friend:group_0' }
        }
    };

    it('lists the VRChat group before the local groups a user is in', () => {
        expect(favoriteFriendGroupNames(state, 'usr_friend')).toBe(
            'Best, Event Cast'
        );
    });

    it('names every local group a non-friend is in', () => {
        expect(favoriteFriendGroupNames(state, 'usr_stranger')).toBe(
            'Event Cast, Watch'
        );
    });

    it('returns nothing for users outside every group', () => {
        expect(favoriteFriendGroupNames(state, 'usr_other')).toBe('');
        expect(favoriteFriendGroupNames(state, '')).toBe('');
    });
});
