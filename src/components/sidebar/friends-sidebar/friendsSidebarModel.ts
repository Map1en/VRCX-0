import type { SidebarFriendRecord } from '@/components/friends/friendStatusModel';
import {
    buildSameInstanceFriendGroups,
    type SameInstanceLastLocation
} from '@/domain/friends/sameInstanceFriends';
import { toSearchKey } from '@/services/confusables';
import {
    compareByActiveStatus,
    getFriendsSortFunction,
    stableSortMethods,
    type FriendSortMethod,
    type FriendSortContext
} from '@/shared/utils/friend';
import { getTrustColor, type TrustColorMap } from '@/shared/utils/trustColors';
import { computeTrustLevel } from '@/shared/utils/userTransforms';
import type { FriendLocationTimeEntry } from '@/state/friendLocationTimeStore';

export type SidebarPreferences = {
    isHideFriendsInSameInstance?: boolean;
    isSameInstanceAboveFavorites?: boolean;
    isSidebarDivideByFriendGroup?: boolean;
    sidebarFavoriteGroupOrder?: string[];
    sidebarFavoriteGroups?: string[];
    sidebarGroupByInstance?: boolean;
    sidebarCompactRows?: boolean;
    sidebarSortMethod1?: FriendSortMethod | '';
    sidebarSortMethod2?: FriendSortMethod | '';
    sidebarSortMethod3?: FriendSortMethod | '';
};

export type SameInstanceGroup = {
    location: string;
    rows: SidebarFriendRecord[];
    isCurrentInstance: boolean;
};

function isFriendSortMethod(
    value: FriendSortMethod | '' | undefined
): value is FriendSortMethod {
    return Boolean(value);
}

export function normalizeSidebarFilterQuery(query: string | null | undefined) {
    return toSearchKey(String(query || '').trim());
}

export function friendMatchesSidebarFilterQuery(
    friend: SidebarFriendRecord | null | undefined,
    query: string
) {
    if (!query) {
        return true;
    }
    return [friend?.displayName, friend?.name, friend?.username].some(
        (value) =>
            typeof value === 'string' && toSearchKey(value).includes(query)
    );
}

export function resolveTrustNameColour(
    friend: SidebarFriendRecord | null | undefined,
    trustColor: TrustColorMap
) {
    if (!friend?.$trustClass && Array.isArray(friend?.tags)) {
        const trust = computeTrustLevel(
            friend.tags,
            typeof friend.developerType === 'string' ? friend.developerType : ''
        );
        return getTrustColor(
            {
                ...friend,
                $trustClass: trust.trustClass,
                $isModerator: trust.isModerator,
                $isTroll: trust.isTroll,
                $isProbableTroll: trust.isProbableTroll
            },
            trustColor
        );
    }
    return getTrustColor(friend, trustColor);
}

function sidebarSortMethods(prefs: SidebarPreferences) {
    return [
        prefs.sidebarSortMethod1,
        prefs.sidebarSortMethod2,
        prefs.sidebarSortMethod3
    ].filter(isFriendSortMethod);
}

function sortRowsByMethods<TRow extends SidebarFriendRecord>(
    rows: readonly TRow[],
    methods: FriendSortMethod[],
    sortContext?: FriendSortContext
): readonly TRow[] {
    if (!methods.length) {
        return rows;
    }
    const sort = getFriendsSortFunction(methods, sortContext);
    return [...rows].sort(sort);
}

export function sortRows<TRow extends SidebarFriendRecord>(
    rows: readonly TRow[],
    prefs: SidebarPreferences,
    sortContext?: FriendSortContext
): readonly TRow[] {
    return sortRowsByMethods(rows, sidebarSortMethods(prefs), sortContext);
}

export function sortActiveRows<TRow extends SidebarFriendRecord>(
    rows: readonly TRow[],
    prefs: SidebarPreferences,
    sortContext?: FriendSortContext
): TRow[] {
    const sortedRows = sortRowsByMethods(
        rows,
        stableSortMethods(sidebarSortMethods(prefs), 'active'),
        sortContext
    );
    return [...sortedRows].sort(compareByActiveStatus);
}

export function sortOfflineRows<TRow extends SidebarFriendRecord>(
    rows: readonly TRow[],
    prefs: SidebarPreferences,
    sortContext?: FriendSortContext
): readonly TRow[] {
    return sortRowsByMethods(
        rows,
        stableSortMethods(sidebarSortMethods(prefs), 'offline'),
        sortContext
    );
}

export function buildSameInstanceGroups(
    rows: readonly SidebarFriendRecord[],
    prefs: SidebarPreferences,
    lastLocation: SameInstanceLastLocation | null | undefined,
    locationTimes?: Readonly<Record<string, FriendLocationTimeEntry>>,
    sortContext?: FriendSortContext
) {
    return buildSameInstanceFriendGroups(
        sortRows(rows, prefs, sortContext),
        lastLocation,
        {
            includeCurrentUser: true,
            locationTimes
        }
    ).map(({ location, friends, isCurrentInstance }): SameInstanceGroup => ({
        location,
        rows: friends,
        isCurrentInstance
    }));
}
