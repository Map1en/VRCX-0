import {
    commands,
    type NotificationMarkSeenBatchItem,
    type NotificationMarkSeenItemResult
} from '@/platform/tauri/bindings';
import notificationPersistenceRepository, {
    NOTIFICATION_LIST_LOAD_LIMIT,
    NOTIFICATION_OLDER_PAGE_SIZE,
    notificationListCursorOf
} from '@/repositories/notificationPersistenceRepository';
import type {
    NotificationResponse,
    NotificationRow
} from '@/repositories/notificationPersistenceRepository';
import i18n from '@/services/i18nService';
import { sendNotificationButtonResponse } from '@/services/notificationActionService';
import {
    setShellVrcUnseenNotificationCount,
    syncShellNotificationDot
} from '@/services/shellNotificationDotService';
import { getDismissResponse } from '@/shared/utils/notificationResponse';
import {
    isUnreadInvite,
    isUnseenNotification,
    RECENT_WINDOW_MS
} from '@/shared/utils/notificationSeen';
import { useRuntimeStore } from '@/state/runtimeStore';
import {
    isRecentDismissible,
    type MarkAllSeenProgress,
    type MarkAllSeenResult,
    type MarkNotificationReadResult,
    markRowsSeen,
    mergeLoadedNotificationRows,
    type NotificationPatch,
    useVrcNotificationStore
} from '@/state/vrcNotificationStore';

const pendingReadIds = new Set<string>();
let notificationScopeGeneration = 0;
let notificationRowsRevision = 0;

type RuntimeAuthSnapshot = {
    currentUserId?: string | null;
    currentUserEndpoint?: string;
};
type NotificationOperationScope = {
    currentUserId: string;
    currentUserEndpoint: string;
    generation: number;
};

function normalizeNotificationId(value: string | null | undefined): string {
    return value?.trim() ?? '';
}

function normalizeNotificationIds(value: string | string[]): string[] {
    return (Array.isArray(value) ? value : [value])
        .map((entry) => normalizeNotificationId(entry))
        .filter(Boolean);
}

function getCurrentAuth(): RuntimeAuthSnapshot {
    return useRuntimeStore.getState().auth;
}

function captureNotificationScope(): NotificationOperationScope | null {
    const auth = getCurrentAuth();
    const currentUserId = String(auth.currentUserId || '');
    if (!currentUserId) {
        return null;
    }
    return {
        currentUserId,
        currentUserEndpoint: String(auth.currentUserEndpoint || ''),
        generation: notificationScopeGeneration
    };
}

function isCurrentNotificationScope(
    scope: NotificationOperationScope
): boolean {
    const auth = getCurrentAuth();
    return (
        notificationScopeGeneration === scope.generation &&
        String(auth.currentUserId || '') === scope.currentUserId &&
        String(auth.currentUserEndpoint || '') === scope.currentUserEndpoint
    );
}

function canMarkNotificationRead(notification: NotificationRow): boolean {
    return isUnseenNotification(notification) || isUnreadInvite(notification);
}

function notificationMarkSeenBatchItem(
    notification: NotificationRow
): NotificationMarkSeenBatchItem | null {
    const id = normalizeNotificationId(notification.id);
    if (!id) {
        return null;
    }
    return {
        id,
        version: Number(notification.version) || 1
    };
}

function toMarkReadItems(rows: NotificationRow[]) {
    const items: NotificationMarkSeenBatchItem[] = [];
    for (const notification of rows) {
        const item = notificationMarkSeenBatchItem(notification);
        if (item) {
            items.push(item);
        }
    }
    return items;
}

function syncShellUnseenCount(unseenCount: number, force = false) {
    setShellVrcUnseenNotificationCount(unseenCount);
    if (force) {
        syncShellNotificationDot(true);
    }
}

function syncRowsChanged() {
    notificationRowsRevision += 1;
    syncShellUnseenCount(useVrcNotificationStore.getState().unseenCount);
}

async function runMarkReadBatch(
    scope: NotificationOperationScope,
    items: NotificationMarkSeenBatchItem[]
) {
    const ids = items.map((item) => item.id);
    for (const id of ids) {
        pendingReadIds.add(id);
    }
    markVrcNotificationsSeen(ids);
    const clearPending = () => {
        for (const id of ids) {
            pendingReadIds.delete(id);
        }
    };
    try {
        const result = await commands.appNotificationMarkSeenBatch({ items });
        clearPending();
        return result;
    } catch (error) {
        clearPending();
        if (isCurrentNotificationScope(scope)) {
            await loadVrcNotificationsForCurrentUser().catch(() => {});
        }
        throw error;
    }
}

export async function loadVrcNotificationsForCurrentUser({
    fromTop = false
}: { fromTop?: boolean } = {}): Promise<NotificationRow[]> {
    const store = useVrcNotificationStore.getState();
    const scope = captureNotificationScope();
    if (!scope) {
        store.clearRows(
            'idle',
            i18n.t('view.notifications.toast.no_current_user_session')
        );
        notificationRowsRevision += 1;
        syncShellUnseenCount(0, true);
        return [];
    }

    store.setLoadState('running', '');
    const rowsRevision = notificationRowsRevision;
    const limit = fromTop
        ? NOTIFICATION_LIST_LOAD_LIMIT
        : Math.max(NOTIFICATION_LIST_LOAD_LIMIT, store.loadedLimit);
    try {
        const loadedRows =
            await notificationPersistenceRepository.queryNotifications({
                userId: scope.currentUserId,
                limit
            });
        let rows = markRowsSeen(loadedRows, pendingReadIds);
        if (!isCurrentNotificationScope(scope)) {
            return rows;
        }
        if (notificationRowsRevision !== rowsRevision) {
            rows = mergeLoadedNotificationRows(
                rows,
                useVrcNotificationStore.getState().rows
            );
        }
        store.setLoadedRows(
            rows,
            loadedRows.length >= limit
                ? notificationListCursorOf(loadedRows.at(-1))
                : null,
            limit
        );
        notificationRowsRevision += 1;
        syncShellUnseenCount(
            useVrcNotificationStore.getState().unseenCount,
            true
        );
        return rows;
    } catch (error) {
        if (!isCurrentNotificationScope(scope)) {
            return [];
        }
        const message =
            error instanceof Error
                ? error.message
                : 'Failed to load VRChat notifications.';
        if (notificationRowsRevision !== rowsRevision) {
            store.setLoadState('error', message);
            syncShellUnseenCount(
                useVrcNotificationStore.getState().unseenCount,
                true
            );
            throw error;
        }
        store.clearRows('error', message);
        notificationRowsRevision += 1;
        syncShellUnseenCount(0, true);
        throw error;
    }
}

let olderNotificationsRequest: Promise<void> | null = null;

export function loadOlderVrcNotificationsForCurrentUser(): Promise<void> {
    if (olderNotificationsRequest) {
        return olderNotificationsRequest;
    }
    const scope = captureNotificationScope();
    const cursor = useVrcNotificationStore.getState().olderCursor;
    if (!scope || !cursor) {
        return Promise.resolve();
    }
    olderNotificationsRequest = (async () => {
        try {
            const loadedRows =
                await notificationPersistenceRepository.queryNotifications({
                    userId: scope.currentUserId,
                    cursor,
                    limit: NOTIFICATION_OLDER_PAGE_SIZE
                });
            const store = useVrcNotificationStore.getState();
            if (
                !isCurrentNotificationScope(scope) ||
                store.olderCursor !== cursor
            ) {
                return;
            }
            store.appendOlderRows(
                markRowsSeen(loadedRows, pendingReadIds),
                loadedRows.length >= NOTIFICATION_OLDER_PAGE_SIZE
                    ? notificationListCursorOf(loadedRows.at(-1))
                    : null
            );
            syncRowsChanged();
        } finally {
            olderNotificationsRequest = null;
        }
    })();
    return olderNotificationsRequest;
}

export async function refreshVrcNotificationsForCurrentUser(): Promise<
    NotificationRow[]
> {
    const scope = captureNotificationScope();
    if (!scope) {
        return loadVrcNotificationsForCurrentUser();
    }
    useVrcNotificationStore.getState().setLoadState('running', '');
    let syncFailed = false;
    let syncError: unknown;
    try {
        await commands.appNotificationSync();
    } catch (error) {
        syncFailed = true;
        syncError = error;
    }
    if (!isCurrentNotificationScope(scope)) {
        return [];
    }
    const rows = await loadVrcNotificationsForCurrentUser();
    if (!isCurrentNotificationScope(scope)) {
        return rows;
    }
    if (syncFailed) {
        useVrcNotificationStore
            .getState()
            .setLoadState(
                'error',
                syncError instanceof Error
                    ? syncError.message
                    : 'Failed to refresh VRChat notifications.'
            );
        throw syncError;
    }
    return rows;
}

export function setVrcNotificationCenterOpen(isCenterOpen: boolean): void {
    useVrcNotificationStore.getState().setCenterOpen(isCenterOpen);
    if (isCenterOpen) {
        refreshVrcNotificationsForCurrentUser().catch(() => {});
    }
}

export function openVrcNotificationCenter(): void {
    setVrcNotificationCenterOpen(true);
}

export function upsertVrcNotification(notification: NotificationRow): void {
    if (!notification?.id) {
        return;
    }
    useVrcNotificationStore.getState().upsertNotification(notification);
    syncRowsChanged();
}

export function patchVrcNotification(
    id: string,
    fields: NotificationPatch
): void {
    const normalizedId = normalizeNotificationId(id);
    if (!normalizedId) {
        return;
    }
    useVrcNotificationStore.getState().patchNotification(normalizedId, fields);
    syncRowsChanged();
}

export function expireVrcNotifications(ids: string | string[]): void {
    const idSet = new Set(normalizeNotificationIds(ids));
    if (!idSet.size) {
        return;
    }
    useVrcNotificationStore.getState().expireNotifications(idSet);
    syncRowsChanged();
}

export function markVrcNotificationsSeen(ids: string | string[]): void {
    const idSet = new Set(normalizeNotificationIds(ids));
    if (!idSet.size) {
        return;
    }
    useVrcNotificationStore.getState().markNotificationsSeen(idSet);
    syncRowsChanged();
}

export async function markVrcNotificationRead(
    notification?: NotificationRow | null
): Promise<MarkNotificationReadResult> {
    const scope = captureNotificationScope();
    const item = notification
        ? notificationMarkSeenBatchItem(notification)
        : null;
    if (
        !scope ||
        !notification ||
        !item ||
        !canMarkNotificationRead(notification)
    ) {
        return { remoteFailed: false, message: '' };
    }
    const result = await runMarkReadBatch(scope, [item]);
    const failed = result.items.find(
        (resultItem) => resultItem.state === 'remoteFailed'
    );
    if (failed && isCurrentNotificationScope(scope)) {
        useVrcNotificationStore.getState().flagReadFailure(failed.id);
    }
    return {
        remoteFailed: Boolean(failed),
        message: failed?.message || ''
    };
}

export function hideVrcNotificationsFromDrawer(ids: string | string[]): void {
    const idSet = new Set(normalizeNotificationIds(ids));
    if (idSet.size) {
        useVrcNotificationStore.getState().hideFromDrawer(idSet);
    }
}

export async function markAllVrcNotificationsSeen(): Promise<MarkAllSeenResult> {
    const store = useVrcNotificationStore.getState();
    const scope = captureNotificationScope();
    if (!scope || store.markAllSeenProgress) {
        return { failedCount: 0 };
    }
    hideVrcNotificationsFromDrawer(
        Object.values(store.categories).flatMap((bucket) =>
            bucket.recent
                .filter((row) => row.type === 'groupChange')
                .map((row) => row.id ?? '')
        )
    );
    const recentCutoff = Date.now() - RECENT_WINDOW_MS;
    const targetRows = store.rows.filter(
        (notification) =>
            canMarkNotificationRead(notification) ||
            isRecentDismissible(notification, recentCutoff)
    );
    if (!targetRows.length) {
        return { failedCount: 0 };
    }

    const dismissTargets: {
        notification: NotificationRow;
        response: NotificationResponse;
    }[] = [];
    const readRows: NotificationRow[] = [];
    for (const notification of targetRows) {
        const response =
            isUnseenNotification(notification) ||
            isRecentDismissible(notification, recentCutoff)
                ? getDismissResponse(notification.responses)
                : null;
        if (response) {
            dismissTargets.push({ notification, response });
        } else {
            readRows.push(notification);
        }
    }

    const readItems = toMarkReadItems(readRows);
    const dismissIds = dismissTargets.map((target) =>
        normalizeNotificationId(target.notification.id)
    );
    const updateProgress = (
        update: (progress: MarkAllSeenProgress) => MarkAllSeenProgress
    ) => {
        if (!isCurrentNotificationScope(scope)) {
            return;
        }
        store.updateMarkAllSeenProgress(update);
    };
    store.startMarkAllSeen({
        total: readItems.length + dismissIds.length,
        done: 0,
        activeId: '',
        queuedIds: dismissIds
    });

    const failedIds: string[] = [];
    const collectRemoteFailures = (
        results: NotificationMarkSeenItemResult[]
    ) => {
        for (const result of results) {
            if (result.state === 'remoteFailed') {
                failedIds.push(result.id);
                console.warn(
                    'Failed to mark VRChat notification as seen:',
                    result.message
                );
            }
        }
    };

    try {
        if (readItems.length) {
            const result = await runMarkReadBatch(scope, readItems);
            collectRemoteFailures(result.items);
            updateProgress((progress) => ({
                ...progress,
                done: progress.done + readItems.length
            }));
        }

        const failedDismissRows: NotificationRow[] = [];
        for (const target of dismissTargets) {
            if (!isCurrentNotificationScope(scope)) {
                break;
            }
            const id = normalizeNotificationId(target.notification.id);
            updateProgress((progress) => ({
                ...progress,
                activeId: id,
                queuedIds: progress.queuedIds.filter(
                    (queuedId) => queuedId !== id
                )
            }));
            try {
                await sendNotificationButtonResponse({
                    currentUserId: scope.currentUserId,
                    notification: target.notification,
                    response: target.response
                });
                if (isCurrentNotificationScope(scope)) {
                    expireVrcNotifications(id);
                }
            } catch (error) {
                if (isUnseenNotification(target.notification)) {
                    failedDismissRows.push(target.notification);
                } else {
                    failedIds.push(id);
                }
                console.warn('Failed to dismiss VRChat notification:', error);
            }
            updateProgress((progress) => ({
                ...progress,
                activeId: '',
                done: progress.done + 1
            }));
        }

        const fallbackItems = toMarkReadItems(failedDismissRows);
        if (fallbackItems.length && isCurrentNotificationScope(scope)) {
            const result = await runMarkReadBatch(scope, fallbackItems);
            collectRemoteFailures(result.items);
        }

        if (isCurrentNotificationScope(scope) && dismissIds.length) {
            await loadVrcNotificationsForCurrentUser();
        }
    } finally {
        if (isCurrentNotificationScope(scope)) {
            store.finishMarkAllSeen(failedIds);
        }
    }
    return { failedCount: failedIds.length };
}

export function resetVrcNotificationState(): void {
    notificationScopeGeneration += 1;
    notificationRowsRevision += 1;
    useVrcNotificationStore.getState().reset();
    syncShellUnseenCount(0);
}
