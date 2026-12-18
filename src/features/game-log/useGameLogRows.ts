import {
    useCallback,
    useEffect,
    useEffectEvent,
    useMemo,
    useRef,
    useState
} from 'react';
import { useTranslation } from 'react-i18next';

import {
    getGameLogRowKey,
    mergeGameLogSessionHead
} from '@/components/game-log/gameLogRows';
import {
    GAME_LOG_LIVE_REFRESH_THROTTLE_MS,
    GAME_LOG_SESSION_HEAD_QUERY_LIMIT
} from '@/components/game-log/gameLogTypes';
import type {
    GameLogLoadStatus,
    GameLogRow,
    GameLogSession,
    GameLogViewMode
} from '@/components/game-log/gameLogTypes';
import { buildFavoriteIdSet } from '@/domain/favorites/favoriteIdSet';
import { userFacingErrorMessage } from '@/lib/errorDisplay';
import { useThrottledValue } from '@/lib/useThrottledValue';
import type { GameLogRowCursor } from '@/platform/tauri/bindings';
import gameLogRepository, {
    canPageGameLogSearch,
    type GameLogFilterType
} from '@/repositories/gameLogRepository';
import { useFavoriteStore } from '@/state/favoriteStore';
import { usePreferencesStore } from '@/state/preferencesStore';
import { useRuntimeStore } from '@/state/runtimeStore';
import { useSessionStore } from '@/state/sessionStore';

type GameLogSessionQuery = NonNullable<
    Parameters<typeof gameLogRepository.queryLatestSessions>[0]
>;

type GameLogSearchPageQuery = Omit<
    Parameters<typeof gameLogRepository.queryGameLogSearchPage>[0],
    'cursor'
>;

function appendUniqueGameLogRows(
    currentRows: GameLogRow[],
    pageRows: readonly GameLogRow[],
    position: 'start' | 'end'
) {
    const seenKeys = new Set(currentRows.map(getGameLogRowKey));
    const nextRows = pageRows.filter(
        (row) => !seenKeys.has(getGameLogRowKey(row))
    );
    if (nextRows.length === 0) {
        return currentRows;
    }
    return position === 'start'
        ? [...nextRows, ...currentRows]
        : [...currentRows, ...nextRows];
}

function isGameLogRow(value: unknown): value is GameLogRow {
    return Boolean(value && typeof value === 'object' && !Array.isArray(value));
}

type UseGameLogRowsOptions = {
    deferredSearchQuery: string;
    favoritesOnly: boolean;
    filters: readonly GameLogFilterType[];
    loadAllSearchResults: boolean;
    preferencesReady: boolean;
    refreshToken: number;
    sessionDateFrom: string;
    sessionDateTo: string;
    sessionLimit: number;
    viewMode: GameLogViewMode;
};

export function useGameLogRows({
    deferredSearchQuery,
    favoritesOnly,
    filters,
    loadAllSearchResults,
    preferencesReady,
    refreshToken,
    sessionDateFrom,
    sessionDateTo,
    sessionLimit,
    viewMode
}: UseGameLogRowsOptions) {
    const { t } = useTranslation();
    const currentUserId = useRuntimeStore((state) => state.auth.currentUserId);
    const addGameLogEventCount = useRuntimeStore(
        (state) => state.runtimeEvents.addGameLogEvent.count
    );
    const throttledGameLogEventCount = useThrottledValue(
        addGameLogEventCount,
        GAME_LOG_LIVE_REFRESH_THROTTLE_MS
    );
    const gameLogDisabled = usePreferencesStore(
        (state) => state.gameLogDisabled
    );
    const isFavoritesLoaded = useSessionStore(
        (state) => state.isFavoritesLoaded
    );
    const localFriendFavorites = useFavoriteStore(
        (state) => state.localFriendFavorites
    );
    const remoteFavoriteFriendIds = useFavoriteStore(
        (state) => state.favoriteFriendIds
    );
    const favoriteIdSet = useMemo(
        () => buildFavoriteIdSet(remoteFavoriteFriendIds, localFriendFavorites),
        [localFriendFavorites, remoteFavoriteFriendIds]
    );
    const requestIdRef = useRef(0);
    const [rows, setRows] = useState<GameLogRow[]>([]);
    const [sessions, setSessions] = useState<GameLogSession[]>([]);
    const [loadStatus, setLoadStatus] = useState<GameLogLoadStatus>('idle');
    const [detail, setDetail] = useState('');
    const [liveReloadToken, setLiveReloadToken] = useState(0);
    const [hasMore, setHasMore] = useState(false);
    const [loadingOlder, setLoadingOlder] = useState(false);
    const searchPageQueryRef = useRef<GameLogSearchPageQuery | null>(null);
    const searchCursorRef = useRef<GameLogRowCursor | null>(null);
    const removedRowKeysRef = useRef(new Set<string>());
    const fullLoadRunningRef = useRef(false);
    const liveReloadQueuedRef = useRef(false);
    const liveSessionQueryRef = useRef<GameLogSessionQuery | null>(null);
    const headRefreshQueuedRef = useRef(false);
    const headRefreshRunningRef = useRef(false);
    const seenLiveEventCountRef = useRef(throttledGameLogEventCount);

    const drainSessionHeadRefresh = useEffectEvent(() => {
        function drain() {
            if (
                !headRefreshQueuedRef.current ||
                fullLoadRunningRef.current ||
                headRefreshRunningRef.current
            ) {
                return;
            }
            headRefreshQueuedRef.current = false;
            const liveQuery = liveSessionQueryRef.current;
            if (!liveQuery) {
                return;
            }
            const requestId = requestIdRef.current;
            headRefreshRunningRef.current = true;
            void gameLogRepository
                .queryLatestSessions({
                    ...liveQuery,
                    limit: GAME_LOG_SESSION_HEAD_QUERY_LIMIT,
                    liveHead: true
                })
                .then((head) => {
                    if (requestIdRef.current !== requestId) {
                        return;
                    }
                    setSessions((current) =>
                        mergeGameLogSessionHead(
                            current,
                            head,
                            liveQuery.limit ?? current.length
                        )
                    );
                })
                .catch(() => {
                    if (requestIdRef.current === requestId) {
                        setLiveReloadToken((current) => current + 1);
                    }
                })
                .finally(() => {
                    headRefreshRunningRef.current = false;
                    drain();
                });
        }
        drain();
    });

    const mergeSearchPageHead = useEffectEvent(
        (headRows: readonly GameLogRow[], headHasMore: boolean) => {
            const removedKeys = removedRowKeysRef.current;
            const loadedKeys = new Set(rows.map(getGameLogRowKey));
            const reachesLoadedRows = headRows.some((row) => {
                const key = getGameLogRowKey(row);
                return loadedKeys.has(key) || removedKeys.has(key);
            });
            if (headHasMore && rows.length > 0 && !reachesLoadedRows) {
                setLiveReloadToken((current) => current + 1);
                return;
            }
            setRows((current) =>
                appendUniqueGameLogRows(
                    current,
                    headRows.filter(
                        (row) => !removedKeys.has(getGameLogRowKey(row))
                    ),
                    'start'
                )
            );
        }
    );

    const refreshSearchPageHead = useEffectEvent(
        (searchPageQuery: GameLogSearchPageQuery) => {
            const requestId = requestIdRef.current;
            void gameLogRepository
                .queryGameLogSearchPage({ ...searchPageQuery, cursor: null })
                .then((head) => {
                    if (requestIdRef.current !== requestId) {
                        return;
                    }
                    mergeSearchPageHead(head.rows, head.nextCursor !== null);
                })
                .catch(() => {
                    if (requestIdRef.current === requestId) {
                        setLiveReloadToken((current) => current + 1);
                    }
                });
        }
    );

    const handleLiveGameLogEvent = useEffectEvent(() => {
        if (viewMode === 'sessions' && loadStatus !== 'error') {
            headRefreshQueuedRef.current = true;
            drainSessionHeadRefresh();
            return;
        }
        const searchPageQuery = searchPageQueryRef.current;
        if (searchPageQuery && loadStatus === 'ready') {
            refreshSearchPageHead(searchPageQuery);
            return;
        }
        if (fullLoadRunningRef.current) {
            liveReloadQueuedRef.current = true;
            return;
        }
        setLiveReloadToken((current) => current + 1);
    });

    useEffect(() => {
        if (seenLiveEventCountRef.current === throttledGameLogEventCount) {
            return;
        }
        seenLiveEventCountRef.current = throttledGameLogEventCount;
        handleLiveGameLogEvent();
    }, [throttledGameLogEventCount]);

    useEffect(() => {
        const requestId = requestIdRef.current + 1;
        requestIdRef.current = requestId;
        fullLoadRunningRef.current = false;
        liveReloadQueuedRef.current = false;
        liveSessionQueryRef.current = null;
        searchPageQueryRef.current = null;
        searchCursorRef.current = null;
        setHasMore(false);
        setLoadingOlder(false);
        if (!preferencesReady || !currentUserId) {
            if (!currentUserId) {
                setRows([]);
                setSessions([]);
                setLoadStatus('idle');
                setDetail(
                    t(
                        'view.game_log.empty.no_authenticated_user_is_available_for_the_game_log_snapshot'
                    )
                );
            }
            return;
        }
        if (favoritesOnly && !isFavoritesLoaded) {
            setRows([]);
            setSessions([]);
            setLoadStatus('idle');
            setDetail(
                t('view.game_log.description.favorites_are_still_hydrating')
            );
            return;
        }
        const favoriteUserIds = favoritesOnly ? Array.from(favoriteIdSet) : [];
        setLoadStatus('running');
        setDetail('');
        fullLoadRunningRef.current = true;
        const query = {
            currentUserId,
            search: deferredSearchQuery,
            filters,
            favoriteUserIds,
            dateFrom: viewMode === 'sessions' ? sessionDateFrom : '',
            dateTo: viewMode === 'sessions' ? sessionDateTo : '',
            limit: viewMode === 'sessions' ? sessionLimit : undefined
        };
        const loadRows = async () => {
            if (viewMode === 'sessions') {
                const nextSessions =
                    await gameLogRepository.queryLatestSessions(query);
                if (requestIdRef.current !== requestId) {
                    return;
                }
                liveSessionQueryRef.current = query;
                setSessions(nextSessions);
                setRows([]);
            } else if (
                !loadAllSearchResults &&
                canPageGameLogSearch(query.search)
            ) {
                const searchPageQuery = {
                    currentUserId,
                    search: query.search,
                    filters,
                    favoriteUserIds
                };
                const page = await gameLogRepository.queryGameLogSearchPage({
                    ...searchPageQuery,
                    cursor: null
                });
                if (requestIdRef.current !== requestId) {
                    return;
                }
                searchPageQueryRef.current = searchPageQuery;
                searchCursorRef.current = page.nextCursor;
                setHasMore(page.nextCursor !== null);
                setRows(page.rows);
                setSessions([]);
            } else {
                const nextRows = await gameLogRepository.queryGameLog(query);
                if (requestIdRef.current !== requestId) {
                    return;
                }
                setRows(
                    Array.isArray(nextRows) ? nextRows.filter(isGameLogRow) : []
                );
                setSessions([]);
            }
            setLoadStatus('ready');
            setDetail('');
        };
        void loadRows()
            .catch((error: unknown) => {
                if (requestIdRef.current !== requestId) {
                    return;
                }
                setRows([]);
                setSessions([]);
                setLoadStatus('error');
                setDetail(
                    userFacingErrorMessage(
                        error,
                        t('view.game_log.error.game_log_failed_to_load')
                    )
                );
            })
            .finally(() => {
                if (requestIdRef.current !== requestId) {
                    return;
                }
                fullLoadRunningRef.current = false;
                if (liveReloadQueuedRef.current) {
                    liveReloadQueuedRef.current = false;
                    setLiveReloadToken((current) => current + 1);
                    return;
                }
                drainSessionHeadRefresh();
            });
    }, [
        liveReloadToken,
        currentUserId,
        deferredSearchQuery,
        favoriteIdSet,
        favoritesOnly,
        filters,
        isFavoritesLoaded,
        loadAllSearchResults,
        preferencesReady,
        refreshToken,
        sessionDateFrom,
        sessionDateTo,
        sessionLimit,
        t,
        viewMode
    ]);

    const loadOlder = useCallback(() => {
        const searchPageQuery = searchPageQueryRef.current;
        const cursor = searchCursorRef.current;
        if (
            loadingOlder ||
            loadStatus !== 'ready' ||
            !hasMore ||
            !searchPageQuery ||
            !cursor
        ) {
            return;
        }
        const requestId = requestIdRef.current;
        setLoadingOlder(true);
        gameLogRepository
            .queryGameLogSearchPage({ ...searchPageQuery, cursor })
            .then((page) => {
                if (requestIdRef.current !== requestId) {
                    return;
                }
                searchCursorRef.current = page.nextCursor;
                setHasMore(page.nextCursor !== null);
                setRows((current) =>
                    appendUniqueGameLogRows(current, page.rows, 'end')
                );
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
    }, [hasMore, loadStatus, loadingOlder]);

    const removeRowByKey = useCallback((rowKey: string) => {
        removedRowKeysRef.current.add(rowKey);
        setRows((currentRows) =>
            currentRows.filter((entry) => getGameLogRowKey(entry) !== rowKey)
        );
    }, []);

    return {
        currentUserId,
        detail,
        gameLogDisabled,
        hasMore,
        isFavoritesLoaded,
        loadOlder,
        loadStatus,
        rows,
        sessions,
        removeRowByKey
    };
}
