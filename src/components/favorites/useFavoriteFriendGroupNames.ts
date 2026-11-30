import type { FavoriteStore } from '@/domain/favorites/types';
import { useFavoriteStore } from '@/state/favoriteStore';

export function favoriteFriendGroupNames(
    state: Pick<
        FavoriteStore,
        | 'favoriteFriendGroups'
        | 'localFriendFavoriteGroups'
        | 'localFriendFavorites'
        | 'remoteFavoritesByObjectId'
    >,
    userId: string
): string {
    const normalizedUserId = userId.trim();
    if (!normalizedUserId) {
        return '';
    }
    const names: string[] = [];
    const remoteGroupKey =
        state.remoteFavoritesByObjectId[normalizedUserId]?.$groupKey;
    if (remoteGroupKey) {
        const group = state.favoriteFriendGroups.find(
            (item) => item.key === remoteGroupKey
        );
        const name = String(group?.displayName || group?.name || '').trim();
        if (name) {
            names.push(name);
        }
    }
    for (const group of state.localFriendFavoriteGroups) {
        if (
            state.localFriendFavorites[String(group.id)]?.includes(
                normalizedUserId
            )
        ) {
            names.push(group.name);
        }
    }
    return names.join(', ');
}

export function useFavoriteFriendGroupNames(userId: string | undefined) {
    return useFavoriteStore((state) =>
        favoriteFriendGroupNames(state, userId ?? '')
    );
}
