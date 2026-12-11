import { create } from 'zustand';

import type { LoadStatus } from '@/domain/shared/types';
import {
    NOTIFICATION_LIST_LOAD_LIMIT,
    type NotificationListCursor,
    type NotificationRow
} from '@/repositories/notificationPersistenceRepository';
import {
    getNotificationCategory,
    getNotificationTs
} from '@/shared/utils/notificationCategory';
import { getDismissResponse } from '@/shared/utils/notificationResponse';
import {
    isNotificationExpired,
    isUnreadInvite,
    isUnseenNotification,
    RECENT_WINDOW_MS
} from '@/shared/utils/notificationSeen';
import { isRecord } from '@/shared/utils/record';
import { structuralEqual } from '@/shared/utils/structuralEqual';

export type { LoadStatus };
type NotificationCategoryKey = 'friend' | 'group' | 'other';
export type NotificationPatch = Partial<{
    displayName: string;
    senderDisplayName: string;
    senderUsername: string;
    worldName: string;
    displayLocation: string;
}>;
export type NotificationBucket = {
    unseen: NotificationRow[];
    recent: NotificationRow[];
};
type NotificationStateSnapshot = {
    rows: NotificationRow[];
    categories: NotificationCategories;
    unseenCount: number;
    unreadInviteCount: number;
    recentDismissibleCount: number;
    recentLocalCount: number;
    detail: string;
};
type NotificationDerivedState = Pick<
    NotificationStateSnapshot,
    | 'categories'
    | 'unseenCount'
    | 'unreadInviteCount'
    | 'recentDismissibleCount'
    | 'recentLocalCount'
>;
const NOTIFICATION_ROWS_MAX_ENTRIES = 2000;

const NOTIFICATION_DETAILS_PATCH_KEYS = [
    'worldName',
    'displayLocation'
] as const;
const NOTIFICATION_PATCH_KEYS = [
    'displayName',
    'senderDisplayName',
    'senderUsername',
    'worldName',
    'displayLocation'
] as const;

function nonEmptyNotificationPatch(
    fields: NotificationPatch
): NotificationPatch {
    const patch: NotificationPatch = {};
    for (const key of NOTIFICATION_PATCH_KEYS) {
        const value = fields[key];
        if (typeof value === 'string' && value.trim() !== '') {
            patch[key] = value;
        }
    }
    return patch;
}

function notificationDetailsPatch(
    patch: NotificationPatch
): Record<string, unknown> {
    const detailsPatch: Record<string, unknown> = {};
    for (const key of NOTIFICATION_DETAILS_PATCH_KEYS) {
        if (patch[key]) {
            detailsPatch[key] = patch[key];
        }
    }
    return detailsPatch;
}

export type NotificationCategories = Record<
    NotificationCategoryKey,
    NotificationBucket
>;
export type MarkAllSeenProgress = {
    total: number;
    done: number;
    activeId: string;
    queuedIds: string[];
};
export type MarkAllSeenRowState = 'queued' | 'active' | 'failed' | null;
export type MarkAllSeenResult = {
    failedCount: number;
};
export type MarkNotificationReadResult = {
    remoteFailed: boolean;
    message: string;
};
type VrcNotificationStore = {
    rows: NotificationRow[];
    olderCursor: NotificationListCursor | null;
    loadedLimit: number;
    categories: NotificationCategories;
    unseenCount: number;
    unreadInviteCount: number;
    recentDismissibleCount: number;
    recentLocalCount: number;
    drawerHiddenIds: ReadonlySet<string>;
    isCenterOpen: boolean;
    loadStatus: LoadStatus;
    detail: string;
    markAllSeenProgress: MarkAllSeenProgress | null;
    markAllSeenFailedIds: string[];
    setLoadState(loadStatus: LoadStatus, detail: string): void;
    setLoadedRows(
        rows: NotificationRow[],
        olderCursor: NotificationListCursor | null,
        loadedLimit: number
    ): void;
    appendOlderRows(
        rows: NotificationRow[],
        olderCursor: NotificationListCursor | null
    ): void;
    clearRows(loadStatus: LoadStatus, detail: string): void;
    setCenterOpen(isCenterOpen: boolean): void;
    upsertNotification(notification: NotificationRow): void;
    patchNotification(id: string, fields: NotificationPatch): void;
    expireNotifications(ids: ReadonlySet<string>): void;
    markNotificationsSeen(ids: ReadonlySet<string>): void;
    flagReadFailure(id: string): void;
    hideFromDrawer(ids: ReadonlySet<string>): void;
    startMarkAllSeen(progress: MarkAllSeenProgress): void;
    updateMarkAllSeenProgress(
        update: (progress: MarkAllSeenProgress) => MarkAllSeenProgress
    ): void;
    finishMarkAllSeen(failedIds: string[]): void;
    reset(): void;
};

function createEmptyCategories(): NotificationCategories {
    return {
        friend: { unseen: [], recent: [] },
        group: { unseen: [], recent: [] },
        other: { unseen: [], recent: [] }
    };
}

function buildNotificationDerivedState(
    rows: NotificationRow[],
    drawerHiddenIds: ReadonlySet<string>
): NotificationDerivedState {
    const categories = createEmptyCategories();
    const recentCutoff = Date.now() - RECENT_WINDOW_MS;
    let unseenCount = 0;
    let unreadInviteCount = 0;
    let recentDismissibleCount = 0;
    let recentLocalCount = 0;

    for (const notification of rows) {
        if (isUnreadInvite(notification)) {
            unreadInviteCount += 1;
        }
        const category = getNotificationCategory(
            String(notification?.type || '')
        );
        const bucket = categories[category] || categories.other;
        if (isUnseenNotification(notification)) {
            bucket.unseen.push(notification);
            unseenCount += 1;
            continue;
        }
        if (isRecentDismissible(notification, recentCutoff)) {
            recentDismissibleCount += 1;
        }
        if (
            isRecentNotification(notification, recentCutoff) &&
            !isReadPendingAction(notification) &&
            !(notification.id && drawerHiddenIds.has(notification.id))
        ) {
            if (notification.type === 'groupChange') {
                recentLocalCount += 1;
            }
            bucket.recent.push(notification);
        }
    }

    return {
        categories,
        unseenCount,
        unreadInviteCount,
        recentDismissibleCount,
        recentLocalCount
    };
}

function isRecentNotification(
    notification: NotificationRow,
    recentCutoff: number
): boolean {
    return (
        !isNotificationExpired(notification) &&
        getNotificationTs(notification) > recentCutoff
    );
}

const DRAWER_HIDDEN_WHEN_READ_TYPES = new Set<string>([
    'friendRequest',
    'invite',
    'requestInvite',
    'boop',
    'group.invite'
]);

function isReadPendingAction(notification: NotificationRow): boolean {
    return (
        notification.seen === true &&
        DRAWER_HIDDEN_WHEN_READ_TYPES.has(notification.type ?? '')
    );
}

export function isRecentDismissible(
    notification: NotificationRow,
    recentCutoff: number
): boolean {
    return (
        !isUnseenNotification(notification) &&
        isRecentNotification(notification, recentCutoff) &&
        getDismissResponse(notification.responses) !== null
    );
}

function notificationRowsCapacity(currentLength: number): number {
    return Math.max(NOTIFICATION_ROWS_MAX_ENTRIES, currentLength);
}

function reuseUnchangedRows(
    nextRows: NotificationRow[],
    currentRows: NotificationRow[]
): NotificationRow[] {
    if (!currentRows.length) {
        return nextRows;
    }
    const currentById = new Map<string, NotificationRow>();
    for (const row of currentRows) {
        if (row.id) {
            currentById.set(row.id, row);
        }
    }
    return nextRows.map((row) => {
        const current = row.id ? currentById.get(row.id) : undefined;
        return current && structuralEqual(current, row) ? current : row;
    });
}

function sortRows(rows: NotificationRow[]): NotificationRow[] {
    return [...rows].sort((left, right) => {
        const leftTime = getNotificationTs(left);
        const rightTime = getNotificationTs(right);
        if (leftTime !== rightTime) {
            return rightTime - leftTime;
        }
        return String(right?.id || '').localeCompare(String(left?.id || ''));
    });
}

function createNotificationStateFromSortedRows(
    rows: NotificationRow[],
    drawerHiddenIds: ReadonlySet<string>,
    detail = '',
    capacity = Number.POSITIVE_INFINITY
): NotificationStateSnapshot {
    const cappedRows = rows.length > capacity ? rows.slice(0, capacity) : rows;
    return {
        rows: cappedRows,
        ...buildNotificationDerivedState(cappedRows, drawerHiddenIds),
        detail
    };
}

function createNotificationState(
    rows: NotificationRow[],
    drawerHiddenIds: ReadonlySet<string>,
    detail = '',
    capacity = Number.POSITIVE_INFINITY
): NotificationStateSnapshot {
    return createNotificationStateFromSortedRows(
        sortRows(rows),
        drawerHiddenIds,
        detail,
        capacity
    );
}

export function mergeLoadedNotificationRows(
    loadedRows: NotificationRow[],
    currentRows: NotificationRow[]
): NotificationRow[] {
    const loadedRowsById = new Map<string, NotificationRow>();
    for (const row of loadedRows) {
        if (row.id) {
            loadedRowsById.set(row.id, row);
        }
    }
    const currentIds = new Set<string>();
    const mergedCurrentRows = currentRows.map((row) => {
        if (!row.id) {
            return row;
        }
        currentIds.add(row.id);
        return { ...loadedRowsById.get(row.id), ...row };
    });
    return [
        ...mergedCurrentRows,
        ...loadedRows.filter((row) => !row.id || !currentIds.has(row.id))
    ];
}

export function markRowsSeen(
    rows: NotificationRow[],
    idSet: ReadonlySet<string>
): NotificationRow[] {
    if (!idSet.size) {
        return rows;
    }
    return rows.map((row) =>
        row.id && idSet.has(row.id) ? { ...row, seen: true } : row
    );
}

function withoutFailedIds(
    failedIds: string[],
    idSet: ReadonlySet<string>
): string[] {
    return failedIds.some((id) => idSet.has(id))
        ? failedIds.filter((id) => !idSet.has(id))
        : failedIds;
}

export function selectCanMarkAllSeen(
    state: Pick<
        VrcNotificationStore,
        | 'unseenCount'
        | 'unreadInviteCount'
        | 'recentDismissibleCount'
        | 'recentLocalCount'
        | 'markAllSeenProgress'
    >
): boolean {
    return (
        state.markAllSeenProgress === null &&
        (state.unseenCount > 0 ||
            state.unreadInviteCount > 0 ||
            state.recentDismissibleCount > 0 ||
            state.recentLocalCount > 0)
    );
}

export function selectMarkAllSeenRowState(
    state: Pick<
        VrcNotificationStore,
        'markAllSeenProgress' | 'markAllSeenFailedIds'
    >,
    id: string | null | undefined
): MarkAllSeenRowState {
    if (!id) {
        return null;
    }
    const progress = state.markAllSeenProgress;
    if (progress?.activeId === id) {
        return 'active';
    }
    if (progress?.queuedIds.includes(id)) {
        return 'queued';
    }
    return state.markAllSeenFailedIds.includes(id) ? 'failed' : null;
}

export const useVrcNotificationStore = create<VrcNotificationStore>((set) => ({
    rows: [],
    olderCursor: null,
    loadedLimit: NOTIFICATION_LIST_LOAD_LIMIT,
    categories: createEmptyCategories(),
    unseenCount: 0,
    unreadInviteCount: 0,
    recentDismissibleCount: 0,
    recentLocalCount: 0,
    drawerHiddenIds: new Set(),
    isCenterOpen: false,
    loadStatus: 'idle',
    detail: '',
    markAllSeenProgress: null,
    markAllSeenFailedIds: [],
    setLoadState(loadStatus, detail) {
        set({ loadStatus, detail });
    },
    setLoadedRows(rows, olderCursor, loadedLimit) {
        set((state) => ({
            ...createNotificationState(
                reuseUnchangedRows(rows, state.rows),
                state.drawerHiddenIds
            ),
            olderCursor,
            loadedLimit,
            loadStatus: 'ready'
        }));
    },
    appendOlderRows(rows, olderCursor) {
        set((state) => {
            const knownIds = new Set(state.rows.map((row) => row.id));
            return {
                ...createNotificationState(
                    [
                        ...state.rows,
                        ...rows.filter((row) => !knownIds.has(row.id))
                    ],
                    state.drawerHiddenIds,
                    state.detail
                ),
                olderCursor,
                loadedLimit: state.loadedLimit + rows.length
            };
        });
    },
    clearRows(loadStatus, detail) {
        set({
            rows: [],
            olderCursor: null,
            loadedLimit: NOTIFICATION_LIST_LOAD_LIMIT,
            categories: createEmptyCategories(),
            unseenCount: 0,
            unreadInviteCount: 0,
            recentDismissibleCount: 0,
            recentLocalCount: 0,
            loadStatus,
            detail
        });
    },
    setCenterOpen(isCenterOpen) {
        set({ isCenterOpen });
    },
    upsertNotification(notification) {
        set((state) => {
            const existing = state.rows.find(
                (row) => row.id === notification.id
            );
            const merged: NotificationRow = { ...existing, ...notification };
            if (existing?.seen === true) {
                merged.seen = true;
            }
            const rows = [
                merged,
                ...state.rows.filter((row) => row.id !== notification.id)
            ];
            const next = createNotificationState(
                rows,
                state.drawerHiddenIds,
                state.detail,
                notificationRowsCapacity(state.rows.length)
            );
            if (next.rows.some((row) => row.id === notification.id)) {
                return next;
            }
            return createNotificationState(
                [merged, ...next.rows.slice(0, -1)],
                state.drawerHiddenIds,
                state.detail
            );
        });
    },
    patchNotification(id, fields) {
        set((state) => {
            let changed = false;
            const rows = state.rows.map((row: NotificationRow) => {
                if (row.id !== id) {
                    return row;
                }
                const patch = nonEmptyNotificationPatch(fields);
                if (!Object.keys(patch).length) {
                    return row;
                }
                const details = isRecord(row.details) ? row.details : {};
                const detailsPatch = notificationDetailsPatch(patch);
                changed = true;
                return {
                    ...row,
                    ...patch,
                    ...(Object.keys(detailsPatch).length
                        ? { details: { ...details, ...detailsPatch } }
                        : {})
                };
            });
            return changed
                ? createNotificationStateFromSortedRows(
                      rows,
                      state.drawerHiddenIds,
                      state.detail
                  )
                : state;
        });
    },
    expireNotifications(idSet) {
        const expiresAt = new Date().toISOString();
        set((state) => {
            const rows = state.rows.map((row) =>
                row.id && idSet.has(row.id)
                    ? {
                          ...row,
                          expiresAt,
                          expired: true,
                          seen: true
                      }
                    : row
            );
            return {
                ...createNotificationStateFromSortedRows(
                    rows,
                    state.drawerHiddenIds,
                    state.detail
                ),
                markAllSeenFailedIds: withoutFailedIds(
                    state.markAllSeenFailedIds,
                    idSet
                )
            };
        });
    },
    markNotificationsSeen(idSet) {
        set((state) => ({
            ...createNotificationStateFromSortedRows(
                markRowsSeen(state.rows, idSet),
                state.drawerHiddenIds,
                state.detail
            ),
            markAllSeenFailedIds: withoutFailedIds(
                state.markAllSeenFailedIds,
                idSet
            )
        }));
    },
    flagReadFailure(id) {
        set((state) => ({
            markAllSeenFailedIds: [
                ...withoutFailedIds(state.markAllSeenFailedIds, new Set([id])),
                id
            ]
        }));
    },
    hideFromDrawer(ids) {
        set((state) => {
            const drawerHiddenIds = new Set([...state.drawerHiddenIds, ...ids]);
            return {
                drawerHiddenIds,
                ...buildNotificationDerivedState(state.rows, drawerHiddenIds)
            };
        });
    },
    startMarkAllSeen(progress) {
        set({
            markAllSeenProgress: progress,
            markAllSeenFailedIds: []
        });
    },
    updateMarkAllSeenProgress(update) {
        set((state) =>
            state.markAllSeenProgress
                ? {
                      markAllSeenProgress: update(state.markAllSeenProgress)
                  }
                : state
        );
    },
    finishMarkAllSeen(failedIds) {
        set({
            markAllSeenProgress: null,
            markAllSeenFailedIds: failedIds
        });
    },
    reset() {
        set({
            rows: [],
            olderCursor: null,
            loadedLimit: NOTIFICATION_LIST_LOAD_LIMIT,
            categories: createEmptyCategories(),
            unseenCount: 0,
            unreadInviteCount: 0,
            recentDismissibleCount: 0,
            recentLocalCount: 0,
            drawerHiddenIds: new Set(),
            isCenterOpen: false,
            loadStatus: 'idle',
            detail: '',
            markAllSeenProgress: null,
            markAllSeenFailedIds: []
        });
    }
}));
