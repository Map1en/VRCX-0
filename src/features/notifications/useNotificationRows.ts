import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { userFacingErrorMessage } from '@/lib/errorDisplay';
import { toast } from '@/services/toastService';
import {
    loadOlderVrcNotificationsForCurrentUser,
    loadVrcNotificationsForCurrentUser
} from '@/services/vrcNotificationService';
import { getNotificationTs } from '@/shared/utils/notificationCategory';
import { getNotificationLifecycleBucket } from '@/shared/utils/notificationLifecycle';
import {
    isNotificationExpired,
    isUnseenNotification
} from '@/shared/utils/notificationSeen';
import { useVrcNotificationStore } from '@/state/vrcNotificationStore';

import type {
    NotificationLoadStatus,
    NotificationRow
} from './notificationPageTypes';
import { filterNotificationRows } from './notificationRows';
import type { NotificationQuickFilter } from './useNotificationFilters';

const NOTIFICATION_RENDER_STEP = 50;

export type NotificationQuickFilterCounts = Record<
    NotificationQuickFilter,
    number
>;

function notificationKey(notification: NotificationRow) {
    return typeof notification.id === 'string' ? notification.id : '';
}

function matchesQuickFilter(
    notification: NotificationRow,
    quickFilter: NotificationQuickFilter
): boolean {
    if (quickFilter === 'unread') {
        return isUnseenNotification(notification);
    }
    if (quickFilter === 'action') {
        return (
            getNotificationLifecycleBucket(notification.type) === 'action' &&
            !isNotificationExpired(notification)
        );
    }
    return true;
}

export function useNotificationRows({
    activeTypes,
    currentUserId,
    deferredSearchQuery,
    filtersReady,
    holdNew = false,
    quickFilter
}: {
    activeTypes: string[];
    currentUserId?: string;
    deferredSearchQuery: string;
    filtersReady: boolean;
    holdNew?: boolean;
    quickFilter: NotificationQuickFilter;
}) {
    const { t } = useTranslation();
    const notificationRows = useVrcNotificationStore((state) => state.rows);
    const notificationLoadStatus = useVrcNotificationStore(
        (state) => state.loadStatus
    );
    const notificationDetail = useVrcNotificationStore((state) => state.detail);
    const hasOlder = useVrcNotificationStore(
        (state) => state.olderCursor !== null
    );
    const [rows, setRows] = useState<NotificationRow[]>([]);
    const [renderCount, setRenderCount] = useState(NOTIFICATION_RENDER_STEP);
    const [loadingOlder, setLoadingOlder] = useState(false);
    const [loadStatus, setLoadStatus] =
        useState<NotificationLoadStatus>('idle');
    const [detail, setDetail] = useState('');
    const [reloadToken, setReloadToken] = useState(0);
    const [pendingCount, setPendingCount] = useState(0);
    const [quickFilterCounts, setQuickFilterCounts] =
        useState<NotificationQuickFilterCounts>({
            all: 0,
            action: 0,
            unread: 0
        });
    const heldRef = useRef<{
        key: string;
        ids: Set<string>;
        newestTs: number;
    } | null>(null);
    const filterKey = JSON.stringify([
        activeTypes,
        deferredSearchQuery,
        quickFilter
    ]);

    const reload = useCallback(() => {
        setReloadToken((value) => value + 1);
    }, []);

    useEffect(() => {
        setRenderCount(NOTIFICATION_RENDER_STEP);
    }, [filterKey]);

    const showMore = useCallback(() => {
        if (renderCount < rows.length) {
            setRenderCount((current) => current + NOTIFICATION_RENDER_STEP);
            return;
        }
        if (!hasOlder || loadingOlder) {
            return;
        }
        setLoadingOlder(true);
        loadOlderVrcNotificationsForCurrentUser()
            .then(() => {
                setRenderCount((current) => current + NOTIFICATION_RENDER_STEP);
            })
            .catch((error: unknown) => {
                toast.add({
                    type: 'error',
                    title: userFacingErrorMessage(
                        error,
                        t(
                            'view.notifications.toast.failed_to_load_notifications'
                        )
                    )
                });
            })
            .finally(() => {
                setLoadingOlder(false);
            });
    }, [hasOlder, loadingOlder, renderCount, rows.length, t]);

    useEffect(() => {
        let active = true;
        if (!filtersReady) {
            return () => {
                active = false;
            };
        }
        if (!currentUserId) {
            setRows([]);
            setLoadStatus('idle');
            setDetail(t('view.notifications.toast.no_current_user_session'));
            return () => {
                active = false;
            };
        }
        loadVrcNotificationsForCurrentUser({
            fromTop: reloadToken === 0
        }).catch((error: unknown) => {
            if (!active) {
                return;
            }
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t(
                              'view.notifications.toast.failed_to_load_notifications'
                          )
            });
        });
        return () => {
            active = false;
        };
    }, [currentUserId, filtersReady, reloadToken, t]);

    useEffect(() => {
        if (!filtersReady || !currentUserId) {
            return;
        }
        const typedRows = filterNotificationRows(
            notificationRows,
            activeTypes,
            deferredSearchQuery
        );
        const nextRows = typedRows.filter((notification) =>
            matchesQuickFilter(notification, quickFilter)
        );
        if (!holdNew) {
            heldRef.current = null;
        } else if (heldRef.current?.key !== filterKey) {
            heldRef.current = {
                key: filterKey,
                ids: new Set(nextRows.map(notificationKey)),
                newestTs: nextRows.reduce(
                    (newest, notification) =>
                        Math.max(newest, getNotificationTs(notification)),
                    Number.NEGATIVE_INFINITY
                )
            };
        }
        const held = heldRef.current;
        const visibleRows = held
            ? nextRows.filter(
                  (notification) =>
                      held.ids.has(notificationKey(notification)) ||
                      getNotificationTs(notification) < held.newestTs
              )
            : nextRows;
        setRows(visibleRows);
        setPendingCount(nextRows.length - visibleRows.length);
        setQuickFilterCounts({
            all: typedRows.length,
            action: typedRows.filter((notification) =>
                matchesQuickFilter(notification, 'action')
            ).length,
            unread: typedRows.filter((notification) =>
                matchesQuickFilter(notification, 'unread')
            ).length
        });
        setLoadStatus(notificationLoadStatus);
        setDetail(notificationDetail || '');
    }, [
        activeTypes,
        currentUserId,
        deferredSearchQuery,
        filterKey,
        filtersReady,
        holdNew,
        notificationDetail,
        notificationLoadStatus,
        notificationRows,
        quickFilter
    ]);

    return {
        detail,
        hasMoreRows: renderCount < rows.length || hasOlder,
        loadedRowsCount: rows.length,
        loadingOlder,
        loadStatus,
        pendingCount,
        quickFilterCounts,
        reload,
        rows: rows.length > renderCount ? rows.slice(0, renderCount) : rows,
        showMore
    };
}
