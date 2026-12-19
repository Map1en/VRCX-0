import { toSearchKey } from '@/services/confusables';
import { normalizeString } from '@/shared/utils/string';

import {
    resolveLocationSummary,
    friendLocationTarget
} from './friendsLocationsRows';

export function matchesFriendLocationSearch(
    friend: Record<string, unknown> | null | undefined,
    searchQuery: string,
    favoriteIds: ReadonlySet<string>
): boolean {
    if (!searchQuery) {
        return true;
    }

    const location = resolveLocationSummary(friend);
    const target = friendLocationTarget(friend);
    const query = searchQuery.trim().toLowerCase();
    if (!query) {
        return true;
    }
    const nameQuery = toSearchKey(query);

    return (
        toSearchKey(String(friend?.displayName || '')).includes(nameQuery) ||
        String(friend?.username || '')
            .toLowerCase()
            .includes(query) ||
        String(friend?.statusDescription || '')
            .toLowerCase()
            .includes(query) ||
        target.worldId.toLowerCase().includes(query) ||
        target.rawLocation.toLowerCase().includes(query) ||
        toSearchKey(String(location.label || '')).includes(nameQuery) ||
        String(location.meta || '')
            .toLowerCase()
            .includes(query) ||
        (query === 'favorite' && favoriteIds.has(normalizeString(friend?.id)))
    );
}
