import { useCallback, useState } from 'react';

import type { NotificationRow } from './notificationPageTypes';

export type NotificationFold<T> =
    | { kind: 'single'; item: T }
    | { kind: 'group'; key: string; runKey: string; items: T[] };

type NotificationRun<T> = {
    key: string;
    runKey: string;
    pinned: boolean;
    items: T[];
};

function notificationGroupKey(notification: NotificationRow): string {
    return typeof notification.groupKey === 'string'
        ? notification.groupKey
        : '';
}

export function foldNotifications<T>(
    items: readonly T[],
    rowOf: (item: T) => NotificationRow,
    gathersAcrossGaps: (item: T) => boolean = () => false,
    foldedRunKeys: ReadonlyMap<string, string> = new Map()
): NotificationFold<T>[] {
    const runs: NotificationRun<T>[] = [];
    const runsByKey = new Map<string, NotificationRun<T>>();
    for (const item of items) {
        const row = rowOf(item);
        const id = String(row.id ?? '');
        const key = notificationGroupKey(row);
        const gatheredRunKey = `${key}:gathered`;
        const assignedRunKey = key
            ? (foldedRunKeys.get(id) ??
              (gathersAcrossGaps(item) ? gatheredRunKey : undefined))
            : undefined;
        const current = runs.at(-1);
        const adjacentRun =
            key && current?.key === key && current.runKey !== gatheredRunKey
                ? current
                : undefined;
        const existingRun = assignedRunKey
            ? runsByKey.get(assignedRunKey)
            : adjacentRun;
        if (existingRun) {
            existingRun.items.push(item);
            continue;
        }
        if (
            assignedRunKey &&
            assignedRunKey !== gatheredRunKey &&
            adjacentRun &&
            !adjacentRun.pinned
        ) {
            adjacentRun.runKey = assignedRunKey;
            adjacentRun.pinned = true;
            adjacentRun.items.push(item);
            runsByKey.set(assignedRunKey, adjacentRun);
            continue;
        }
        const runKey = assignedRunKey ?? `${key}:${id}`;
        const run = {
            key,
            runKey,
            pinned: assignedRunKey !== undefined,
            items: [item]
        };
        runs.push(run);
        runsByKey.set(runKey, run);
    }
    return runs.map(({ key, runKey, items: runItems }) =>
        key &&
        (runItems.length > 1 ||
            foldedRunKeys.has(String(rowOf(runItems[0]).id ?? '')))
            ? { kind: 'group', key, runKey, items: runItems }
            : { kind: 'single', item: runItems[0] }
    );
}

export function useExpandedNotificationGroups() {
    const [expanded, setExpanded] = useState<ReadonlySet<string>>(
        () => new Set()
    );
    const toggle = useCallback((key: string) => {
        setExpanded((current) => {
            const next = new Set(current);
            if (!next.delete(key)) {
                next.add(key);
            }
            return next;
        });
    }, []);
    return { expanded, toggle };
}
