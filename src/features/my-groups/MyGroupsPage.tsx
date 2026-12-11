import { ArrowUpDownIcon, LayersIcon, UsersRoundIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { groupIdForRow } from '@/components/dialogs/user-dialog/userDialogGroupRows';
import {
    userDialogGroupSortingOptions,
    type UserDialogGroupSort
} from '@/components/dialogs/user-dialog/userDialogListOptions';
import { ListSectionHeader } from '@/components/layout/ListSectionHeader';
import {
    EmptyState,
    LoadingState,
    PageBody,
    PageScaffold,
    PageToolbar,
    PageToolbarRow
} from '@/components/layout/PageScaffold';
import {
    ToolbarActions,
    ToolbarRefreshButton,
    ToolbarSearch,
    ToolbarStatus,
    ToolbarViews
} from '@/components/layout/ToolbarControls';
import { ToolPageHeader } from '@/components/layout/ToolPageHeader';
import { useClearSelectionOnEscape } from '@/lib/useClearSelectionOnEscape';
import { cn } from '@/lib/utils';
import type { GroupMemberVisibility } from '@/platform/tauri/bindings';
import { Button } from '@/ui/shadcn/button';
import { ScrollArea } from '@/ui/shadcn/scroll-area';
import {
    Select,
    SelectContent,
    SelectGroup,
    SelectItem,
    SelectTrigger,
    SelectValue
} from '@/ui/shadcn/select';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/ui/shadcn/tooltip';

import { MyGroupCard } from './components/MyGroupCard';
import { MyGroupMembershipCard } from './components/MyGroupMembershipCard';
import { MyGroupsReorderList } from './components/MyGroupsReorderList';
import { MyGroupsSelectionBar } from './components/MyGroupsSelectionBar';
import {
    isOwnGroup as isOwnGroupForUser,
    type MyGroupRow as MyGroupRowModel
} from './myGroupsRows';
import {
    useMyGroupMembershipLists,
    type MyGroupMembershipRow
} from './useMyGroupMembershipLists';
import { useMyGroupsBatchController } from './useMyGroupsBatchController';
import {
    useMyGroupsPageState,
    type MyGroupsSection
} from './useMyGroupsPageState';
import type {
    MyGroupsGroupBy,
    MyGroupsSectionKey
} from './useMyGroupsSectionPreferences';

const groupByOptions: { value: MyGroupsGroupBy; labelKey: string }[] = [
    { value: 'ownership', labelKey: 'view.my_groups.group_by_ownership' },
    { value: 'visibility', labelKey: 'view.my_groups.group_by_visibility' }
];

const GROUP_GRID_CLASS_NAME =
    'grid grid-cols-[repeat(auto-fill,minmax(14rem,1fr))] gap-2';

export function MyGroupsPage() {
    const { t } = useTranslation();
    const state = useMyGroupsPageState();
    const { selection } = state;
    const batch = useMyGroupsBatchController({
        onCompleted: () => {
            selection.clearSelection();
            void state.load(true);
        }
    });
    useClearSelectionOnEscape(selection.hasSelection, selection.clearSelection);

    const { selectedGroups } = state;
    const isOwnGroup = (group: MyGroupRowModel) =>
        isOwnGroupForUser(group, state.currentUserId);
    const membership = useMyGroupMembershipLists(state.currentUserId);
    const pendingRows = [
        ...membership.lists.invited,
        ...membership.lists.requested
    ];
    const blockedRows = membership.lists.blocked;
    const pendingSection = pendingRows.length
        ? { key: 'pending' as const, rows: pendingRows }
        : null;
    const blockedSection = blockedRows.length
        ? { key: 'blocked' as const, rows: blockedRows }
        : null;
    const sectionTitles: Record<MyGroupsSectionKey, string> = {
        own: t('view.my_groups.section_own'),
        joined: t('view.my_groups.section_joined'),
        visible: t('view.my_groups.section_visible'),
        friends: t('view.my_groups.section_friends'),
        hidden: t('view.my_groups.section_hidden'),
        pending: t('view.my_groups.section_pending'),
        blocked: t('view.my_groups.section_blocked')
    };
    const toBatchTargets = (groups: MyGroupRowModel[]) =>
        groups.map((group) => ({
            groupId: groupIdForRow(group),
            name: group.name || groupIdForRow(group)
        }));
    const leavableSelected = selectedGroups.filter(
        (group) => !isOwnGroup(group)
    );

    function renderGroupCard(group: MyGroupRowModel) {
        const groupId = groupIdForRow(group);
        return (
            <MyGroupCard
                key={groupId}
                group={group}
                selectionActive={selection.hasSelection}
                selected={selection.selectedKeysSet.has(groupId)}
                actionsDisabled={batch.busy}
                isOwner={isOwnGroup(group)}
                onToggleSelected={(targetId, checked, shift) =>
                    selection.selectItem(targetId, checked, { shift })
                }
                onSetVisibility={(target, visibility: GroupMemberVisibility) =>
                    void batch.setVisibility(
                        toBatchTargets([target]),
                        visibility
                    )
                }
                onLeave={(target) =>
                    void batch.leaveGroups(toBatchTargets([target]))
                }
            />
        );
    }

    function membershipActions(row: MyGroupMembershipRow) {
        if (row.membershipKind === 'invited') {
            return [
                {
                    label: t('view.my_groups.accept_invite'),
                    variant: 'default' as const,
                    onClick: () => void membership.acceptInvite(row)
                },
                {
                    label: t('view.my_groups.decline_invite'),
                    onClick: () => void membership.declineInvite(row)
                },
                {
                    label: t('view.my_groups.block'),
                    variant: 'ghost' as const,
                    onClick: () => void membership.blockGroup(row)
                }
            ];
        }
        if (row.membershipKind === 'requested') {
            return [
                {
                    label: t('view.my_groups.cancel_request'),
                    onClick: () => void membership.cancelRequest(row)
                }
            ];
        }
        return [
            {
                label: t('view.my_groups.unblock'),
                onClick: () => void membership.unblockGroup(row)
            }
        ];
    }

    function renderMembershipSection(
        section: {
            key: 'pending' | 'blocked';
            rows: MyGroupMembershipRow[];
        },
        isFirst: boolean
    ) {
        const open = state.openSections[section.key];
        return (
            <section key={section.key}>
                <ListSectionHeader
                    id={section.key}
                    title={sectionTitles[section.key]}
                    count={section.rows.length}
                    open={open}
                    isFirst={isFirst}
                    onToggle={() => state.toggleSection(section.key)}
                />
                {open ? (
                    <div className={cn(GROUP_GRID_CLASS_NAME, 'pt-1')}>
                        {section.rows.map((row) => (
                            <MyGroupMembershipCard
                                key={`${row.membershipKind}:${groupIdForRow(row)}`}
                                group={row}
                                disabled={Boolean(membership.busyGroupId)}
                                actions={membershipActions(row)}
                            />
                        ))}
                    </div>
                ) : null}
            </section>
        );
    }

    function renderSection(section: MyGroupsSection, isFirst: boolean) {
        return (
            <section key={section.key}>
                <ListSectionHeader
                    id={section.key}
                    title={sectionTitles[section.key]}
                    count={section.groups.length}
                    open={section.open}
                    isFirst={isFirst}
                    onToggle={() => state.toggleSection(section.key)}
                />
                {section.open ? (
                    <div className={cn(GROUP_GRID_CLASS_NAME, 'pt-1')}>
                        {section.groups.map(renderGroupCard)}
                    </div>
                ) : null}
            </section>
        );
    }

    return (
        <PageScaffold className="relative">
            <ToolPageHeader toolKey="my-groups" />
            <PageToolbar>
                {state.reorderMode ? (
                    <PageToolbarRow>
                        <ToolbarViews className="min-w-0">
                            <ToolbarStatus className="min-w-0 truncate">
                                {t('view.my_groups.reorder_title')}
                            </ToolbarStatus>
                        </ToolbarViews>
                        <ToolbarSearch
                            value={state.reorderSearch}
                            onValueChange={state.setReorderSearch}
                            placeholder={t('dialog.user.action.search_groups')}
                            disabled={state.reorderLoading}
                        />
                        <ToolbarActions>
                            <Button
                                type="button"
                                size="sm"
                                variant="ghost"
                                disabled={state.orderSaving}
                                onClick={state.cancelReorder}
                            >
                                {t('common.actions.cancel')}
                            </Button>
                            <Button
                                type="button"
                                size="sm"
                                disabled={
                                    state.orderSaving || state.reorderLoading
                                }
                                onClick={() => void state.saveReorder()}
                            >
                                {t('view.my_groups.reorder_done')}
                            </Button>
                        </ToolbarActions>
                    </PageToolbarRow>
                ) : (
                    <PageToolbarRow>
                        <ToolbarViews className="min-w-0 flex-wrap">
                            <Select<UserDialogGroupSort>
                                value={state.sort}
                                onValueChange={(value) => {
                                    if (value) {
                                        state.setSort(value);
                                    }
                                }}
                                items={userDialogGroupSortingOptions.map(
                                    (option) => ({
                                        value: option.value,
                                        label: t(option.name)
                                    })
                                )}
                            >
                                <SelectTrigger className="max-w-56 min-w-40 shrink-0">
                                    <span className="flex min-w-0 items-center gap-2">
                                        <ArrowUpDownIcon className="text-muted-foreground size-4 shrink-0" />
                                        <SelectValue />
                                    </span>
                                </SelectTrigger>
                                <SelectContent>
                                    <SelectGroup>
                                        {userDialogGroupSortingOptions.map(
                                            (option) => (
                                                <SelectItem
                                                    key={option.value}
                                                    value={option.value}
                                                    disabled={
                                                        option.value ===
                                                            'inGame' &&
                                                        !state.orderCapable
                                                    }
                                                >
                                                    {t(option.name)}
                                                </SelectItem>
                                            )
                                        )}
                                    </SelectGroup>
                                </SelectContent>
                            </Select>
                            <Select<MyGroupsGroupBy>
                                value={state.groupBy}
                                onValueChange={(value) => {
                                    if (value) {
                                        state.setGroupBy(value);
                                    }
                                }}
                                items={groupByOptions.map((option) => ({
                                    value: option.value,
                                    label: t(option.labelKey)
                                }))}
                            >
                                <SelectTrigger
                                    className="max-w-56 min-w-40 shrink-0"
                                    aria-label={t('view.my_groups.group_by')}
                                >
                                    <span className="flex min-w-0 items-center gap-2">
                                        <LayersIcon className="text-muted-foreground size-4 shrink-0" />
                                        <SelectValue />
                                    </span>
                                </SelectTrigger>
                                <SelectContent>
                                    <SelectGroup>
                                        {groupByOptions.map((option) => (
                                            <SelectItem
                                                key={option.value}
                                                value={option.value}
                                            >
                                                {t(option.labelKey)}
                                            </SelectItem>
                                        ))}
                                    </SelectGroup>
                                </SelectContent>
                            </Select>
                            <ToolbarStatus className="whitespace-nowrap tabular-nums">
                                {t('view.my_groups.group_count', {
                                    count: state.groups.length
                                })}
                            </ToolbarStatus>
                        </ToolbarViews>
                        <ToolbarSearch
                            value={state.search}
                            onValueChange={state.setSearch}
                            placeholder={t('dialog.user.action.search_groups')}
                        />
                        <ToolbarActions>
                            <ToolbarRefreshButton
                                onRefresh={() => {
                                    void state.load(true);
                                    void membership.load();
                                }}
                                loading={state.status === 'running'}
                                disabled={batch.busy}
                            />
                            <Tooltip disabled={state.orderCapable}>
                                <TooltipTrigger
                                    render={
                                        <span
                                            className="inline-flex"
                                            tabIndex={
                                                state.orderCapable
                                                    ? undefined
                                                    : 0
                                            }
                                        />
                                    }
                                >
                                    <Button
                                        type="button"
                                        size="sm"
                                        variant="outline"
                                        disabled={
                                            batch.busy ||
                                            !state.orderCapable ||
                                            !state.groups.length
                                        }
                                        onClick={() =>
                                            void state.enterReorderMode()
                                        }
                                    >
                                        {t('view.my_groups.reorder_mode')}
                                    </Button>
                                </TooltipTrigger>
                                <TooltipContent>
                                    {t('view.my_groups.order_unavailable', {
                                        reason:
                                            state.registryPrefs.reason ||
                                            t(
                                                'view.my_groups.order_unavailable_reason_fallback'
                                            )
                                    })}
                                </TooltipContent>
                            </Tooltip>
                        </ToolbarActions>
                    </PageToolbarRow>
                )}
                {state.reorderMode ? (
                    <p className="text-muted-foreground px-1.5 text-xs">
                        {state.isGameRunning
                            ? t('view.my_groups.order_game_running')
                            : state.reorderDragEnabled
                              ? t('view.my_groups.order_hint')
                              : t('view.my_groups.order_search_hint')}
                    </p>
                ) : null}
            </PageToolbar>
            <PageBody>
                {state.reorderMode ? (
                    state.reorderLoading ? (
                        <LoadingState variant="page" />
                    ) : state.reorderRows.length ? (
                        <ScrollArea className="min-h-0 flex-1">
                            <MyGroupsReorderList
                                rows={state.reorderRows}
                                total={state.reorderTotal}
                                dragEnabled={state.reorderDragEnabled}
                                disabled={state.orderSaving}
                                onMove={state.moveGroup}
                                onMoveToEdge={state.moveGroupToOrderEdge}
                            />
                        </ScrollArea>
                    ) : (
                        <EmptyState
                            icon={UsersRoundIcon}
                            title={
                                state.reorderSearch
                                    ? t('view.my_groups.empty_search')
                                    : t('view.my_groups.empty_title')
                            }
                        />
                    )
                ) : state.status === 'running' && !state.groups.length ? (
                    <LoadingState variant="page" />
                ) : state.status === 'error' ? (
                    <EmptyState description={state.error}>
                        <Button
                            type="button"
                            size="sm"
                            variant="outline"
                            onClick={() => void state.load(true)}
                        >
                            {t('common.action.retry')}
                        </Button>
                    </EmptyState>
                ) : state.visibleGroups.length ||
                  pendingSection ||
                  blockedSection ? (
                    <ScrollArea className="min-h-0 flex-1">
                        <div
                            className={cn(
                                'flex flex-col gap-1 p-0.5',
                                selection.hasSelection && 'pb-14'
                            )}
                        >
                            {pendingSection
                                ? renderMembershipSection(pendingSection, true)
                                : null}
                            {state.sections.map((section, index) =>
                                renderSection(
                                    section,
                                    index === 0 && !pendingSection
                                )
                            )}
                            {blockedSection
                                ? renderMembershipSection(
                                      blockedSection,
                                      !pendingSection && !state.sections.length
                                  )
                                : null}
                        </div>
                    </ScrollArea>
                ) : (
                    <EmptyState
                        icon={UsersRoundIcon}
                        title={t('view.my_groups.empty_title')}
                        description={
                            state.search
                                ? t('view.my_groups.empty_search')
                                : t('view.my_groups.empty_description')
                        }
                    />
                )}
            </PageBody>
            {!state.reorderMode && (selection.hasSelection || batch.busy) ? (
                <MyGroupsSelectionBar
                    selectedCount={selectedGroups.length}
                    leavableCount={leavableSelected.length}
                    allSelected={selection.isAllSelected}
                    busy={batch.busy}
                    progress={batch.progress}
                    onSelectAll={selection.toggleSelectAll}
                    onClearSelection={selection.clearSelection}
                    onSetVisibility={(visibility) =>
                        void batch.setVisibility(
                            toBatchTargets(selectedGroups),
                            visibility
                        )
                    }
                    onLeave={() =>
                        void batch.leaveGroups(toBatchTargets(leavableSelected))
                    }
                />
            ) : null}
        </PageScaffold>
    );
}
