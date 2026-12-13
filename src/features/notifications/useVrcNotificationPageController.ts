import { useCallback, useState } from 'react';
import { useNavigate } from 'react-router';

import { invalidateGroupJoinRequestCount } from '@/components/hosts/tools-dialogs/group-moderation/useGroupJoinRequestCounts';
import { recordToolOpen } from '@/services/telemetry/telemetryToolUsage';
import {
    selectCanMarkAllSeen,
    useVrcNotificationStore
} from '@/state/vrcNotificationStore';

import type { NotificationFeedHandlers } from './components/NotificationRow';
import { useSessionUnreadKeys } from './notificationSessionUnread';
import { useNotificationActions } from './useNotificationActions';
import { useNotificationDialogs } from './useNotificationDialogs';
import { useNotificationFilters } from './useNotificationFilters';
import { useNotificationRows } from './useNotificationRows';
import { useNotificationRuntime } from './useNotificationRuntime';
import { useNotificationTypeLabel } from './useNotificationTypeLabel';

export function useVrcNotificationPageController() {
    const canMarkAllSeen = useVrcNotificationStore(selectCanMarkAllSeen);
    const isMarkingAllSeen = useVrcNotificationStore(
        (state) => state.markAllSeenProgress !== null
    );
    const sourceRows = useVrcNotificationStore((state) => state.rows);
    const sourceRowsCount = sourceRows.length;
    const sessionUnreadKeys = useSessionUnreadKeys(sourceRows);
    const [feedScrolledAway, setFeedScrolledAway] = useState(false);
    const filters = useNotificationFilters();
    const runtime = useNotificationRuntime();
    const dialogs = useNotificationDialogs();
    const rowsState = useNotificationRows({
        activeTypes: filters.activeTypes,
        currentUserId: runtime.currentUserId ?? undefined,
        deferredSearchQuery: filters.deferredSearchQuery,
        filtersReady: filters.filtersReady,
        holdNew: feedScrolledAway,
        quickFilter: filters.quickFilter
    });
    const showPendingNotifications = useCallback(() => {
        setFeedScrolledAway(false);
    }, []);
    const notificationTypeLabel = useNotificationTypeLabel();
    const actions = useNotificationActions({
        canInviteFromCurrentLocation: runtime.canInviteFromCurrentLocation,
        currentInviteLocation: runtime.currentInviteLocation,
        currentUserId: runtime.currentUserId ?? undefined,
        notificationTypeLabel,
        reload: rowsState.reload,
        setBoopReplyRequest: dialogs.setBoopReplyRequest,
        setInviteResponseRequest: dialogs.setInviteResponseRequest
    });

    const navigate = useNavigate();
    const handlers: NotificationFeedHandlers = {
        onAcceptFriendRequest: actions.acceptFriendRequest,
        onAcceptRequestInvite: actions.acceptRequestInvite,
        onDeleteNotification: actions.deleteNotification,
        onHideNotification: actions.hideNotification,
        onMarkSeen: actions.markSeen,
        onOpenGroupModeration: (groupId) => {
            void invalidateGroupJoinRequestCount(groupId);
            recordToolOpen('group-moderation');
            navigate(`/tools/group-moderation/${groupId}`);
        },
        onOpenImagePreview: actions.openNotificationImagePreview,
        onOpenLink: actions.openNotificationLink,
        onSendInviteResponseWithMessage: actions.sendInviteResponseWithMessage,
        onSendNotificationResponse: actions.sendNotificationResponse
    };

    return {
        actions,
        dialogs,
        onFeedScrolledAwayChange: setFeedScrolledAway,
        sessionUnreadKeys,
        showPendingNotifications,
        filters,
        handlers,
        notificationTypeLabel,
        rowsState,
        runtime,
        sourceRowsCount,
        canMarkAllSeen,
        isMarkingAllSeen
    };
}
