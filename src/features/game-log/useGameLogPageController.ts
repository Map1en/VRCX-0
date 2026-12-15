import { useEffect, useMemo } from 'react';

import { useAppTable } from '@/components/data-table/appTable';
import type { LogFilterCommands } from '@/components/data-table/LogFilterContextMenu';
import { sortTableRowsByDateAndType } from '@/components/data-table/sortRowsByDateAndType';
import { GAME_LOG_SESSION_LIMIT_MAX } from '@/components/game-log/gameLogTypes';
import { useShiftKeyHeld } from '@/components/keyboard/useShiftKeyHeld';
import { canPageGameLogSearch } from '@/repositories/gameLogRepository';
import { useRuntimeStore } from '@/state/runtimeStore';

import { useGameLogColumns } from './components/GameLogColumns';
import { resolveGameLogFilterType } from './gameLogFilterCommands';
import { useGameLogAnnotations } from './useGameLogAnnotations';
import { useGameLogFilters } from './useGameLogFilters';
import { useGameLogPreviousInstancesDialog } from './useGameLogPreviousInstancesDialog';
import { useGameLogRowActions } from './useGameLogRowActions';
import { useGameLogRows } from './useGameLogRows';
import { useGameLogTableState } from './useGameLogTableState';

export function useGameLogPageController() {
    const filters = useGameLogFilters();
    const {
        applySearch,
        availableFilterTypes,
        queryFilterTypes,
        setActiveSelectedTypes
    } = filters;
    const rowFilterCommands = useMemo<LogFilterCommands>(() => {
        const toFilterType = (type: string) =>
            availableFilterTypes.find(
                (filterType) => filterType === resolveGameLogFilterType(type)
            ) ?? null;
        const currentTypes = queryFilterTypes.length
            ? queryFilterTypes
            : availableFilterTypes;
        return {
            onlyUser: (userId) => applySearch(userId),
            canFilterType: (type) => toFilterType(type) !== null,
            onlyType: (type) => {
                const filterType = toFilterType(type);
                if (filterType) {
                    setActiveSelectedTypes([filterType]);
                }
            },
            canExcludeType: (type) =>
                currentTypes.some(
                    (filterType) => filterType !== toFilterType(type)
                ),
            excludeType: (type) =>
                setActiveSelectedTypes(
                    currentTypes.filter(
                        (filterType) => filterType !== toFilterType(type)
                    )
                ),
            onlyWorld: (worldId) => applySearch(worldId)
        };
    }, [
        applySearch,
        availableFilterTypes,
        queryFilterTypes,
        setActiveSelectedTypes
    ]);
    const tableState = useGameLogTableState({
        deferredSearchQuery: filters.deferredSearchQuery,
        sessionDateFrom: filters.sessionDateFrom,
        sessionDateTo: filters.sessionDateTo,
        sessionFavoritesOnly: filters.sessionFavoritesOnly,
        sessionSelectedTypes: filters.sessionSelectedTypes,
        tableFavoritesOnly: filters.tableFavoritesOnly,
        tableSelectedTypes: filters.tableSelectedTypes,
        viewMode: filters.viewMode
    });
    const rowsState = useGameLogRows({
        deferredSearchQuery: filters.deferredSearchQuery,
        favoritesOnly: filters.favoritesOnly,
        filters: filters.queryFilterTypes,
        loadAllSearchResults:
            filters.viewMode === 'table' &&
            canPageGameLogSearch(filters.deferredSearchQuery) &&
            tableState.sorting.some(
                ({ id, desc }) => id !== 'created_at' || !desc
            ),
        preferencesReady:
            filters.preferencesReady && tableState.preferencesReady,
        refreshToken: filters.refreshToken,
        sessionDateFrom: filters.sessionDateFrom,
        sessionDateTo: filters.sessionDateTo,
        sessionLimit: tableState.sessionLimit,
        viewMode: filters.viewMode
    });
    const { pagination, setPagination, sorting } = tableState;
    const sortedRows = useMemo(
        () => sortTableRowsByDateAndType(rowsState.rows, sorting),
        [rowsState.rows, sorting]
    );
    const pageRows = useMemo(() => {
        const start = pagination.pageIndex * pagination.pageSize;
        return sortedRows.slice(start, start + pagination.pageSize);
    }, [sortedRows, pagination.pageIndex, pagination.pageSize]);
    const annotations = useGameLogAnnotations({
        rows: pageRows
    });
    const rowActions = useGameLogRowActions({
        removeRowByKey: rowsState.removeRowByKey
    });
    const previousInstancesDialog = useGameLogPreviousInstancesDialog();
    const shiftHeld = useShiftKeyHeld();
    const columns = useGameLogColumns({
        deletingGameLogKey: rowActions.deletingGameLogKey,
        loadingPreviousInstancesKey: previousInstancesDialog.loadingKey,
        onCopyDetail: rowActions.copyGameLogDetail,
        onDeleteRow: rowActions.deleteGameLogRow,
        onOpenPreviousInstances:
            previousInstancesDialog.openPreviousInstancesForRow,
        shiftHeld
    });
    const isGameRunning = useRuntimeStore(
        (state) => state.gameState.isGameRunning === true
    );
    const table = useAppTable({
        data: annotations.annotatedRows,
        columns,
        manualPagination: true,
        manualSorting: true,
        rowCount: rowsState.rows.length,
        getRowId: (row) => `${row.type}:${row.rowId}`,
        state: {
            columnOrder: tableState.columnOrder,
            columnSizing: tableState.columnSizing,
            columnVisibility: tableState.columnVisibility,
            pagination: tableState.pagination,
            sorting: tableState.sorting
        },
        onSortingChange: tableState.setSorting,
        onPaginationChange: tableState.setPagination,
        onColumnVisibilityChange: tableState.setColumnVisibility,
        onColumnOrderChange: tableState.setColumnOrder,
        onColumnSizingChange: tableState.setColumnSizing,
        enableColumnResizing: true,
        columnResizeMode: 'onChange',
        meta: {
            columnOrderLocked: tableState.columnOrderLocked,
            setColumnOrderLocked: tableState.setColumnOrderLocked
        }
    });

    const queryFilterTypesKey = filters.queryFilterTypes.join(',');

    useEffect(() => {
        setPagination((current) =>
            current.pageIndex === 0 ? current : { ...current, pageIndex: 0 }
        );
    }, [
        filters.deferredSearchQuery,
        filters.favoritesOnly,
        filters.refreshToken,
        filters.viewMode,
        queryFilterTypesKey,
        sorting,
        setPagination
    ]);

    useEffect(() => {
        const maxPageIndex = Math.max(
            0,
            Math.ceil(rowsState.rows.length / pagination.pageSize) - 1
        );
        if (pagination.pageIndex > maxPageIndex) {
            setPagination((current) =>
                current.pageIndex > maxPageIndex
                    ? { ...current, pageIndex: maxPageIndex }
                    : current
            );
        }
    }, [
        rowsState.rows.length,
        pagination.pageIndex,
        pagination.pageSize,
        setPagination
    ]);

    const { hasMore, loadOlder } = rowsState;
    const onLastLoadedPage =
        (pagination.pageIndex + 1) * pagination.pageSize >=
        rowsState.rows.length;
    useEffect(() => {
        if (filters.viewMode === 'table' && hasMore && onLastLoadedPage) {
            loadOlder();
        }
    }, [filters.viewMode, hasMore, loadOlder, onLastLoadedPage]);

    const pageCount = Math.max(1, table.getPageCount());
    const isLoading =
        rowsState.loadStatus === 'running' &&
        (filters.viewMode === 'sessions'
            ? rowsState.sessions.length === 0
            : rowsState.rows.length === 0);
    const isLoadingMoreSessions =
        rowsState.loadStatus === 'running' &&
        filters.viewMode === 'sessions' &&
        rowsState.sessions.length > 0;
    const hasMoreSessions =
        filters.viewMode === 'sessions' &&
        rowsState.sessions.length >= tableState.sessionLimit &&
        tableState.sessionLimit < GAME_LOG_SESSION_LIMIT_MAX;
    const isError =
        rowsState.loadStatus === 'error' &&
        (filters.viewMode === 'sessions'
            ? rowsState.sessions.length === 0
            : rowsState.rows.length === 0);

    return {
        annotations,
        filters,
        rowFilterCommands,
        isError,
        isGameRunning,
        isLoading,
        isLoadingMoreSessions,
        hasMoreSessions,
        pageCount,
        previousInstancesDialog,
        rowActions,
        rowsState,
        table,
        tableState
    };
}
