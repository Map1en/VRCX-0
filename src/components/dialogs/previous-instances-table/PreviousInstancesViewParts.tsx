import { useQuery } from '@tanstack/react-query';
import type { TFunction } from 'i18next';
import { CopyIcon } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import { AffinityBadge } from '@/components/affinity/AffinityBadge';
import type { AppColumnDef } from '@/components/data-table/appTable';
import { useAppTable } from '@/components/data-table/appTable';
import {
    getDataTableStorageKey,
    readPersistedTableState,
    usePersistedTableColumnSizing,
    writePersistedTableState
} from '@/components/data-table/dataTablePersistence';
import { DataTableHeaderLabel } from '@/components/data-table/DataTableSortButton';
import {
    DATA_TABLE_EMPTY_VALUE,
    DATA_TABLE_NUMERIC_CELL_CLASS_NAME,
    DATA_TABLE_PRIMARY_CELL_CLASS_NAME,
    DataTableCell,
    DataTableColumnSizeColGroup,
    DataTableHeader,
    DataTableRow,
    getDataTableSizingStyle
} from '@/components/data-table/DataTableView';
import { ResizableTableCell } from '@/components/data-table/ResizableTableParts';
import { InstanceActionBar } from '@/components/instances/InstanceActionBar';
import {
    PageBackButton,
    PageDescription,
    PageHeader,
    PageTitle,
    PageToolbar,
    PageToolbarRow
} from '@/components/layout/PageScaffold';
import { ToolbarSegmented } from '@/components/layout/ToolbarControls';
import { Location } from '@/components/Location';
import { normalizeLocationText } from '@/components/location/locationModel';
import { LocationWorld } from '@/components/LocationWorld';
import { FadeInImage } from '@/components/media/FadeInImage';
import type { LoadStatus } from '@/domain/shared/types';
import {
    formatClock,
    formatCompactDateTime,
    formatDateFilterOrFallback,
    timeToText
} from '@/lib/dateTime';
import { entityQueryPolicies, queryKeys } from '@/lib/entityQueryCache';
import { groupProfileQueryOptions } from '@/lib/groupProfileQuery';
import { useKnownUserFact, useKnownUserFacts } from '@/lib/useKnownUser';
import { useWorldSummaries } from '@/lib/useWorldSummaries';
import { cn } from '@/lib/utils';
import gameLogRepository from '@/repositories/gameLogRepository';
import userProfileRepository from '@/repositories/userProfileRepository';
import { copyTextToClipboard } from '@/services/clipboardService';
import { openGroupDialog, openUserDialog } from '@/services/dialogService';
import { openGameLogUser } from '@/services/gameLogUserDialogService';
import { accessTypeLocaleKeyMap } from '@/shared/constants/accessType';
import {
    getLocationText,
    parseLocation,
    resolveRegion,
    translateAccessType
} from '@/shared/utils/location';
import { useFavoriteStore } from '@/state/favoriteStore';
import { useFriendRosterStore } from '@/state/friendRosterStore';
import { useRuntimeStore } from '@/state/runtimeStore';
import { Alert, AlertDescription } from '@/ui/shadcn/alert';
import { Button } from '@/ui/shadcn/button';
import {
    Empty,
    EmptyContent,
    EmptyDescription,
    EmptyHeader,
    EmptyTitle
} from '@/ui/shadcn/empty';
import { Spinner } from '@/ui/shadcn/spinner';
import { Table, TableBody } from '@/ui/shadcn/table';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/ui/shadcn/tooltip';

import {
    InstanceAvatarWearSummary,
    useInstanceAvatarWearSegments
} from './InstanceAvatarWearSummary';
import { PreviousInstanceInfoChart } from './PreviousInstanceInfoChart';
import {
    createdTime,
    normalizePlayerRows,
    playerJoinMs,
    playerLeaveMs,
    playerDisplayName,
    playerUserId,
    previousInstanceVisitWindow,
    rowDuration,
    rowLocation,
    rowLocationObject,
    rowOwnerGroupId,
    rowOwnerUserId
} from './previousInstancesRows';
import type {
    PreviousInstanceKnownUser,
    PreviousInstancePlayerRow,
    PreviousInstanceRow
} from './previousInstancesRows';

const DETAILS_LOADING_INDICATOR_DELAY_MS = 150;

const PREVIOUS_INSTANCE_PLAYERS_STORAGE_KEY = getDataTableStorageKey(
    'previousInstancePlayers'
);

const PREVIOUS_INSTANCE_PLAYER_COLUMN_IDS = [
    'displayName',
    'visits',
    'joined',
    'left',
    'time'
];

function writePersistedPreviousInstancePlayersState(
    patch: Record<string, unknown>
) {
    writePersistedTableState(PREVIOUS_INSTANCE_PLAYERS_STORAGE_KEY, patch);
}

type PreviousInstancePlayerClockRow = Parameters<typeof playerJoinMs>[0];

function isSameLocalDay(leftMs: number, rightMs: number) {
    const left = new Date(leftMs);
    const right = new Date(rightMs);
    return (
        left.getFullYear() === right.getFullYear() &&
        left.getMonth() === right.getMonth() &&
        left.getDate() === right.getDate()
    );
}

function playerTimestampText(timestampMs: number, instanceStartMs: number) {
    if (!timestampMs) {
        return '—';
    }
    if (instanceStartMs && isSameLocalDay(timestampMs, instanceStartMs)) {
        return formatClock(timestampMs) || '—';
    }
    return formatCompactDateTime(timestampMs) || '—';
}

function playerJoinTimestamp(
    player: PreviousInstancePlayerClockRow,
    instanceStartMs: number
) {
    return playerTimestampText(playerJoinMs(player), instanceStartMs);
}

function playerLeaveTimestamp(
    player: PreviousInstancePlayerClockRow,
    instanceStartMs: number
) {
    return playerTimestampText(playerLeaveMs(player), instanceStartMs);
}

export function DialogEmptyState({
    title,
    description,
    action,
    className = ''
}: {
    title: ReactNode;
    description?: ReactNode;
    action?: ReactNode;
    className?: string;
}) {
    return (
        <Empty
            className={['min-h-52 border', className].filter(Boolean).join(' ')}
        >
            <EmptyHeader>
                <EmptyTitle>{title}</EmptyTitle>
                {description ? (
                    <EmptyDescription>{description}</EmptyDescription>
                ) : null}
            </EmptyHeader>
            {action ? <EmptyContent>{action}</EmptyContent> : null}
        </Empty>
    );
}

export function DialogErrorState({ children }: { children: ReactNode }) {
    return (
        <Alert variant="destructive">
            <AlertDescription>{children}</AlertDescription>
        </Alert>
    );
}

export function instanceDetailsSummary(
    row: PreviousInstanceRow | null,
    t: TFunction
) {
    const parsedLocation = parseLocation(rowLocation(row));
    const worldName =
        row?.worldName || row?.$location?.worldName || parsedLocation.worldId;
    const groupName = row?.groupName || row?.$location?.groupName || '';
    const accessTypeLabel = parsedLocation.instanceId
        ? translateAccessType(
              parsedLocation.accessTypeName,
              t,
              accessTypeLocaleKeyMap
          )
        : '';
    const locationText = getLocationText(parsedLocation, {
        hint: worldName,
        worldName,
        accessTypeLabel,
        t
    });
    const parts = [
        locationText || worldName,
        parsedLocation.instanceName ? `#${parsedLocation.instanceName}` : '',
        resolveRegion(parsedLocation).toUpperCase(),
        groupName ? `(${groupName})` : ''
    ].filter(Boolean);
    if (parts.length) {
        return parts.join(' · ');
    }
    const dateText = formatDateFilterOrFallback(
        row?.created_at || row?.createdAt,
        'long'
    );
    return dateText !== '-'
        ? dateText
        : t('dialog.previous_instances.description.instance_details');
}

function useInstanceOwnerProfile(userId: string, endpoint: string) {
    const knownUser = useKnownUserFact(userId, { endpoint });
    const knownDisplayName = String(
        knownUser?.displayName || knownUser?.username || knownUser?.name || ''
    );
    const userProfileQuery = useQuery({
        queryKey: queryKeys.user(userId, endpoint),
        queryFn: () => userProfileRepository.getUserProfile({ userId }),
        enabled: Boolean(
            userId && (!knownDisplayName || knownDisplayName === userId)
        ),
        staleTime: entityQueryPolicies.userAvatarLookup.staleTime,
        gcTime: entityQueryPolicies.userAvatarLookup.gcTime,
        retry: entityQueryPolicies.userAvatarLookup.retry,
        refetchOnWindowFocus:
            entityQueryPolicies.userAvatarLookup.refetchOnWindowFocus
    });
    const queriedUser = userProfileQuery.data;
    return {
        displayName: String(
            queriedUser?.displayName ||
                queriedUser?.username ||
                queriedUser?.name ||
                knownDisplayName ||
                userId
        ),
        seedData: queriedUser || knownUser || null
    };
}

export function PreviousInstanceWorldLocation({
    row,
    currentUserId,
    endpoint = '',
    showWorldName = true,
    showOwner = true
}: {
    row: PreviousInstanceRow;
    currentUserId?: string | null;
    endpoint?: string;
    showWorldName?: boolean;
    showOwner?: boolean;
}) {
    const locationObject = rowLocationObject(row);
    const ownerUserId = showOwner
        ? normalizeLocationText(
              locationObject.ownerUserId || locationObject.userId
          )
        : '';
    const recordedOwnerName = showOwner
        ? normalizeLocationText(
              locationObject.ownerDisplayName ||
                  row?.ownerDisplayName ||
                  row?.ownerName
          )
        : '';
    const owner = useInstanceOwnerProfile(
        recordedOwnerName ? '' : ownerUserId,
        endpoint
    );
    return (
        <LocationWorld
            locationObject={locationObject}
            grouphint={row?.groupName}
            currentUserId={currentUserId}
            worldDialogShortName={normalizeLocationText(
                locationObject.shortName
            )}
            instanceOwner={ownerUserId}
            instanceOwnerName={recordedOwnerName || owner.displayName}
            interactive={false}
            hint={row?.worldName || ''}
            showWorldName={showWorldName}
            className="max-w-full"
        />
    );
}

export function InstanceOwnerCell({
    userId,
    recordedName = '',
    endpoint = ''
}: {
    userId: string;
    recordedName?: string;
    endpoint?: string;
}) {
    const owner = useInstanceOwnerProfile(recordedName ? '' : userId, endpoint);
    const displayName = recordedName || owner.displayName;
    const seedData = owner.seedData;

    if (!userId) {
        return (
            <span className="text-content-tertiary">
                {DATA_TABLE_EMPTY_VALUE}
            </span>
        );
    }

    return (
        <Button
            type="button"
            variant="ghost"
            className="h-auto max-w-full justify-start p-0 text-left text-xs hover:bg-transparent"
            onClick={() =>
                openUserDialog({
                    userId,
                    title: displayName || undefined,
                    seedData
                })
            }
        >
            <span className="truncate">{displayName || userId}</span>
        </Button>
    );
}

export function InstanceGroupOwnerCell({
    groupId,
    groupName = '',
    endpoint = ''
}: {
    groupId: string;
    groupName?: string;
    endpoint?: string;
}) {
    const groupProfileQuery = useQuery({
        ...groupProfileQueryOptions(groupId, endpoint),
        enabled: Boolean(groupId && !groupName)
    });
    const displayName = String(
        groupName || groupProfileQuery.data?.name || groupId
    );

    return (
        <Button
            type="button"
            variant="ghost"
            className="h-auto max-w-full justify-start p-0 text-left text-xs hover:bg-transparent"
            onClick={() =>
                openGroupDialog({
                    groupId,
                    title: displayName || undefined
                })
            }
        >
            <span className="truncate">{displayName}</span>
        </Button>
    );
}

export function InstanceCreatorCell({
    row,
    endpoint = ''
}: {
    row: PreviousInstanceRow | null | undefined;
    endpoint?: string;
}) {
    const ownerUserId = rowOwnerUserId(row);
    const ownerGroupId = rowOwnerGroupId(row);
    if (!ownerUserId && ownerGroupId) {
        return (
            <InstanceGroupOwnerCell
                groupId={ownerGroupId}
                groupName={row?.groupName || ''}
                endpoint={endpoint}
            />
        );
    }
    return (
        <InstanceOwnerCell
            userId={ownerUserId}
            recordedName={normalizeLocationText(
                rowLocationObject(row).ownerDisplayName
            )}
            endpoint={endpoint}
        />
    );
}

function PreviousInstancePlayerNameButton({
    player,
    displayName,
    knownUser = null,
    isFriend = false,
    isFavorite = false
}: {
    player: PreviousInstancePlayerRow;
    displayName: string;
    knownUser?: PreviousInstanceKnownUser | null;
    isFriend?: boolean;
    isFavorite?: boolean;
}) {
    const { t } = useTranslation();
    const userId = playerUserId(player);
    const canOpenUser = Boolean(userId || displayName);

    if (!canOpenUser) {
        return (
            <span className="text-content-tertiary">
                {DATA_TABLE_EMPTY_VALUE}
            </span>
        );
    }

    return (
        <div className="grid max-w-full grid-cols-[1rem_minmax(0,1fr)] items-center gap-2">
            <AffinityBadge
                isFriend={isFriend}
                isFavorite={isFavorite}
                userId={userId}
                iconOnly
            />
            <Button
                type="button"
                variant="ghost"
                className="h-auto max-w-full min-w-0 justify-start p-0 text-left hover:bg-transparent"
                onClick={() => {
                    if (userId) {
                        openUserDialog({
                            userId,
                            title: displayName || undefined,
                            seedData: knownUser || null
                        });
                        return;
                    }
                    openGameLogUser({ ...player, displayName }, t);
                }}
            >
                <span className="truncate">{displayName || userId}</span>
            </Button>
        </div>
    );
}

function resolvePlayerDisplayName(
    player: PreviousInstancePlayerRow,
    knownPlayersById: Record<string, PreviousInstanceKnownUser>
) {
    const userId = playerUserId(player);
    const displayName = playerDisplayName(player);
    if (
        displayName &&
        displayName !== '-' &&
        displayName !== '\u2014' &&
        displayName !== userId
    ) {
        return displayName;
    }
    const knownUser = knownPlayersById[userId];
    return (
        knownUser?.displayName ||
        knownUser?.username ||
        displayName ||
        userId ||
        '-'
    );
}

function usePreviousInstancePlayerColumns({
    knownPlayersById,
    friendsById,
    favoriteIdSet,
    instanceStartMs
}: {
    knownPlayersById: Record<string, PreviousInstanceKnownUser>;
    friendsById: Record<string, unknown>;
    favoriteIdSet: Set<string>;
    instanceStartMs: number;
}) {
    const { t } = useTranslation();
    return useMemo<AppColumnDef<PreviousInstancePlayerRow>[]>(
        () => [
            {
                id: 'displayName',
                enableSorting: false,
                minSize: 120,
                size: 220,
                meta: {
                    label: t('table.previous_instances.display_name'),
                    stretch: true,
                    tableCellClassName: DATA_TABLE_PRIMARY_CELL_CLASS_NAME
                },
                header: () => (
                    <DataTableHeaderLabel>
                        {t('table.previous_instances.display_name')}
                    </DataTableHeaderLabel>
                ),
                cell: ({ row }) => (
                    <PreviousInstancePlayerNameButton
                        player={row.original}
                        displayName={resolvePlayerDisplayName(
                            row.original,
                            knownPlayersById
                        )}
                        knownUser={knownPlayersById[playerUserId(row.original)]}
                        isFriend={Boolean(
                            friendsById[playerUserId(row.original)]
                        )}
                        isFavorite={favoriteIdSet.has(
                            playerUserId(row.original)
                        )}
                    />
                )
            },
            {
                id: 'visits',
                enableSorting: false,
                minSize: 60,
                size: 80,
                meta: {
                    label: t('dialog.world.info.visits'),
                    tableCellClassName: DATA_TABLE_NUMERIC_CELL_CLASS_NAME
                },
                header: () => (
                    <DataTableHeaderLabel>
                        {t('dialog.world.info.visits')}
                    </DataTableHeaderLabel>
                ),
                cell: ({ row }) => String(row.original?.count || '-')
            },
            {
                id: 'joined',
                enableSorting: false,
                minSize: 80,
                size: 128,
                meta: { label: t('table.previous_instances.joined') },
                header: () => (
                    <DataTableHeaderLabel>
                        {t('table.previous_instances.joined')}
                    </DataTableHeaderLabel>
                ),
                cell: ({ row }) => (
                    <span className="tabular-nums">
                        {playerJoinTimestamp(row.original, instanceStartMs)}
                    </span>
                )
            },
            {
                id: 'left',
                enableSorting: false,
                minSize: 80,
                size: 128,
                meta: { label: t('table.previous_instances.left') },
                header: () => (
                    <DataTableHeaderLabel>
                        {t('table.previous_instances.left')}
                    </DataTableHeaderLabel>
                ),
                cell: ({ row }) => (
                    <span className="tabular-nums">
                        {playerLeaveTimestamp(row.original, instanceStartMs)}
                    </span>
                )
            },
            {
                id: 'time',
                enableSorting: false,
                minSize: 70,
                size: 112,
                meta: {
                    label: t('table.previous_instances.time'),
                    tableCellClassName: DATA_TABLE_NUMERIC_CELL_CLASS_NAME
                },
                header: () => (
                    <DataTableHeaderLabel>
                        {t('table.previous_instances.time')}
                    </DataTableHeaderLabel>
                ),
                cell: ({ row }) =>
                    Number(row.original?.time || 0) > 0
                        ? timeToText(Number(row.original.time))
                        : '-'
            }
        ],
        [favoriteIdSet, friendsById, instanceStartMs, knownPlayersById, t]
    );
}

function PreviousInstancePlayersTable({
    players,
    knownPlayersById,
    friendsById,
    favoriteIdSet,
    instanceStartMs,
    emptyState
}: {
    players: PreviousInstancePlayerRow[];
    knownPlayersById: Record<string, PreviousInstanceKnownUser>;
    friendsById: Record<string, unknown>;
    favoriteIdSet: Set<string>;
    instanceStartMs: number;
    emptyState: ReactNode;
}) {
    const [persistedState] = useState(() =>
        readPersistedTableState(PREVIOUS_INSTANCE_PLAYERS_STORAGE_KEY)
    );
    const [columnSizing, setColumnSizing] = usePersistedTableColumnSizing({
        columnIds: PREVIOUS_INSTANCE_PLAYER_COLUMN_IDS,
        initialValue: persistedState.columnSizing,
        writePersistedState: writePersistedPreviousInstancePlayersState
    });
    const columns = usePreviousInstancePlayerColumns({
        knownPlayersById,
        friendsById,
        favoriteIdSet,
        instanceStartMs
    });
    const table = useAppTable<PreviousInstancePlayerRow>({
        data: players,
        columns,
        state: { columnSizing },
        onColumnSizingChange: setColumnSizing,
        getRowId: (player, index) =>
            `${playerDisplayName(player)}:${playerUserId(player)}:${index}`,
        manualPagination: true,
        enableColumnResizing: true,
        columnResizeMode: 'onChange'
    });

    return (
        <div className="app-data-table vrcx-0-data-table min-h-0">
            <Table
                className="table-fixed"
                style={getDataTableSizingStyle(table)}
            >
                <DataTableColumnSizeColGroup table={table} />
                <DataTableHeader table={table} enableColumnReorder={false} />
                <TableBody>
                    {players.length ? (
                        table.getRowModel().rows.map((row) => (
                            <DataTableRow key={row.id}>
                                {row.getVisibleCells().map((cell) => (
                                    <ResizableTableCell
                                        key={cell.id}
                                        cell={cell}
                                    />
                                ))}
                            </DataTableRow>
                        ))
                    ) : (
                        <DataTableRow>
                            <DataTableCell colSpan={columns.length}>
                                {emptyState}
                            </DataTableCell>
                        </DataTableRow>
                    )}
                </TableBody>
            </Table>
        </div>
    );
}

export function CopyInstanceWorldNameButton({
    worldName,
    variant = 'ghost'
}: {
    worldName: string;
    variant?: 'ghost' | 'outline';
}) {
    const { t } = useTranslation();
    const normalizedWorldName = worldName.trim();

    if (!normalizedWorldName) {
        return null;
    }

    const label = t('dialog.previous_instances.action.copy_world_name');

    return (
        <Tooltip>
            <TooltipTrigger
                render={
                    <Button
                        type="button"
                        size="icon-xs"
                        variant={variant}
                        className="shrink-0"
                        aria-label={`${label}: ${normalizedWorldName}`}
                        onClick={() => {
                            void copyTextToClipboard(normalizedWorldName, {
                                successMessage: t(
                                    'dialog.world.dynamic.value_copied',
                                    {
                                        value: t('dialog.world.info.name')
                                    }
                                )
                            });
                        }}
                    >
                        <CopyIcon data-icon="icon" />
                    </Button>
                }
            />
            <TooltipContent>{label}</TooltipContent>
        </Tooltip>
    );
}

function InstanceSummaryHeading({
    row,
    endpoint
}: {
    row: PreviousInstanceRow | null;
    endpoint: string;
}) {
    const { t } = useTranslation();
    const location = rowLocation(row);

    const copyButton = (
        <CopyInstanceWorldNameButton worldName={row?.worldName || ''} />
    );

    if (!location) {
        return (
            <div className="flex min-w-0 items-center gap-1">
                <PageDescription className="break-words">
                    {instanceDetailsSummary(row, t)}
                </PageDescription>
                {copyButton}
            </div>
        );
    }

    return (
        <div className="text-muted-foreground flex min-w-0 items-center gap-1 text-sm">
            <Location
                location={location}
                hint={row?.worldName || ''}
                endpoint={endpoint}
                showInstanceIdInLocation
                className="min-w-0"
            />
            {copyButton}
        </div>
    );
}

export function PreviousInstanceDetailsPanel({
    row,
    onBack = null,
    showTitle = true,
    className = ''
}: {
    row: PreviousInstanceRow | null;
    onBack?: (() => void) | null;
    showTitle?: boolean;
    className?: string;
}) {
    const { t } = useTranslation();

    const currentEndpoint = useRuntimeStore(
        (state) => state.auth.currentUserEndpoint
    );
    const friendsById = useFriendRosterStore((state) => state.friendsById);
    const favoriteFriendIds = useFavoriteStore(
        (state) => state.favoriteFriendIds
    );
    const localFriendFavoritesList = useFavoriteStore(
        (state) => state.localFriendFavoritesList
    );
    const instanceStartMs = createdTime(row);
    const visitWindow = previousInstanceVisitWindow(row);
    const avatarSegments = useInstanceAvatarWearSegments(
        rowLocation(row),
        visitWindow
    );
    const [detailsViewMode, setDetailsViewMode] = useState<
        'players' | 'timeline'
    >('players');
    const [infoData, setInfoData] = useState<{
        status: LoadStatus;
        error: string;
        players: PreviousInstancePlayerRow[];
        details: PreviousInstancePlayerRow[];
    }>({
        status: 'idle',
        error: '',
        players: [],
        details: []
    });
    const playerFactIds = useMemo(() => {
        const seen = new Set();
        const ids = [];
        for (const player of [...infoData.players, ...infoData.details]) {
            const userId = playerUserId(player);
            if (!userId || seen.has(userId)) {
                continue;
            }
            seen.add(userId);
            ids.push(userId);
        }
        return ids;
    }, [infoData.details, infoData.players]);
    const knownPlayersById = useKnownUserFacts(playerFactIds, {
        endpoint: currentEndpoint
    });
    const favoriteIdSet = useMemo(
        () =>
            new Set([
                ...(favoriteFriendIds || []),
                ...(localFriendFavoritesList || [])
            ]),
        [favoriteFriendIds, localFriendFavoritesList]
    );
    const missingPlayerProfileIds = useMemo(() => {
        const ids = [];
        for (const userId of playerFactIds) {
            if (knownPlayersById[userId]?.displayName) {
                continue;
            }
            const row = [...infoData.players, ...infoData.details].find(
                (player) => playerUserId(player) === userId
            );
            const displayName = playerDisplayName(row);
            if (
                !displayName ||
                displayName === '-' ||
                displayName === '\u2014' ||
                displayName === userId
            ) {
                ids.push(userId);
            }
        }
        return ids;
    }, [infoData.details, infoData.players, knownPlayersById, playerFactIds]);

    useEffect(() => {
        setDetailsViewMode('players');
    }, [row]);

    useEffect(() => {
        if (!row) {
            setInfoData({
                status: 'idle',
                error: '',
                players: [],
                details: []
            });
            return undefined;
        }

        const location = rowLocation(row);
        if (!location) {
            setInfoData({
                status: 'ready',
                error: '',
                players: [],
                details: []
            });
            return undefined;
        }

        let active = true;
        setInfoData((current) => ({
            ...current,
            status: 'running',
            error: ''
        }));

        Promise.all([
            gameLogRepository.getPlayersFromInstance(location),
            gameLogRepository.getPlayerDetailFromInstance(location)
        ])
            .then(([players, details]) => {
                if (!active) {
                    return;
                }
                setInfoData({
                    status: 'ready',
                    error: '',
                    players: normalizePlayerRows(players),
                    details: Array.isArray(details) ? details : []
                });
            })
            .catch((error: unknown) => {
                if (!active) {
                    return;
                }
                setInfoData({
                    status: 'error',
                    error:
                        error instanceof Error
                            ? error.message
                            : t(
                                  'dialog.previous_instances.error.failed_to_load_instance_details'
                              ),
                    players: [],
                    details: []
                });
            });

        return () => {
            active = false;
        };
    }, [currentEndpoint, row, t]);

    const [showLoadingIndicator, setShowLoadingIndicator] = useState(false);
    useEffect(() => {
        if (!row || !rowLocation(row)) {
            setShowLoadingIndicator(false);
            return undefined;
        }
        setShowLoadingIndicator(false);
        const timer = window.setTimeout(() => {
            setShowLoadingIndicator(true);
        }, DETAILS_LOADING_INDICATOR_DELAY_MS);
        return () => {
            window.clearTimeout(timer);
        };
    }, [row]);

    useEffect(() => {
        if (!missingPlayerProfileIds.length) {
            return;
        }

        Promise.allSettled(
            missingPlayerProfileIds.slice(0, 50).map((userId) =>
                userProfileRepository.getUserProfile({
                    userId
                })
            )
        ).catch(() => {});
    }, [currentEndpoint, missingPlayerProfileIds]);

    const worldId = row ? parseLocation(rowLocation(row)).worldId : '';
    const worldIds = useMemo(() => (worldId ? [worldId] : []), [worldId]);
    const worldThumbnailUrl =
        useWorldSummaries(worldIds).get(worldId)?.thumbnailUrl ?? '';

    if (!row) {
        return (
            <DialogEmptyState
                title={t(
                    'dialog.previous_instances.empty.no_instance_selected'
                )}
                description={t(
                    'dialog.previous_instances.description.select_an_instance_row_to_view_its_details'
                )}
                className={cn('border-0', className)}
            />
        );
    }

    return (
        <div className={cn('flex min-h-0 flex-col overflow-hidden', className)}>
            <PageToolbar>
                <PageToolbarRow className="items-center">
                    {onBack ? (
                        <PageBackButton
                            label={t('common.actions.back')}
                            onClick={onBack}
                        />
                    ) : null}
                    {showTitle ? (
                        <PageHeader className="min-w-0 flex-1 p-0">
                            <PageTitle>
                                {t('dialog.previous_instances.info')}
                            </PageTitle>
                            <InstanceSummaryHeading
                                row={row}
                                endpoint={currentEndpoint}
                            />
                        </PageHeader>
                    ) : null}
                    <div className="ml-auto flex shrink-0 items-center gap-1">
                        {showTitle ? null : (
                            <CopyInstanceWorldNameButton
                                worldName={row?.worldName || ''}
                            />
                        )}
                        <InstanceActionBar
                            target={{
                                location: rowLocation(row),
                                worldName: row?.worldName || ''
                            }}
                            showRefresh={false}
                            showInstanceInfo={false}
                        />
                    </div>
                </PageToolbarRow>
            </PageToolbar>
            <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-hidden">
                <div className="flex shrink-0 items-start gap-4">
                    {worldId ? (
                        <div className="bg-muted h-24 w-32 shrink-0 overflow-hidden rounded-lg border">
                            {worldThumbnailUrl ? (
                                <FadeInImage
                                    src={worldThumbnailUrl}
                                    alt=""
                                    className="size-full object-cover"
                                    loading="lazy"
                                />
                            ) : null}
                        </div>
                    ) : null}
                    <dl className="flex min-w-0 flex-1 flex-wrap gap-x-10 gap-y-3 text-sm">
                        <div className="min-w-0">
                            <dt className="text-muted-foreground text-xs">
                                {t('table.previous_instances.date')}
                            </dt>
                            <dd className="mt-1 truncate font-medium tabular-nums">
                                {formatDateFilterOrFallback(
                                    row?.created_at || row?.createdAt,
                                    'long',
                                    { empty: '—', invalid: '—' }
                                )}
                            </dd>
                        </div>
                        <div className="min-w-0">
                            <dt className="text-muted-foreground text-xs">
                                {t('table.previous_instances.time')}
                            </dt>
                            <dd className="mt-1 font-medium tabular-nums">
                                {rowDuration(row)}
                            </dd>
                        </div>
                        <div className="min-w-0">
                            <dt className="text-muted-foreground text-xs">
                                {t('table.previous_instances.instance_creator')}
                            </dt>
                            <dd className="mt-1 min-w-0 font-medium">
                                {rowOwnerUserId(row) || rowOwnerGroupId(row) ? (
                                    <InstanceCreatorCell
                                        row={row}
                                        endpoint={currentEndpoint}
                                    />
                                ) : (
                                    <span className="text-muted-foreground">
                                        {'—'}
                                    </span>
                                )}
                            </dd>
                        </div>
                        <InstanceAvatarWearSummary
                            segments={avatarSegments}
                            label={t('table.previous_instances.avatars')}
                        />
                    </dl>
                </div>
                <div className="flex min-h-0 flex-1 flex-col gap-0">
                    <div className="flex shrink-0 items-center justify-between gap-3">
                        <ToolbarSegmented
                            value={detailsViewMode}
                            onValueChange={setDetailsViewMode}
                            options={[
                                {
                                    value: 'players',
                                    label: t(
                                        'dialog.previous_instances.table_view'
                                    )
                                },
                                {
                                    value: 'timeline',
                                    label: t(
                                        'dialog.previous_instances.chart_view'
                                    )
                                }
                            ]}
                        />
                        <span className="text-muted-foreground text-xs">
                            {t(
                                'dialog.previous_instances.label.players_count',
                                {
                                    count: infoData.players.length
                                }
                            )}
                        </span>
                    </div>
                    {infoData.status === 'error' ? (
                        <DialogErrorState>{infoData.error}</DialogErrorState>
                    ) : (
                        <div className="relative flex min-h-0 flex-1 flex-col">
                            {infoData.status === 'running' &&
                            showLoadingIndicator ? (
                                <div className="bg-popover text-muted-foreground pointer-events-none absolute top-1 right-1 z-10 flex items-center gap-1.5 rounded-md border px-2 py-1 text-xs shadow-sm">
                                    <Spinner className="size-3.5" />
                                    {t(
                                        'dialog.previous_instances.loading.loading_instance_details'
                                    )}
                                </div>
                            ) : null}
                            <div
                                className={cn(
                                    'flex min-h-0 flex-1 flex-col',
                                    infoData.status === 'running' &&
                                        'pointer-events-none opacity-60'
                                )}
                            >
                                {detailsViewMode === 'players' ? (
                                    <div className="min-h-0 flex-1 overflow-auto pt-2">
                                        <PreviousInstancePlayersTable
                                            players={infoData.players}
                                            knownPlayersById={knownPlayersById}
                                            friendsById={friendsById}
                                            favoriteIdSet={favoriteIdSet}
                                            instanceStartMs={instanceStartMs}
                                            emptyState={
                                                infoData.status === 'running'
                                                    ? null
                                                    : t(
                                                          'dialog.previous_instances.empty.no_player_detail_rows_for_this_instance'
                                                      )
                                            }
                                        />
                                    </div>
                                ) : (
                                    <div className="max-h-[52vh] min-h-0 flex-1 overflow-x-hidden overflow-y-auto pt-2">
                                        <PreviousInstanceInfoChart
                                            rows={infoData.details}
                                            visitWindow={visitWindow}
                                            avatarSegments={avatarSegments}
                                        />
                                    </div>
                                )}
                            </div>
                        </div>
                    )}
                </div>
            </div>
        </div>
    );
}
