import { FlagIcon, HistoryIcon } from 'lucide-react';
import { useState, type ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import {
    ContextMenu,
    ContextMenuContent,
    ContextMenuItem,
    ContextMenuTrigger
} from '@/ui/shadcn/context-menu';

export interface GroupModerationHistoryUser {
    id: string;
    name: string;
}

const HISTORY_USER_ROW_SELECTOR = '[data-moderation-user-id]';

export function groupModerationHistoryRowAttributes(
    userId: string,
    name: string
) {
    if (!userId) {
        return {};
    }
    return {
        'data-moderation-user-id': userId,
        'data-moderation-user-name': name || userId
    };
}

export function readGroupModerationHistoryUser(
    target: unknown
): GroupModerationHistoryUser | null {
    const row =
        target instanceof Element
            ? target.closest<HTMLElement>(HISTORY_USER_ROW_SELECTOR)
            : null;
    const id = row?.dataset.moderationUserId;
    if (!row || !id) {
        return null;
    }
    return { id, name: row.dataset.moderationUserName || id };
}

export function GroupModerationUserHistoryMenu({
    onReport,
    onShowHistory,
    children
}: {
    onReport?: (user: GroupModerationHistoryUser) => void;
    onShowHistory?: (user: GroupModerationHistoryUser) => void;
    children: ReactElement;
}) {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);
    const [user, setUser] = useState<GroupModerationHistoryUser | null>(null);

    if (!onShowHistory && !onReport) {
        return children;
    }

    return (
        <ContextMenu
            open={open}
            onOpenChange={(nextOpen, eventDetails) => {
                if (!nextOpen) {
                    setOpen(false);
                    return;
                }
                const nextUser = readGroupModerationHistoryUser(
                    eventDetails.event?.target
                );
                if (!nextUser) {
                    return;
                }
                setUser(nextUser);
                setOpen(true);
            }}
        >
            <ContextMenuTrigger render={children} />
            <ContextMenuContent className="w-56">
                {onShowHistory ? (
                    <ContextMenuItem
                        onClick={() => {
                            if (user) {
                                onShowHistory(user);
                            }
                        }}
                    >
                        <HistoryIcon />
                        <span className="min-w-0 flex-1 truncate">
                            {t('dialog.group_member_moderation.group_history')}
                        </span>
                    </ContextMenuItem>
                ) : null}
                {onReport ? (
                    <ContextMenuItem
                        variant="destructive"
                        onClick={() => {
                            if (user) {
                                onReport(user);
                            }
                        }}
                    >
                        <FlagIcon />
                        <span className="min-w-0 flex-1 truncate">
                            {t('dialog.user.actions.report_user')}
                        </span>
                    </ContextMenuItem>
                ) : null}
            </ContextMenuContent>
        </ContextMenu>
    );
}
