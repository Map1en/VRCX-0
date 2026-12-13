import { useState, type ReactElement } from 'react';
import { useTranslation } from 'react-i18next';

import {
    buildLogFilterItems,
    LOG_FILTER_ROW_SELECTOR,
    LogFilterMenuGroup,
    readLogFilterTarget,
    type LogFilterCommands,
    type LogFilterMenuItem
} from '@/components/data-table/LogFilterContextMenu';
import {
    ContextMenu,
    ContextMenuContent,
    ContextMenuTrigger
} from '@/ui/shadcn/context-menu';

import type { GroupModerationHistoryUser } from './GroupModerationUserHistoryMenu';

export function groupModerationLogActorAttributes(
    actorId: string,
    actorName: string
) {
    if (!actorId) {
        return {};
    }
    return {
        'data-moderation-actor-id': actorId,
        'data-moderation-actor-name': actorName || actorId
    };
}

export function GroupModerationLogsContextMenu({
    commands,
    onShowModeratorActions,
    children
}: {
    commands: LogFilterCommands;
    onShowModeratorActions: (actor: GroupModerationHistoryUser) => void;
    children: ReactElement;
}) {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);
    const [items, setItems] = useState<LogFilterMenuItem[]>([]);

    return (
        <ContextMenu
            open={open}
            onOpenChange={(nextOpen, eventDetails) => {
                if (!nextOpen) {
                    setOpen(false);
                    return;
                }
                const eventTarget = eventDetails.event?.target;
                const row =
                    eventTarget instanceof Element
                        ? eventTarget.closest<HTMLElement>(
                              LOG_FILTER_ROW_SELECTOR
                          )
                        : null;
                if (!row) {
                    return;
                }
                const nextItems: LogFilterMenuItem[] = [];
                const actorId = row.dataset.moderationActorId;
                if (actorId) {
                    const actor = {
                        id: actorId,
                        name: row.dataset.moderationActorName || actorId
                    };
                    nextItems.push({
                        key: 'only-moderator',
                        label: t(
                            'dialog.group_member_moderation.show_moderator_actions',
                            { value: actor.name }
                        ),
                        onSelect: () => onShowModeratorActions(actor)
                    });
                }
                nextItems.push(
                    ...buildLogFilterItems(
                        readLogFilterTarget(row),
                        commands,
                        t
                    )
                );
                if (!nextItems.length) {
                    return;
                }
                setItems(nextItems);
                setOpen(true);
            }}
        >
            <ContextMenuTrigger render={children} />
            <ContextMenuContent className="w-56">
                <LogFilterMenuGroup items={items} />
            </ContextMenuContent>
        </ContextMenu>
    );
}
