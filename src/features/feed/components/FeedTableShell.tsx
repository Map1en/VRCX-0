import type { PaginationState } from '@tanstack/react-table';
import { Fragment, type MouseEvent } from 'react';
import { useTranslation } from 'react-i18next';

import {
    DataTableColumnDndProvider,
    DataTableColumnSizeColGroup,
    DataTableColumnSortableContext,
    DataTableCell,
    DataTableEmptyRow,
    DataTableHeader,
    DataTablePagination,
    DataTableRow,
    DataTableScrollArea,
    DataTableSurface,
    getDataTableSizingStyle
} from '@/components/data-table/DataTableView';
import {
    LogFilterContextMenu,
    getLogFilterRowAttributes,
    type LogFilterCommands
} from '@/components/data-table/LogFilterContextMenu';
import { ResizableTableCell } from '@/components/data-table/ResizableTableParts';
import type {
    FeedLoadStatus,
    FeedLocationActionPayload,
    FeedPaginationSetter,
    FeedRow,
    FeedTableInstance
} from '@/components/feed/feedTypes';
import { PageFooter } from '@/components/layout/PageScaffold';
import { Spinner } from '@/ui/shadcn/spinner';
import { Table, TableBody } from '@/ui/shadcn/table';

import { getFeedRowFilterTarget } from '../feedRowFilterTarget';
import { shouldSkipFeedRowToggle } from '../feedRowInteraction';
import { FeedEmptyState, type FeedEmptyFilterModel } from './FeedEmptyState';
import { FeedExpandedRow } from './FeedTableParts';

type FeedTableShellProps = {
    emptyFilterModel: FeedEmptyFilterModel;
    favoritesOnly: boolean;
    filterCommands: LogFilterCommands;
    hasMore: boolean;
    isFavoritesLoaded: boolean;
    loadStatus: FeedLoadStatus;
    loadingPreviousInstancesKey: string;
    onNewInstance(payload?: FeedLocationActionPayload): void;
    onOpenPreviousInstances(payload?: FeedLocationActionPayload): void;
    onPaginationChange: FeedPaginationSetter;
    pageSizes: number[];
    pagination: PaginationState;
    resolvePageSize(
        candidate: unknown,
        pageSizes?: number[],
        fallback?: number
    ): number;
    rows: FeedRow[];
    table: FeedTableInstance;
};

export function FeedTableShell({
    emptyFilterModel,
    favoritesOnly,
    filterCommands,
    hasMore,
    isFavoritesLoaded,
    loadStatus,
    loadingPreviousInstancesKey,
    onNewInstance,
    onOpenPreviousInstances,
    onPaginationChange,
    pageSizes,
    pagination,
    resolvePageSize,
    rows,
    table
}: FeedTableShellProps) {
    const { t } = useTranslation();

    return (
        <>
            <DataTableSurface>
                <DataTableScrollArea>
                    <DataTableColumnDndProvider table={table}>
                        <Table
                            className="table-fixed"
                            style={getDataTableSizingStyle(table)}
                        >
                            <DataTableColumnSizeColGroup table={table} />
                            <DataTableHeader table={table} />
                            <LogFilterContextMenu commands={filterCommands}>
                                <TableBody>
                                    {table.getRowModel().rows.length > 0 ? (
                                        table.getRowModel().rows.map((row) => (
                                            <Fragment key={row.id}>
                                                <DataTableRow
                                                    {...getLogFilterRowAttributes(
                                                        getFeedRowFilterTarget(
                                                            row.original,
                                                            row.original.type
                                                                ? t(
                                                                      `view.feed.filters.${row.original.type}`
                                                                  )
                                                                : '',
                                                            row.original
                                                                .displayName ||
                                                                ''
                                                        )
                                                    )}
                                                    className={
                                                        row.getCanExpand()
                                                            ? 'group/feed-row cursor-pointer'
                                                            : ''
                                                    }
                                                    onClick={
                                                        row.getCanExpand()
                                                            ? (
                                                                  event: MouseEvent<HTMLTableRowElement>
                                                              ) => {
                                                                  if (
                                                                      shouldSkipFeedRowToggle(
                                                                          event
                                                                      )
                                                                  ) {
                                                                      return;
                                                                  }
                                                                  row.toggleExpanded();
                                                              }
                                                            : undefined
                                                    }
                                                >
                                                    <DataTableColumnSortableContext
                                                        table={table}
                                                    >
                                                        {row
                                                            .getVisibleCells()
                                                            .map((cell) => (
                                                                <ResizableTableCell
                                                                    key={
                                                                        cell.id
                                                                    }
                                                                    cell={cell}
                                                                />
                                                            ))}
                                                    </DataTableColumnSortableContext>
                                                </DataTableRow>
                                                {row.getIsExpanded() ? (
                                                    <DataTableRow data-state="expanded">
                                                        <DataTableCell
                                                            colSpan={
                                                                row.getVisibleCells()
                                                                    .length
                                                            }
                                                        >
                                                            <FeedExpandedRow
                                                                loadingHistoryKey={
                                                                    loadingPreviousInstancesKey
                                                                }
                                                                onNewInstance={
                                                                    onNewInstance
                                                                }
                                                                onOpenPreviousInstances={
                                                                    onOpenPreviousInstances
                                                                }
                                                                row={
                                                                    row.original
                                                                }
                                                            />
                                                        </DataTableCell>
                                                    </DataTableRow>
                                                ) : null}
                                            </Fragment>
                                        ))
                                    ) : (
                                        <DataTableEmptyRow
                                            colSpan={
                                                table.getVisibleLeafColumns()
                                                    .length
                                            }
                                        >
                                            {loadStatus === 'running' ? (
                                                <span className="inline-flex items-center gap-2">
                                                    <Spinner />
                                                    {t(
                                                        'view.feed.loading.loading_feed_rows'
                                                    )}
                                                </span>
                                            ) : favoritesOnly &&
                                              !isFavoritesLoaded ? (
                                                t(
                                                    'view.feed.label.favorites_are_still_hydrating'
                                                )
                                            ) : loadStatus === 'error' ? (
                                                t(
                                                    'view.feed.error.feed_query_failed'
                                                )
                                            ) : (
                                                <FeedEmptyState
                                                    {...emptyFilterModel}
                                                />
                                            )}
                                        </DataTableEmptyRow>
                                    )}
                                </TableBody>
                            </LogFilterContextMenu>
                        </Table>
                    </DataTableColumnDndProvider>
                </DataTableScrollArea>
            </DataTableSurface>

            <PageFooter>
                <div className="text-muted-foreground text-sm">
                    {[
                        hasMore
                            ? ''
                            : `${rows.length} ${t('view.feed.label.rows')}`,
                        favoritesOnly ? t('view.feed.label.favorites_only') : ''
                    ]
                        .filter(Boolean)
                        .join(' · ')}
                </div>
                <DataTablePagination
                    table={table}
                    pageIndex={table.state.pagination.pageIndex}
                    pageCount={table.getPageCount() || 1}
                    totalPagesKnown={!hasMore}
                    pageSize={pagination.pageSize}
                    pageSizes={pageSizes}
                    pageSizeLabel={t('table.pagination.rows_per_page')}
                    onPageSizeChange={(value: string) =>
                        onPaginationChange({
                            pageIndex: 0,
                            pageSize: resolvePageSize(
                                value,
                                pageSizes,
                                pagination.pageSize
                            )
                        })
                    }
                />
            </PageFooter>
        </>
    );
}
