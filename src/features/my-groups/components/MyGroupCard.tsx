import {
    CrownIcon,
    EyeOffIcon,
    LogOutIcon,
    MoreHorizontalIcon,
    UsersIcon
} from 'lucide-react';
import { useRef } from 'react';
import { useTranslation } from 'react-i18next';

import { groupIdForRow } from '@/components/dialogs/user-dialog/userDialogGroupRows';
import { EntityAvatar } from '@/components/EntityAvatar';
import { GroupMemberCount } from '@/components/groups/GroupMemberCount';
import { FadeInImage } from '@/components/media/FadeInImage';
import { TileShell } from '@/components/tile/TileShell';
import { cn } from '@/lib/utils';
import type { GroupMemberVisibility } from '@/platform/tauri/bindings';
import { openGroupDialog } from '@/services/dialogService';
import { convertFileUrlToImageUrl } from '@/services/entityMediaService';
import {
    TILE_SELECT_BOX,
    TILE_SELECT_TOGGLE,
    TILE_SELECT_TOGGLE_VISIBLE
} from '@/shared/constants/selectableTile';
import { HintTooltip } from '@/ui/hint-tooltip';
import { Button } from '@/ui/shadcn/button';
import { Checkbox } from '@/ui/shadcn/checkbox';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger
} from '@/ui/shadcn/dropdown-menu';

import {
    formatGroupCode,
    memberVisibility,
    type MyGroupRow as MyGroupRowModel
} from '../myGroupsRows';

const visibilityLabelKeys: Record<GroupMemberVisibility, string> = {
    visible: 'dialog.group.actions.visibility_everyone',
    friends: 'dialog.group.actions.visibility_friends',
    hidden: 'dialog.group.actions.visibility_hidden'
};

const visibilityOptions: GroupMemberVisibility[] = [
    'visible',
    'friends',
    'hidden'
];

export function MyGroupCard({
    group,
    selectionActive,
    selected,
    actionsDisabled,
    isOwner,
    onToggleSelected,
    onSetVisibility,
    onLeave
}: {
    group: MyGroupRowModel;
    selectionActive: boolean;
    selected: boolean;
    actionsDisabled: boolean;
    isOwner: boolean;
    onToggleSelected(groupId: string, checked: boolean, shift: boolean): void;
    onSetVisibility(
        group: MyGroupRowModel,
        visibility: GroupMemberVisibility
    ): void;
    onLeave(group: MyGroupRowModel): void;
}) {
    const { t } = useTranslation();
    const groupId = groupIdForRow(group);
    const shiftPressedRef = useRef(false);
    const iconUrl = group.iconUrl
        ? convertFileUrlToImageUrl(group.iconUrl, 128)
        : '';
    const bannerUrl = group.bannerUrl
        ? convertFileUrlToImageUrl(group.bannerUrl, 512)
        : '';
    const visibility = memberVisibility(group);
    const groupCode = formatGroupCode(group);
    const hasMemberCount = typeof group.memberCount === 'number';

    return (
        <div className="group/tile relative h-full min-w-0">
            <TileShell
                selected={selected}
                className="object-row h-full w-full flex-col items-stretch gap-0 p-0 text-left font-normal whitespace-normal"
                render={
                    <Button
                        type="button"
                        variant="ghost"
                        aria-pressed={selectionActive ? selected : undefined}
                        onClick={(event) => {
                            if (selectionActive) {
                                onToggleSelected(
                                    groupId,
                                    !selected,
                                    event.shiftKey
                                );
                                return;
                            }
                            openGroupDialog({
                                groupId,
                                title: group.name || undefined,
                                seedData: group
                            });
                        }}
                    />
                }
            >
                <div className="bg-muted relative aspect-[3/1] w-full overflow-hidden">
                    {bannerUrl ? (
                        <FadeInImage
                            src={bannerUrl}
                            alt=""
                            className="size-full object-cover"
                            loading="lazy"
                            fallback={
                                <span className="bg-muted block size-full" />
                            }
                        />
                    ) : null}
                </div>
                <div className="flex h-14 min-w-0 items-center gap-2 px-2.5 py-2">
                    <EntityAvatar
                        kind="group"
                        imageUrl={iconUrl}
                        size="xl"
                        className="z-10 -translate-y-4"
                    />
                    <span className="min-w-0 flex-1">
                        <span className="object-row__title block truncate text-sm leading-tight">
                            {group.name || groupId}
                        </span>
                        <span className="object-row__meta block truncate leading-tight">
                            {groupCode}
                            {groupCode && hasMemberCount ? ' · ' : null}
                            {hasMemberCount ? (
                                <GroupMemberCount count={group.memberCount} />
                            ) : null}
                        </span>
                    </span>
                    {isOwner || visibility !== 'visible' ? (
                        <span className="flex shrink-0 items-center gap-1">
                            {isOwner ? (
                                <span
                                    className="shrink-0 text-amber-400"
                                    title={t('dialog.group.label.owner_2')}
                                    aria-label={t('dialog.group.label.owner_2')}
                                >
                                    <CrownIcon
                                        className="size-3.5"
                                        aria-hidden="true"
                                    />
                                </span>
                            ) : null}
                            {visibility === 'friends' ? (
                                <span
                                    className="text-muted-foreground shrink-0"
                                    title={t(visibilityLabelKeys.friends)}
                                    aria-label={t(visibilityLabelKeys.friends)}
                                >
                                    <UsersIcon
                                        className="size-3.5"
                                        aria-hidden="true"
                                    />
                                </span>
                            ) : visibility === 'hidden' ? (
                                <span
                                    className="text-muted-foreground shrink-0"
                                    title={t(visibilityLabelKeys.hidden)}
                                    aria-label={t(visibilityLabelKeys.hidden)}
                                >
                                    <EyeOffIcon
                                        className="size-3.5"
                                        aria-hidden="true"
                                    />
                                </span>
                            ) : null}
                        </span>
                    ) : null}
                </div>
            </TileShell>
            <span
                role="presentation"
                className={cn(
                    TILE_SELECT_TOGGLE,
                    (selected || selectionActive) && TILE_SELECT_TOGGLE_VISIBLE
                )}
                onClickCapture={(event) => {
                    shiftPressedRef.current = event.shiftKey;
                }}
                onClick={(event) => event.stopPropagation()}
                onKeyDown={(event) => event.stopPropagation()}
            >
                <Checkbox
                    checked={selected}
                    className={TILE_SELECT_BOX}
                    aria-label={`${t('common.actions.select')} ${group.name || groupId}`}
                    onCheckedChange={(checked) =>
                        onToggleSelected(
                            groupId,
                            Boolean(checked),
                            shiftPressedRef.current
                        )
                    }
                />
            </span>
            {selectionActive ? null : (
                <DropdownMenu>
                    <HintTooltip label={t('view.my_groups.row_actions')}>
                        <DropdownMenuTrigger
                            render={
                                <Button
                                    type="button"
                                    size="icon-xs"
                                    variant="secondary"
                                    className="absolute top-1 right-1 opacity-0 shadow-sm transition-opacity group-focus-within/tile:opacity-100 group-hover/tile:opacity-100 disabled:invisible data-popup-open:opacity-100"
                                    disabled={actionsDisabled}
                                >
                                    <MoreHorizontalIcon data-icon="icon" />
                                </Button>
                            }
                        />
                    </HintTooltip>
                    <DropdownMenuContent align="end">
                        {visibilityOptions.map((option) => (
                            <DropdownMenuItem
                                key={option}
                                disabled={option === visibility}
                                onClick={() => onSetVisibility(group, option)}
                            >
                                {t(visibilityLabelKeys[option])}
                            </DropdownMenuItem>
                        ))}
                        {isOwner ? null : (
                            <>
                                <DropdownMenuSeparator />
                                <DropdownMenuItem
                                    variant="destructive"
                                    onClick={() => onLeave(group)}
                                >
                                    <LogOutIcon data-icon="inline-start" />
                                    {t('view.my_groups.leave')}
                                </DropdownMenuItem>
                            </>
                        )}
                    </DropdownMenuContent>
                </DropdownMenu>
            )}
        </div>
    );
}
