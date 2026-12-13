import { useQueries } from '@tanstack/react-query';
import { useMemo } from 'react';

import { groupModerationTabPermissions } from '@/components/dialogs/group-dialog/groupDialogUtils';
import { queryClient } from '@/lib/queryClient';
import {
    commands,
    type UserGroupsOverviewGroup
} from '@/platform/tauri/bindings';

const JOIN_REQUEST_COUNT_QUERY_KEY = 'group-join-request-count';
const JOIN_REQUEST_COUNT_STALE_MS = 2 * 60 * 1000;

export type GroupJoinRequestCount = {
    count: number | null;
    loading: boolean;
};

export function canCountGroupJoinRequests(permissions: readonly string[]) {
    return (
        permissions.includes('*') ||
        groupModerationTabPermissions('requests').some((permission) =>
            permissions.includes(permission)
        )
    );
}

export function formatGroupJoinRequestCount(count: number) {
    return count > 99 ? '99+' : String(count);
}

export function invalidateGroupJoinRequestCount(groupId: string) {
    return queryClient.invalidateQueries({
        queryKey: [JOIN_REQUEST_COUNT_QUERY_KEY],
        predicate: (query) => query.queryKey.at(-1) === groupId
    });
}

export function useGroupJoinRequestCounts({
    groups,
    currentUserId,
    endpoint
}: {
    groups: readonly UserGroupsOverviewGroup[];
    currentUserId: string;
    endpoint: string;
}) {
    const baseKey = useMemo(
        () => [JOIN_REQUEST_COUNT_QUERY_KEY, currentUserId, endpoint],
        [currentUserId, endpoint]
    );
    const groupIds = useMemo(
        () =>
            groups
                .filter((group) => canCountGroupJoinRequests(group.permissions))
                .map((group) => group.groupId),
        [groups]
    );
    const results = useQueries({
        queries: groupIds.map((groupId) => ({
            queryKey: [...baseKey, groupId],
            enabled: Boolean(currentUserId),
            retry: false,
            staleTime: JOIN_REQUEST_COUNT_STALE_MS,
            refetchOnWindowFocus: false,
            queryFn: () =>
                commands.appVrchatGroupJoinRequestCountGet({ groupId })
        })),
        combine: (queries) =>
            queries.map((query) => ({
                count: query.data ?? null,
                loading: query.isFetching
            }))
    });
    const counts = new Map<string, GroupJoinRequestCount>(
        groupIds.map((groupId, index) => [groupId, results[index]])
    );

    return {
        counts,
        refreshing: results.some((result) => result.loading),
        refresh: () => void queryClient.invalidateQueries({ queryKey: baseKey })
    };
}
