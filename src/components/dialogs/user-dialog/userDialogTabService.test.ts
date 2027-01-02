import { beforeEach, describe, expect, it, vi } from 'vitest';

const { appUserDialogTabCountsGet } = vi.hoisted(() => ({
    appUserDialogTabCountsGet: vi.fn()
}));

vi.mock('@/platform/tauri/bindings', () => ({
    commands: {
        appUserDialogTabCountsGet
    }
}));

import {
    isUserDialogDataTab,
    loadUserDialogTabData,
    loadUserDialogTabCounts,
    userDialogDataKeyForTab,
    type UserDialogRepositories
} from './userDialogTabService';

function repositories(
    overrides: Partial<UserDialogRepositories> = {}
): UserDialogRepositories {
    return {
        avatarSearchProviderRepository: {
            getConfig: async () => ({ enabled: false, selectedProvider: '' }),
            search: async () => ({
                avatars: []
            })
        },
        myAvatarRepository: {
            getMyAvatars: async () => []
        },
        vrchatEconomyRepository: {
            getLicensedAvatars: async () => []
        },
        groupProfileRepository: {
            getUserGroups: async () => []
        },
        userProfileRepository: {
            getAllMutualFriends: async () => ({
                rows: [],
                persisted: false
            })
        },
        vrchatFavoriteRepository: {
            getAllFavoriteGroups: async () => [],
            getAllFavoriteWorlds: async () => []
        },
        worldProfileRepository: {
            getAllWorldsByUser: async () => []
        },
        ...overrides
    };
}

describe('userDialogTabService', () => {
    beforeEach(() => {
        appUserDialogTabCountsGet.mockReset();
    });

    it('recognizes tabs that load remote dialog data', () => {
        expect(isUserDialogDataTab('mutual')).toBe(true);
        expect(isUserDialogDataTab('favorite-worlds')).toBe(true);
        expect(isUserDialogDataTab('info')).toBe(false);
        expect(userDialogDataKeyForTab('favorite-worlds')).toBe(
            'favoriteWorlds'
        );
        expect(userDialogDataKeyForTab('groups')).toBe('groups');
    });

    it('loads tab counts through one backend aggregate without fetching detail rows', async () => {
        appUserDialogTabCountsGet.mockResolvedValue({
            mutualFriends: 7,
            groups: 12,
            worlds: 34,
            favoriteWorlds: 56,
            avatars: 78
        });
        await expect(
            loadUserDialogTabCounts({
                userId: 'usr_target',
                endpoint: 'https://api.example.test',
                currentUserId: 'usr_self',
                effectiveAvatarReleaseStatus: 'public',
                includeMutualFriends: true,
                force: true
            })
        ).resolves.toEqual({
            mutual: 7,
            groups: 12,
            worlds: 34,
            'favorite-worlds': 56,
            avatars: 78
        });
        expect(appUserDialogTabCountsGet).toHaveBeenCalledTimes(1);
        expect(appUserDialogTabCountsGet).toHaveBeenCalledWith({
            userId: 'usr_target',
            avatarReleaseStatus: 'public',
            includeMutualFriends: true,
            force: true
        });
    });

    it('requests mutual friends, groups, and worlds with the viewed user context', async () => {
        const calls: Array<[string, Record<string, string | boolean>]> = [];
        const fakeRepositories = repositories({
            userProfileRepository: {
                getAllMutualFriends: async (params) => {
                    calls.push(['mutual', params]);
                    return { rows: [{ id: 'usr_friend' }], persisted: true };
                }
            },
            groupProfileRepository: {
                getUserGroups: async (params) => {
                    calls.push(['groups', params]);
                    return [{ id: 'grp_one' }];
                }
            },
            worldProfileRepository: {
                getAllWorldsByUser: async (params) => {
                    calls.push(['worlds', params]);
                    return [{ id: 'wrld_one' }];
                }
            }
        });

        await expect(
            loadUserDialogTabData({
                tab: 'mutual',
                userId: 'usr_target',
                endpoint: 'https://api.example.test',
                repositories: fakeRepositories
            })
        ).resolves.toEqual({
            rows: [{ id: 'usr_friend' }],
            favoriteWorldGroups: [],
            mutualGraphUpdated: true
        });
        await expect(
            loadUserDialogTabData({
                tab: 'groups',
                userId: 'usr_target',
                endpoint: 'https://api.example.test',
                repositories: fakeRepositories
            })
        ).resolves.toEqual({
            rows: [{ id: 'grp_one' }],
            favoriteWorldGroups: []
        });
        await expect(
            loadUserDialogTabData({
                tab: 'worlds',
                userId: 'usr_target',
                endpoint: 'https://api.example.test',
                currentUserId: 'usr_self',
                worldSort: 'updated',
                worldOrder: 'descending',
                repositories: fakeRepositories
            })
        ).resolves.toEqual({
            rows: [{ id: 'wrld_one' }],
            favoriteWorldGroups: []
        });

        expect(calls).toEqual([
            [
                'mutual',
                { userId: 'usr_target', endpoint: 'https://api.example.test' }
            ],
            [
                'groups',
                {
                    userId: 'usr_target',
                    endpoint: 'https://api.example.test',
                    force: false
                }
            ],
            [
                'worlds',
                {
                    userId: 'usr_target',
                    endpoint: 'https://api.example.test',
                    sort: 'updated',
                    order: 'descending',
                    releaseStatus: 'public',
                    force: false
                }
            ]
        ]);
    });

    it('passes a refetch on to the group and world repositories', async () => {
        const getUserGroups = vi.fn(async () => []);
        const getAllWorldsByUser = vi.fn(async () => []);
        const fakeRepositories = repositories({
            groupProfileRepository: { getUserGroups },
            worldProfileRepository: { getAllWorldsByUser }
        });

        for (const tab of ['groups', 'worlds'] as const) {
            await loadUserDialogTabData({
                tab,
                userId: 'usr_target',
                refetch: true,
                repositories: fakeRepositories
            });
        }

        expect(getUserGroups).toHaveBeenCalledExactlyOnceWith(
            expect.objectContaining({ userId: 'usr_target', force: true })
        );
        expect(getAllWorldsByUser).toHaveBeenCalledExactlyOnceWith(
            expect.objectContaining({ userId: 'usr_target', force: true })
        );
    });

    it('loads current-user avatars through the My Avatars repository', async () => {
        let request = null;
        const fakeRepositories = repositories({
            myAvatarRepository: {
                getMyAvatars: async (params) => {
                    request = params;
                    return [{ id: 'avtr_private' }];
                }
            }
        });

        await expect(
            loadUserDialogTabData({
                tab: 'avatars',
                userId: 'usr_self',
                currentUserId: 'usr_self',
                currentAvatarId: 'avtr_current',
                previousAvatarSwapTime: 1234,
                endpoint: 'https://api.example.test',
                repositories: fakeRepositories
            })
        ).resolves.toEqual({
            rows: [{ id: 'avtr_private' }],
            favoriteWorldGroups: []
        });

        expect(request).toEqual({
            endpoint: 'https://api.example.test',
            currentUserId: 'usr_self',
            currentAvatarId: 'avtr_current',
            previousAvatarSwapTime: 1234
        });
    });

    it('loads current-user licensed avatars when the licensed filter is selected', async () => {
        let request = null;
        const fakeRepositories = repositories({
            myAvatarRepository: {
                getMyAvatars: async () => [{ id: 'avtr_own' }]
            },
            vrchatEconomyRepository: {
                getLicensedAvatars: async (params) => {
                    request = params;
                    return [{ id: 'avtr_bought' }];
                }
            }
        });

        await expect(
            loadUserDialogTabData({
                tab: 'avatars',
                userId: 'usr_self',
                currentUserId: 'usr_self',
                licensedAvatars: true,
                refetch: true,
                repositories: fakeRepositories
            })
        ).resolves.toEqual({
            rows: [{ id: 'avtr_bought' }],
            favoriteWorldGroups: []
        });
        expect(request).toEqual({ userId: 'usr_self', force: true });
    });

    it('loads another user avatars through the selected search provider', async () => {
        let searchRequest = null;
        const fakeRepositories = repositories({
            avatarSearchProviderRepository: {
                getConfig: async () => ({
                    enabled: true,
                    selectedProvider: 'provider-a'
                }),
                search: async (params) => {
                    searchRequest = params;
                    return {
                        avatars: [
                            { id: 'avtr_target', authorId: 'usr_target' },
                            { id: 'avtr_other', authorId: 'usr_other' }
                        ]
                    };
                }
            }
        });

        await expect(
            loadUserDialogTabData({
                tab: 'avatars',
                userId: 'usr_target',
                currentUserId: 'usr_self',
                repositories: fakeRepositories
            })
        ).resolves.toEqual({
            rows: [{ id: 'avtr_target', authorId: 'usr_target' }],
            favoriteWorldGroups: []
        });
        expect(searchRequest).toEqual({
            provider: 'provider-a',
            query: 'usr_target'
        });

        await expect(
            loadUserDialogTabData({
                tab: 'avatars',
                userId: 'usr_target',
                currentUserId: 'usr_self',
                repositories: repositories()
            })
        ).resolves.toEqual({ rows: [], favoriteWorldGroups: [] });
    });

    it('loads favorite worlds by world favorite group and keeps partial successes', async () => {
        let favoriteGroupRequest = null;
        const favoriteWorldRequests: Array<
            Parameters<
                UserDialogRepositories['vrchatFavoriteRepository']['getAllFavoriteWorlds']
            >[0]
        > = [];
        const fakeRepositories = repositories({
            vrchatFavoriteRepository: {
                getAllFavoriteGroups: async (params) => {
                    favoriteGroupRequest = params;
                    return [
                        {
                            name: 'worlds_a',
                            displayName: 'Worlds A',
                            type: 'world'
                        },
                        {
                            name: 'avatars_a',
                            displayName: 'Avatars A',
                            type: 'avatar'
                        },
                        { name: 'worlds_b', type: 'world' },
                        {
                            name: 'vrcPlusWorlds1',
                            displayName: 'VRC+ Worlds',
                            type: 'vrcPlusWorld'
                        }
                    ];
                },
                getAllFavoriteWorlds: async (params) => {
                    favoriteWorldRequests.push(params);
                    if (params.tag === 'worlds_b') {
                        throw new Error('group unavailable');
                    }
                    if (params.tag === 'vrcPlusWorlds1') {
                        return [{ id: 'wrld_plus', name: 'World Plus' }];
                    }
                    return [{ id: 'wrld_a', name: 'World A' }];
                }
            }
        });

        await expect(
            loadUserDialogTabData({
                tab: 'favorite-worlds',
                userId: 'usr_target',
                endpoint: 'https://api.example.test',
                repositories: fakeRepositories
            })
        ).resolves.toEqual({
            rows: [
                {
                    id: 'wrld_a',
                    name: 'World A',
                    $favoriteGroup: 'Worlds A',
                    $favoriteGroupKey: 'worlds_a'
                },
                {
                    id: 'wrld_plus',
                    name: 'World Plus',
                    $favoriteGroup: 'VRC+ Worlds',
                    $favoriteGroupKey: 'vrcPlusWorlds1'
                }
            ],
            favoriteWorldGroups: [
                { name: 'worlds_a', displayName: 'Worlds A', type: 'world' },
                { name: 'worlds_b', type: 'world' },
                {
                    name: 'vrcPlusWorlds1',
                    displayName: 'VRC+ Worlds',
                    type: 'vrcPlusWorld'
                }
            ]
        });
        expect(favoriteGroupRequest).toEqual({
            endpoint: 'https://api.example.test',
            ownerId: 'usr_target'
        });
        expect(favoriteWorldRequests).toEqual([
            {
                endpoint: 'https://api.example.test',
                ownerId: 'usr_target',
                userId: 'usr_target',
                tag: 'worlds_a'
            },
            {
                endpoint: 'https://api.example.test',
                ownerId: 'usr_target',
                userId: 'usr_target',
                tag: 'worlds_b'
            },
            {
                endpoint: 'https://api.example.test',
                ownerId: 'usr_target',
                userId: 'usr_target',
                tag: 'vrcPlusWorlds1'
            }
        ]);
    });
});
