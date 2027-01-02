import { useCallback, useEffect, useMemo, useRef, useState } from 'react';

import { normalizeFeedId as normalizeId } from '@/components/feed/feedRows';
import type { FeedLoadStatus, FeedRow } from '@/components/feed/feedTypes';
import { useFeedHiddenUserFilters } from '@/components/feed/useFeedHiddenUserFilters';
import type { FeedCursor } from '@/repositories/feedPersistenceRepository';
import feedRepository from '@/repositories/feedRepository';
import type { FeedLiveMergeOptionsBuilder } from '@/services/feedLiveMergeService';
import {
    mergeFeedRowsWithLiveEntries,
    prepareFeedRowsForCommit
} from '@/services/feedLiveMergeService';
import { useFavoriteStore } from '@/state/favoriteStore';
import { useFeedLiveStore } from '@/state/feedLiveStore';
import { useOfflineRecordStore } from '@/state/offlineRecordStore';
import { usePreferencesStore } from '@/state/preferencesStore';
import { useRuntimeStore } from '@/state/runtimeStore';
import { useSessionStore } from '@/state/sessionStore';

import {
    buildFeedColumnExcludedFavoriteIds,
    buildFeedColumnFavoriteIds
} from '../feedColumnScope';
import type { FeedColumnConfig } from '../feedColumnsState';
import { subscribeFeedLiveMerge } from '../feedLiveMergeScheduler';
import {
    appendUniqueFeedRows,
    FEED_PAGE_SIZE,
    resolveLastFeedCursor
} from '../feedPaging';

export function resolveFeedColumnInitialLiveSequence(value: number) {
    return Number.isFinite(value) && value > 0 ? value : 0;
}

export function useFeedColumnRows(column: FeedColumnConfig) {
    const currentUserId = useRuntimeStore((state) => state.auth.currentUserId);
    const isFavoritesLoaded = useSessionStore(
        (state) => state.isFavoritesLoaded
    );
    const remoteFavoritesById = useFavoriteStore(
        (state) => state.remoteFavoritesById
    );
    const { excludedUserIds: hiddenExcludedUserIds, locationHiddenUserIds } =
        useFeedHiddenUserFilters();
    const feedPersistenceDisabled = usePreferencesStore(
        (state) => state.feedPersistenceDisabled
    );
    const localFriendFavorites = useFavoriteStore(
        (state) => state.localFriendFavorites
    );
    const backfillRevision = useOfflineRecordStore(
        (state) => state.backfillRevision
    );
    const [rows, setRows] = useState<FeedRow[]>([]);
    const [loadStatus, setLoadStatus] = useState<FeedLoadStatus>('idle');
    const [loadingOlder, setLoadingOlder] = useState(false);
    const [hasMore, setHasMore] = useState(true);
    const cursorRef = useRef<FeedCursor | null>(null);
    const requestIdRef = useRef(0);
    const liveMergeRequestIdRef = useRef(0);
    const liveSequenceRef = useRef(0);
    const rowsRef = useRef(rows);

    useEffect(() => {
        rowsRef.current = rows;
    }, [rows]);

    const favoriteUserIds = useMemo(
        () =>
            Array.from(
                buildFeedColumnFavoriteIds({
                    column,
                    localFriendFavorites,
                    remoteFavoritesById
                })
            ),
        [column, localFriendFavorites, remoteFavoritesById]
    );
    const excludedUserIds = useMemo(
        () => [
            ...buildFeedColumnExcludedFavoriteIds({
                column,
                localFriendFavorites,
                remoteFavoritesById
            }),
            ...hiddenExcludedUserIds
        ],
        [
            column,
            hiddenExcludedUserIds,
            localFriendFavorites,
            remoteFavoritesById
        ]
    );
    const excludedGroupKeys = column.friendScope.excludedFavoriteGroupKeys;
    const excludesFavoriteGroups = Boolean(
        excludedGroupKeys === 'all' ||
        (Array.isArray(excludedGroupKeys) && excludedGroupKeys.length)
    );

    const favoritesReady =
        (column.friendScope.kind !== 'favorites' && !excludesFavoriteGroups) ||
        isFavoritesLoaded;
    const scopeHasRows =
        column.friendScope.kind !== 'favorites' || favoriteUserIds.length > 0;
    const queryKey = useMemo(
        () =>
            JSON.stringify({
                columnId: column.id,
                currentUserId: normalizeId(currentUserId),
                excludedFavoriteUserIds: excludedUserIds,
                favoriteUserIds,
                feedTypes: column.feedTypes,
                locationHiddenUserIds,
                scope: column.friendScope
            }),
        [
            column,
            currentUserId,
            excludedUserIds,
            favoriteUserIds,
            locationHiddenUserIds
        ]
    );

    const buildMergeOptions = useCallback<FeedLiveMergeOptionsBuilder>(
        ({ liveEntries, rows }) => ({
            rows,
            userId: currentUserId || '',
            filters: column.feedTypes,
            excludedFavoriteUserIds: excludedUserIds,
            favoriteUserIds,
            locationHiddenUserIds,
            favoritesOnly: column.friendScope.kind === 'favorites',
            maxRows: Math.max(
                rows.length + liveEntries.length,
                rows.length + FEED_PAGE_SIZE
            )
        }),
        [
            column.feedTypes,
            column.friendScope.kind,
            currentUserId,
            excludedUserIds,
            favoriteUserIds,
            locationHiddenUserIds
        ]
    );

    useEffect(() => {
        const requestId = requestIdRef.current + 1;
        requestIdRef.current = requestId;
        liveMergeRequestIdRef.current += 1;
        cursorRef.current = null;
        liveSequenceRef.current = 0;
        setRows([]);
        setHasMore(true);
        setLoadingOlder(false);

        if (!normalizeId(currentUserId) || !favoritesReady) {
            setLoadStatus('idle');
            return;
        }
        if (!scopeHasRows) {
            setLoadStatus('ready');
            setHasMore(false);
            return;
        }

        setLoadStatus('running');
        const liveFeedSequenceAtRequestStart =
            resolveFeedColumnInitialLiveSequence(
                useFeedLiveStore.getState().version
            );
        liveSequenceRef.current = liveFeedSequenceAtRequestStart;
        const requestIsCurrent = () => requestIdRef.current === requestId;

        feedRepository
            .queryFeedLatest({
                userId: currentUserId || '',
                filters: column.feedTypes,
                excludedFavoriteUserIds: excludedUserIds,
                favoriteUserIds,
                locationHiddenUserIds,
                favoritesOnly: column.friendScope.kind === 'favorites',
                maxRows: FEED_PAGE_SIZE
            })
            .then(async (readModel) => {
                if (!requestIsCurrent()) {
                    return;
                }
                const pageRows = readModel.rows;
                cursorRef.current = readModel.persistedCursor ?? null;
                setHasMore(
                    !feedPersistenceDisabled &&
                        readModel.persistedHasMore === true
                );
                const merged = await mergeFeedRowsWithLiveEntries({
                    buildMergeOptions,
                    minLiveSequence: readModel.maxSequence,
                    requestIsCurrent,
                    rows: pageRows
                });
                if (!merged) {
                    return;
                }
                const commitResult = await prepareFeedRowsForCommit({
                    buildMergeOptions,
                    onMergeRound: () => {
                        liveMergeRequestIdRef.current += 1;
                    },
                    requestIsCurrent,
                    result: merged
                });
                if (!commitResult) {
                    return;
                }
                liveSequenceRef.current = Math.max(
                    commitResult.maxSequence,
                    liveFeedSequenceAtRequestStart
                );
                rowsRef.current = commitResult.rows;
                setRows(commitResult.rows);
                setLoadStatus('ready');
            })
            .catch(() => {
                if (requestIsCurrent()) {
                    setLoadStatus('error');
                    setHasMore(false);
                }
            });
    }, [
        backfillRevision,
        buildMergeOptions,
        column.feedTypes,
        column.friendScope.kind,
        currentUserId,
        excludedUserIds,
        favoriteUserIds,
        favoritesReady,
        locationHiddenUserIds,
        feedPersistenceDisabled,
        queryKey,
        scopeHasRows
    ]);

    useEffect(() => {
        liveMergeRequestIdRef.current += 1;
        if (loadStatus !== 'ready' || !normalizeId(currentUserId)) {
            return undefined;
        }
        return subscribeFeedLiveMerge(
            () => {
                const requestId = requestIdRef.current;
                const mergeRequestId = liveMergeRequestIdRef.current + 1;
                liveMergeRequestIdRef.current = mergeRequestId;
                const requestIsCurrent = () =>
                    requestIdRef.current === requestId &&
                    liveMergeRequestIdRef.current === mergeRequestId;
                mergeFeedRowsWithLiveEntries({
                    buildMergeOptions,
                    minLiveSequence: liveSequenceRef.current,
                    requestIsCurrent,
                    rows: rowsRef.current
                })
                    .then((merged) => {
                        if (!merged) {
                            return;
                        }
                        if (!requestIsCurrent()) {
                            return;
                        }
                        if (merged.maxSequence > liveSequenceRef.current) {
                            liveSequenceRef.current = merged.maxSequence;
                        }
                        rowsRef.current = merged.rows;
                        setRows(merged.rows);
                    })
                    .catch((error: unknown) => {
                        console.error(error);
                    });
            },
            (state) => state.version > liveSequenceRef.current
        );
    }, [buildMergeOptions, currentUserId, loadStatus]);

    const loadOlder = useCallback(() => {
        const cursor = cursorRef.current;
        if (
            loadingOlder ||
            loadStatus !== 'ready' ||
            !hasMore ||
            feedPersistenceDisabled ||
            !cursor ||
            !normalizeId(currentUserId)
        ) {
            return;
        }
        const requestId = requestIdRef.current;
        setLoadingOlder(true);
        feedRepository
            .queryFeedPage({
                userId: currentUserId || '',
                filters: column.feedTypes,
                excludedFavoriteUserIds: excludedUserIds,
                favoriteUserIds,
                locationHiddenUserIds,
                maxEntries: FEED_PAGE_SIZE,
                cursor
            })
            .then((pageRows) => {
                if (requestIdRef.current !== requestId) {
                    return;
                }
                cursorRef.current = resolveLastFeedCursor(pageRows);
                setHasMore(pageRows.length >= FEED_PAGE_SIZE);
                setRows((currentRows) => {
                    const nextRows = appendUniqueFeedRows(
                        currentRows,
                        pageRows
                    );
                    rowsRef.current = nextRows;
                    return nextRows;
                });
            })
            .catch(() => {
                if (requestIdRef.current === requestId) {
                    setHasMore(false);
                }
            })
            .finally(() => {
                if (requestIdRef.current === requestId) {
                    setLoadingOlder(false);
                }
            });
    }, [
        column.feedTypes,
        currentUserId,
        excludedUserIds,
        favoriteUserIds,
        locationHiddenUserIds,
        feedPersistenceDisabled,
        hasMore,
        loadingOlder,
        loadStatus
    ]);

    return {
        hasMore,
        loadOlder,
        loadingOlder,
        loadStatus,
        rows
    };
}
