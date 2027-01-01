import { parseLocalDayKey } from '@/lib/instanceActivityDate';
import { parseLocation } from '@/shared/utils/location';

import type {
    InstanceActivityChartRow,
    InstanceActivityDetailGroup,
    InstanceActivityDetailRow,
    InstanceActivityGroupsFilterOptions,
    InstanceActivityRawRow,
    WorldDetailsById
} from './instanceActivityTypes';

function timestampMs(value: string): number {
    return new Date(value).getTime();
}

export function getLocalDayBounds(dayKey: string) {
    const start = parseLocalDayKey(dayKey);
    const endMs =
        new Date(
            start.getFullYear(),
            start.getMonth(),
            start.getDate() + 1
        ).getTime() - 1;
    return {
        start,
        end: new Date(endMs),
        startMs: start.getTime(),
        endMs
    };
}

function isValidActivityLocation(location: string): boolean {
    const normalizedLocation = location.trim();
    if (!normalizedLocation) {
        return false;
    }
    return !parseLocation(normalizedLocation).isTraveling;
}

function normalizeInstanceRow(
    row: InstanceActivityRawRow,
    selectedDate: string,
    currentUserId: string,
    worldDetailsById: WorldDetailsById
): InstanceActivityChartRow {
    const safeDuration = Math.max(0, row.time || 0);
    const leaveMs = timestampMs(row.created_at);
    const joinMs = Math.max(0, leaveMs - safeDuration);
    const { startMs, endMs } = getLocalDayBounds(selectedDate);
    const location = row.location;
    const userId = row.user_id;
    const parsedLocation = parseLocation(location);
    const worldId = parsedLocation.worldId || '';
    const world = worldId ? worldDetailsById[worldId] : null;
    const worldName = world?.name || '';
    const visibleStartMs = Math.max(joinMs, startMs);
    const visibleEndMs = Math.min(leaveMs, endMs);
    const visibleDurationMs = Math.max(0, visibleEndMs - visibleStartMs);

    return {
        id:
            row.id !== 0
                ? row.id.toString()
                : `${location}:${row.created_at}:${row.user_id}`,
        currentUserId,
        displayName: row.display_name,
        location,
        userId,
        parsedLocation,
        worldId,
        worldName,
        worldResolvedFromCache: Boolean(world?.name),
        joinMs,
        leaveMs,
        visibleStartMs,
        visibleDurationMs,
        activityKey: getActivityDetailKey(location, joinMs)
    };
}

function getActivityDetailKey(location: string, joinMs: number): string {
    return `${location || ''}:${Number.isFinite(joinMs) ? joinMs : 0}`;
}

export function getDetailGroupKeys(
    group: InstanceActivityDetailGroup,
    currentUserId: string
): string[] {
    const currentUserEntries = group.filter(
        (entry) => entry.userId === currentUserId
    );
    const entries = currentUserEntries.length ? currentUserEntries : [group[0]];
    return entries.map((entry) =>
        getActivityDetailKey(entry?.location, entry?.joinMs)
    );
}

export function buildChartRows(
    rawRows: InstanceActivityRawRow[],
    selectedDate: string,
    currentUserId: string,
    worldDetailsById: WorldDetailsById
): InstanceActivityChartRow[] {
    return rawRows
        .filter((row) => row.user_id === currentUserId)
        .filter((row) => isValidActivityLocation(row.location))
        .map((row) =>
            normalizeInstanceRow(
                row,
                selectedDate,
                currentUserId,
                worldDetailsById
            )
        )
        .sort((left, right) => left.joinMs - right.joinMs);
}

function normalizeDetailRow(
    row: InstanceActivityRawRow,
    currentUserId: string,
    friendIdSet: Set<string>,
    favoriteIdSet: Set<string>
): InstanceActivityDetailRow {
    const durationMs = Math.max(0, row.time || 0);
    const leaveMs = timestampMs(row.created_at);
    const joinMs = Math.max(0, leaveMs - durationMs);
    const userId = row.user_id;
    const location = row.location;

    return {
        ...row,
        id:
            row.id !== 0
                ? row.id.toString()
                : `${location}:${row.created_at}:${userId}`,
        displayName: row.display_name,
        userId,
        location,
        joinMs,
        leaveMs,
        durationMs,
        isCurrentUser: userId === currentUserId,
        isFriend:
            userId === currentUserId
                ? false
                : friendIdSet.has(userId) || favoriteIdSet.has(userId),
        isFavorite: userId === currentUserId ? false : favoriteIdSet.has(userId)
    };
}

function doIntervalsOverlap(
    left: { joinMs: number; leaveMs: number },
    right: { joinMs: number; leaveMs: number }
): boolean {
    return !(left.leaveMs < right.joinMs || right.leaveMs < left.joinMs);
}

function splitDetailGroupsByCurrentUserOverlap(
    groups: InstanceActivityDetailGroup[],
    currentUserId: string
): InstanceActivityDetailGroup[] {
    const result: InstanceActivityDetailGroup[] = [];

    for (const group of groups) {
        const currentUserCount = group.filter(
            (entry) => entry.userId === currentUserId
        ).length;
        if (currentUserCount <= 1) {
            result.push(group);
            continue;
        }

        const adjacency: number[][] = Array.from(
            { length: group.length },
            (): number[] => []
        );
        for (let leftIndex = 0; leftIndex < group.length; leftIndex += 1) {
            for (
                let rightIndex = leftIndex + 1;
                rightIndex < group.length;
                rightIndex += 1
            ) {
                if (doIntervalsOverlap(group[leftIndex], group[rightIndex])) {
                    adjacency[leftIndex].push(rightIndex);
                    adjacency[rightIndex].push(leftIndex);
                }
            }
        }

        const visited = new Set<number>();
        for (let index = 0; index < group.length; index += 1) {
            if (visited.has(index)) {
                continue;
            }

            const stack = [index];
            const component: InstanceActivityDetailRow[] = [];
            visited.add(index);
            while (stack.length) {
                const current = stack.pop();
                if (current === undefined) {
                    continue;
                }
                component.push(group[current]);
                for (const next of adjacency[current]) {
                    if (!visited.has(next)) {
                        visited.add(next);
                        stack.push(next);
                    }
                }
            }
            result.push(
                component.sort((left, right) => left.joinMs - right.joinMs)
            );
        }
    }

    return result.sort(
        (left, right) => (left[0]?.joinMs || 0) - (right[0]?.joinMs || 0)
    );
}

export function buildDetailGroups(
    rawRows: InstanceActivityRawRow[],
    chartRows: InstanceActivityChartRow[],
    currentUserId: string,
    friendIdSet: Set<string>,
    favoriteIdSet: Set<string>
): InstanceActivityDetailGroup[] {
    const currentLocations = new Set<string>(
        chartRows.map((row) => row.location).filter(Boolean)
    );
    if (!currentUserId || !currentLocations.size) {
        return [];
    }

    const groupsByLocation = new Map<string, InstanceActivityDetailRow[]>();
    for (const row of rawRows) {
        if (!currentLocations.has(row.location)) {
            continue;
        }

        const entry = normalizeDetailRow(
            row,
            currentUserId,
            friendIdSet,
            favoriteIdSet
        );
        const existing = groupsByLocation.get(entry.location) || [];
        existing.push(entry);
        groupsByLocation.set(entry.location, existing);
    }

    const groups = Array.from(groupsByLocation.values())
        .map((group) =>
            group.sort((left, right) => {
                const joinDiff = Math.abs(left.joinMs - right.joinMs);
                return joinDiff < 3000
                    ? left.leaveMs - right.leaveMs
                    : left.joinMs - right.joinMs;
            })
        )
        .filter((group) =>
            group.some((entry) => entry.userId === currentUserId)
        );

    return splitDetailGroupsByCurrentUserOverlap(groups, currentUserId);
}

export function filterDetailGroups(
    groups: InstanceActivityDetailGroup[],
    {
        isSoloInstanceVisible,
        isNoFriendInstanceVisible
    }: InstanceActivityGroupsFilterOptions
): InstanceActivityDetailGroup[] {
    return groups.filter((group) => {
        if (!isSoloInstanceVisible && group.length <= 1) {
            return false;
        }

        if (
            !isNoFriendInstanceVisible &&
            group.length > 1 &&
            !group.some((entry) => entry.isFriend)
        ) {
            return false;
        }

        return true;
    });
}
