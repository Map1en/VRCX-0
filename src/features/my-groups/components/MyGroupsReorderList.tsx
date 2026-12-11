import {
    closestCenter,
    DndContext,
    KeyboardSensor,
    PointerSensor,
    useSensor,
    useSensors,
    type DragEndEvent
} from '@dnd-kit/core';
import {
    rectSortingStrategy,
    SortableContext,
    sortableKeyboardCoordinates,
    useSortable
} from '@dnd-kit/sortable';
import { CSS } from '@dnd-kit/utilities';
import {
    ArrowDownToLineIcon,
    ArrowUpToLineIcon,
    GripVerticalIcon
} from 'lucide-react';
import { memo, useMemo } from 'react';
import { useTranslation } from 'react-i18next';

import { groupIdForRow } from '@/components/dialogs/user-dialog/userDialogGroupRows';
import { EntityAvatar } from '@/components/EntityAvatar';
import { useStableEvent } from '@/lib/useStableEvent';
import { cn } from '@/lib/utils';
import { convertFileUrlToImageUrl } from '@/services/entityMediaService';
import { HintTooltip } from '@/ui/hint-tooltip';
import { Button } from '@/ui/shadcn/button';

import type { GroupOrderEdge } from '../myGroupsOrder';
import { formatGroupCode, type MyGroupRow } from '../myGroupsRows';

export interface MyGroupsReorderRow {
    group: MyGroupRow;
    position: number;
}

const edgeButtons = [
    {
        edge: 'top',
        icon: ArrowUpToLineIcon,
        labelKey: 'view.my_groups.move_to_top'
    },
    {
        edge: 'bottom',
        icon: ArrowDownToLineIcon,
        labelKey: 'view.my_groups.move_to_bottom'
    }
] as const;

const MyGroupsReorderItemContent = memo(function MyGroupsReorderItemContent({
    groupId,
    name,
    iconUrl,
    groupCode,
    position,
    total,
    disabled,
    edgeActionsOnHover,
    onMoveToEdge
}: {
    groupId: string;
    name: string;
    iconUrl: string;
    groupCode: string;
    position: number;
    total: number;
    disabled: boolean;
    edgeActionsOnHover: boolean;
    onMoveToEdge(groupId: string, edge: GroupOrderEdge): void;
}) {
    const { t } = useTranslation();

    return (
        <>
            <span className="text-muted-foreground w-6 shrink-0 text-right text-xs tabular-nums">
                {position}
            </span>
            <EntityAvatar
                kind="group"
                imageUrl={iconUrl ? convertFileUrlToImageUrl(iconUrl, 128) : ''}
                size="lg"
            />
            <span className="min-w-0 flex-1">
                <span className="block truncate text-sm leading-tight">
                    {name}
                </span>
                {groupCode ? (
                    <span className="text-muted-foreground block truncate text-xs leading-tight">
                        {groupCode}
                    </span>
                ) : null}
            </span>
            {edgeButtons.map(({ edge, icon: Icon, labelKey }) => {
                const label = t(labelKey);
                return (
                    <HintTooltip key={edge} label={label}>
                        <Button
                            type="button"
                            variant="ghost"
                            size="icon-xs"
                            className={cn(
                                'shrink-0 transition-opacity',
                                edgeActionsOnHover &&
                                    'group-focus-within/row:opacity-100 pointer-fine:opacity-0 pointer-fine:group-hover/row:opacity-100'
                            )}
                            aria-label={`${label}: ${name}`}
                            onPointerDown={(event) => event.stopPropagation()}
                            disabled={
                                disabled ||
                                position === (edge === 'top' ? 1 : total)
                            }
                            onClick={() => onMoveToEdge(groupId, edge)}
                        >
                            <Icon data-icon="icon" />
                        </Button>
                    </HintTooltip>
                );
            })}
        </>
    );
});

function MyGroupsReorderItem({
    row,
    total,
    dragEnabled,
    disabled,
    onMoveToEdge
}: {
    row: MyGroupsReorderRow;
    total: number;
    dragEnabled: boolean;
    disabled: boolean;
    onMoveToEdge(groupId: string, edge: GroupOrderEdge): void;
}) {
    const { t } = useTranslation();
    const { group, position } = row;
    const groupId = groupIdForRow(group);
    const name = group.name || groupId;
    const {
        attributes,
        listeners,
        setNodeRef,
        setActivatorNodeRef,
        transform,
        transition,
        isDragging
    } = useSortable({ id: groupId, disabled: !dragEnabled || disabled });

    return (
        <li
            ref={setNodeRef}
            {...(dragEnabled ? listeners : undefined)}
            style={{
                transform: CSS.Translate.toString(transform),
                transition
            }}
            className={cn(
                'group/row rounded-object border-object-border bg-object-surface hover:border-object-border-hover hover:bg-object-surface-hover relative flex min-w-0 items-center gap-1.5 border py-1 pr-1 pl-0.5 transition-colors',
                dragEnabled &&
                    !disabled &&
                    'cursor-grab touch-none active:cursor-grabbing',
                isDragging && 'z-10 opacity-60 shadow-lg'
            )}
        >
            {dragEnabled ? (
                <Button
                    ref={setActivatorNodeRef}
                    {...attributes}
                    type="button"
                    variant="ghost"
                    size="icon-xs"
                    disabled={disabled}
                    aria-label={t('view.my_groups.drag_handle', { name })}
                    className="text-muted-foreground/60 shrink-0 hover:bg-transparent"
                >
                    <GripVerticalIcon data-icon="icon" />
                </Button>
            ) : (
                <span className="size-6 shrink-0" />
            )}
            <MyGroupsReorderItemContent
                groupId={groupId}
                name={name}
                iconUrl={group.iconUrl || ''}
                groupCode={formatGroupCode(group)}
                position={position}
                total={total}
                disabled={disabled}
                edgeActionsOnHover={dragEnabled}
                onMoveToEdge={onMoveToEdge}
            />
        </li>
    );
}

export function MyGroupsReorderList({
    rows,
    total,
    dragEnabled,
    disabled,
    onMove,
    onMoveToEdge
}: {
    rows: MyGroupsReorderRow[];
    total: number;
    dragEnabled: boolean;
    disabled: boolean;
    onMove(groupId: string, overGroupId: string): void;
    onMoveToEdge(groupId: string, edge: GroupOrderEdge): void;
}) {
    const sensors = useSensors(
        useSensor(PointerSensor, {
            activationConstraint: {
                distance: 4
            }
        }),
        useSensor(KeyboardSensor, {
            coordinateGetter: sortableKeyboardCoordinates
        })
    );
    const handleMoveToEdge = useStableEvent(onMoveToEdge);
    const rowIds = useMemo(
        () => rows.map((row) => groupIdForRow(row.group)),
        [rows]
    );

    function handleDragEnd({ active, over }: DragEndEvent) {
        if (over && active.id !== over.id) {
            onMove(String(active.id), String(over.id));
        }
    }

    return (
        <DndContext
            sensors={sensors}
            collisionDetection={closestCenter}
            onDragEnd={handleDragEnd}
        >
            <SortableContext items={rowIds} strategy={rectSortingStrategy}>
                <ol className="grid grid-cols-[repeat(auto-fill,minmax(16rem,1fr))] gap-1.5 p-0.5 pb-4">
                    {rows.map((row) => (
                        <MyGroupsReorderItem
                            key={groupIdForRow(row.group)}
                            row={row}
                            total={total}
                            dragEnabled={dragEnabled}
                            disabled={disabled}
                            onMoveToEdge={handleMoveToEdge}
                        />
                    ))}
                </ol>
            </SortableContext>
        </DndContext>
    );
}
