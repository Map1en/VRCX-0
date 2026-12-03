import {
    ArrowUpRightIcon,
    CopyIcon,
    MoreHorizontalIcon,
    Trash2Icon
} from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { InstanceActionBar } from '@/components/instances/InstanceActionBar';
import { PageBackButton } from '@/components/layout/PageScaffold';
import {
    ToolbarActions,
    ToolbarIconButton,
    ToolbarSearch,
    ToolbarStatus
} from '@/components/layout/ToolbarControls';
import { StaticLocation } from '@/components/location/StaticLocation';
import type { UserFact } from '@/domain/users/userFacts';
import { formatDateFilterOrFallback, formatDateTime } from '@/lib/dateTime';
import { queryKeys } from '@/lib/entityQueryCache';
import { groupProfileQueryOptions } from '@/lib/groupProfileQuery';
import { queryClient } from '@/lib/queryClient';
import { useKnownUserFacts } from '@/lib/useKnownUser';
import { cn } from '@/lib/utils';
import gameLogRepository from '@/repositories/gameLogRepository';
import { copyTextToClipboard } from '@/services/clipboardService';
import { toast } from '@/services/toastService';
import { useModalStore } from '@/state/modalStore';
import { useRuntimeStore } from '@/state/runtimeStore';
import { HintTooltip } from '@/ui/hint-tooltip';
import { Button } from '@/ui/shadcn/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuSeparator,
    DropdownMenuTrigger
} from '@/ui/shadcn/dropdown-menu';

import {
    DIALOG_INSTANCE_HISTORY_LIMIT,
    type PreviousInstanceRow,
    rowDuration,
    rowLocation,
    rowMatchesSearch,
    rowOwnerGroupId,
    rowOwnerUserId,
    sortPreviousInstanceRows
} from './previousInstancesRows';
import {
    DialogEmptyState,
    InstanceCreatorCell,
    PreviousInstanceDetailsPanel,
    PreviousInstanceWorldLocation
} from './PreviousInstancesViewParts';

export type DialogInstanceHistoryVariant = 'user' | 'world' | 'group';

const ENTER_FORWARD =
    'animate-in fade-in-0 slide-in-from-right-1 duration-[160ms] ease-[cubic-bezier(0.23,1,0.32,1)] motion-reduce:slide-in-from-right-0';

const ROW_DATE_FORMAT: Intl.DateTimeFormatOptions = {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit'
};

function rowDisplayedSearchText(
    row: PreviousInstanceRow,
    knownOwners: Readonly<Record<string, UserFact>>
) {
    const ownerUserId = rowOwnerUserId(row);
    const ownerGroupId = rowOwnerGroupId(row);
    const queriedOwner = ownerUserId
        ? queryClient.getQueryData<{ displayName?: string } | null>(
              queryKeys.user(ownerUserId, '')
          )
        : null;
    const queriedGroup = ownerGroupId
        ? queryClient.getQueryData(
              groupProfileQueryOptions(ownerGroupId, '').queryKey
          )
        : null;
    return [
        formatDateTime(row?.created_at || row?.createdAt, ROW_DATE_FORMAT),
        ownerUserId ? knownOwners[ownerUserId]?.displayName : '',
        queriedOwner?.displayName,
        queriedGroup?.name
    ]
        .filter(Boolean)
        .join(' ');
}

const ENTER_BACK =
    'animate-in fade-in-0 slide-in-from-left-1 duration-[160ms] ease-[cubic-bezier(0.23,1,0.32,1)] motion-reduce:slide-in-from-left-0';

function InstanceHistoryRowLocation({
    row,
    variant
}: {
    row: PreviousInstanceRow;
    variant: DialogInstanceHistoryVariant;
}) {
    const currentUserId = useRuntimeStore((state) => state.auth.currentUserId);
    const location = rowLocation(row);
    if (!location) {
        return '-';
    }
    if (variant === 'world') {
        return (
            <PreviousInstanceWorldLocation
                row={row}
                currentUserId={currentUserId}
                showWorldName={false}
                showOwner={false}
            />
        );
    }
    return (
        <StaticLocation
            location={location}
            hint={row?.worldName || ''}
            showGroupLink={false}
            disableTooltip
        />
    );
}

function InstanceHistoryListRow<TRow extends PreviousInstanceRow>({
    row,
    variant,
    onOpenDetails,
    onCopyLocation,
    onDelete
}: {
    row: TRow;
    variant: DialogInstanceHistoryVariant;
    onOpenDetails: (row: TRow) => void;
    onCopyLocation: (row: TRow) => void;
    onDelete: (row: TRow) => void;
}) {
    const { t } = useTranslation();
    const location = rowLocation(row);
    const createdAt = row?.created_at || row?.createdAt;
    const moreActionsLabel = t('dialog.previous_instances.action.more_actions');

    return (
        <div className="relative col-span-full grid min-h-9 grid-cols-subgrid items-center rounded-md px-2 text-xs">
            <button
                type="button"
                onClick={() => onOpenDetails(row)}
                aria-label={t(
                    'dialog.previous_instances.description.open_instance_details'
                )}
                className="focus-visible:ring-ring/50 absolute inset-0 rounded-md transition-colors duration-[120ms] outline-none hover:bg-(--state-hover-surface) focus-visible:ring-2 motion-reduce:transition-none"
            />
            <span
                className="text-muted-foreground pointer-events-none relative tabular-nums"
                title={formatDateFilterOrFallback(createdAt, 'long')}
            >
                {formatDateTime(createdAt, ROW_DATE_FORMAT) || '-'}
            </span>
            <div className="pointer-events-none relative min-w-0">
                <InstanceHistoryRowLocation row={row} variant={variant} />
            </div>
            <div className="pointer-events-none relative flex min-w-0 *:pointer-events-auto">
                <InstanceCreatorCell row={row} />
            </div>
            <span className="pointer-events-none relative min-w-14 text-right whitespace-nowrap tabular-nums">
                {rowDuration(row)}
            </span>
            <div className="relative flex items-center gap-0.5">
                <InstanceActionBar
                    target={{
                        location,
                        worldName: row?.worldName || ''
                    }}
                    showRefresh={false}
                    showInstanceInfo={false}
                />
                <DropdownMenu>
                    <HintTooltip label={moreActionsLabel}>
                        <DropdownMenuTrigger
                            render={
                                <Button
                                    type="button"
                                    size="icon-xs"
                                    variant="ghost"
                                >
                                    <MoreHorizontalIcon data-icon="icon" />
                                </Button>
                            }
                        />
                    </HintTooltip>
                    <DropdownMenuContent align="end">
                        <DropdownMenuItem
                            disabled={!location}
                            onClick={() => onCopyLocation(row)}
                        >
                            <CopyIcon />
                            {t(
                                'dialog.previous_instances.action.copy_instance_id'
                            )}
                        </DropdownMenuItem>
                        <DropdownMenuSeparator />
                        <DropdownMenuItem
                            variant="destructive"
                            disabled={!location}
                            onClick={() => onDelete(row)}
                        >
                            <Trash2Icon />
                            {t('common.actions.delete')}
                        </DropdownMenuItem>
                    </DropdownMenuContent>
                </DropdownMenu>
            </div>
        </div>
    );
}

export function DialogInstanceHistoryList<TRow extends PreviousInstanceRow>({
    instances = [],
    variant,
    truncatedLimit = null,
    onRowsChange = null,
    onOpenFullHistory = null,
    onBack = null,
    className = ''
}: {
    className?: string;
    onBack?: (() => void) | null;
    instances?: TRow[];
    onOpenFullHistory?: ((search: string) => void) | null;
    onRowsChange?: ((rows: TRow[]) => void) | null;
    truncatedLimit?: number | null;
    variant: DialogInstanceHistoryVariant;
}) {
    const { t } = useTranslation();
    const confirm = useModalStore((state) => state.confirm);
    const [rows, setRows] = useState<TRow[]>([]);
    const [search, setSearch] = useState('');
    const [detailRow, setDetailRow] = useState<TRow | null>(null);
    const [enterClassName, setEnterClassName] = useState('');

    useEffect(() => {
        setRows(instances);
        setSearch('');
        setDetailRow(null);
        setEnterClassName('');
    }, [instances]);

    const query = search.trim();
    const ownerUserIds = useMemo(
        () => rows.map((row) => rowOwnerUserId(row)).filter(Boolean),
        [rows]
    );
    const knownOwners = useKnownUserFacts(ownerUserIds);
    const matchedRows = useMemo(() => {
        const nextRows = query
            ? rows.filter((row) =>
                  rowMatchesSearch(
                      row,
                      query,
                      rowDisplayedSearchText(row, knownOwners)
                  )
              )
            : rows;
        return sortPreviousInstanceRows(nextRows, 'date', true);
    }, [rows, query, knownOwners]);
    const visibleRows = matchedRows.slice(0, DIALOG_INSTANCE_HISTORY_LIMIT);

    const isTruncated =
        truncatedLimit !== null && rows.length >= truncatedLimit;
    const isCapped = matchedRows.length > DIALOG_INSTANCE_HISTORY_LIMIT;
    const openFullLabel = t('view.instance_history.action.open_full');

    function openDetails(row: TRow) {
        setEnterClassName(ENTER_FORWARD);
        setDetailRow(row);
    }

    function closeDetails() {
        setEnterClassName(ENTER_BACK);
        setDetailRow(null);
    }

    function copyLocation(row: TRow) {
        const location = rowLocation(row);
        if (!location) {
            return;
        }
        void copyTextToClipboard(location, {
            successMessage: t(
                'dialog.previous_instances.success.instance_id_copied'
            ),
            errorMessage: t(
                'dialog.previous_instances.error.failed_to_copy_instance_id'
            )
        });
    }

    async function deleteRow(row: TRow) {
        const location = rowLocation(row);
        if (!location) {
            return;
        }
        const result = await confirm({
            title: t(
                'dialog.previous_instances_table.modal.delete_instance_record'
            ),
            description: location,
            destructive: true,
            confirmText: t('common.actions.delete'),
            cancelText: t('common.actions.cancel')
        });
        if (!result.ok) {
            return;
        }

        if (
            variant === 'user' &&
            (!Array.isArray(row.events) || row.events.length === 0)
        ) {
            toast.add({
                type: 'error',
                title: t(
                    'dialog.previous_instances.error.this_user_instance_row_cannot_be_deleted_without_event_ids'
                )
            });
            return;
        }

        try {
            if (variant === 'user') {
                await gameLogRepository.deleteGameLogInstance({
                    location,
                    events: row.events
                });
            } else {
                await gameLogRepository.deleteGameLogInstanceByInstanceId({
                    location
                });
            }
            const nextRows = rows.filter((item) => item !== row);
            setRows(nextRows);
            onRowsChange?.(nextRows);
            setDetailRow((current) => (current === row ? null : current));
            toast.add({
                type: 'success',
                title: t(
                    'dialog.previous_instances.success.instance_record_deleted'
                )
            });
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t(
                              'dialog.previous_instances_table.toast.failed_to_delete_instance_record'
                          )
            });
        }
    }

    if (detailRow) {
        return (
            <div
                className={cn(
                    'flex min-h-0 flex-col',
                    className,
                    enterClassName
                )}
            >
                <PreviousInstanceDetailsPanel
                    row={detailRow}
                    onBack={closeDetails}
                    className="flex-1"
                />
            </div>
        );
    }

    return (
        <div
            className={cn(
                'flex min-h-0 flex-col gap-3',
                className,
                enterClassName
            )}
        >
            <div className="flex flex-wrap items-center gap-2">
                {onBack ? (
                    <>
                        <PageBackButton
                            label={t('dialog.user.info.header')}
                            onClick={onBack}
                        />
                        <span className="text-muted-foreground text-sm font-medium">
                            {t('dialog.previous_instances.header')}
                        </span>
                    </>
                ) : null}
                <ToolbarStatus className="mr-auto tabular-nums">
                    {query ? `${matchedRows.length}/${rows.length}` : null}
                </ToolbarStatus>
                <ToolbarSearch
                    value={search}
                    onValueChange={setSearch}
                    placeholder={t(
                        'dialog.previous_instances.search_placeholder'
                    )}
                />
                {onOpenFullHistory ? (
                    <ToolbarActions>
                        <ToolbarIconButton
                            icon={ArrowUpRightIcon}
                            label={openFullLabel}
                            onClick={() => onOpenFullHistory(query)}
                        />
                    </ToolbarActions>
                ) : null}
            </div>
            {visibleRows.length ? (
                <div className="grid max-h-[33rem] min-h-0 flex-1 grid-cols-[9rem_minmax(0,1fr)_8rem_auto_auto] content-start gap-x-3 overflow-auto rounded-md border px-1 pb-1">
                    <div className="text-muted-foreground sticky top-0 z-10 col-span-full grid h-8 grid-cols-subgrid items-center bg-[var(--entity-dialog-ground,var(--popover))] px-2 text-xs font-medium">
                        <span className="truncate">
                            {t('table.previous_instances.date')}
                        </span>
                        <span className="truncate">
                            {variant === 'world'
                                ? t('table.previous_instances.instance_name')
                                : t('table.previous_instances.world')}
                        </span>
                        <span className="truncate">
                            {t('table.previous_instances.instance_creator')}
                        </span>
                        <span className="text-right whitespace-nowrap">
                            {t('table.previous_instances.time')}
                        </span>
                        <span />
                    </div>
                    {visibleRows.map((row, index) => (
                        <InstanceHistoryListRow
                            key={`${rowLocation(row)}:${row?.id || row?.created_at || row?.createdAt || index}`}
                            row={row}
                            variant={variant}
                            onOpenDetails={openDetails}
                            onCopyLocation={copyLocation}
                            onDelete={deleteRow}
                        />
                    ))}
                </div>
            ) : (
                <DialogEmptyState
                    title={t(
                        'dialog.previous_instances.empty.no_instance_records'
                    )}
                    description={
                        query ? t('empty_state.search_no_results') : undefined
                    }
                    className="min-h-40 flex-none"
                />
            )}
            {isTruncated && onOpenFullHistory ? (
                <button
                    type="button"
                    onClick={() => onOpenFullHistory(query)}
                    className="text-muted-foreground hover:text-foreground focus-visible:ring-ring/50 rounded-md text-center text-xs transition-colors duration-[120ms] outline-none focus-visible:ring-2 motion-reduce:transition-none"
                >
                    {query
                        ? t(
                              'dialog.previous_instances.label.search_limited_to_recent',
                              { count: rows.length }
                          )
                        : t(
                              'dialog.previous_instances.label.showing_recent_only',
                              { count: rows.length }
                          )}
                </button>
            ) : isCapped ? (
                <span className="text-muted-foreground text-center text-xs">
                    {t('dialog.previous_instances.label.showing_recent_count', {
                        count: DIALOG_INSTANCE_HISTORY_LIMIT
                    })}
                </span>
            ) : null}
        </div>
    );
}
