import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import {
    groupIdForRow,
    sortUserGroupRows
} from '@/components/dialogs/user-dialog/userDialogGroupRows';
import type { UserDialogGroupSort } from '@/components/dialogs/user-dialog/userDialogListOptions';
import type { LoadStatus } from '@/domain/shared/types';
import { userFacingErrorMessage } from '@/lib/errorDisplay';
import { useTileSelectionState } from '@/lib/useTileSelectionState';
import { commands } from '@/platform/tauri/bindings';
import groupProfileRepository from '@/repositories/groupProfileRepository';
import { toSearchKey } from '@/services/confusables';
import { toast } from '@/services/toastService';
import { useMyGroupsRevisionStore } from '@/state/myGroupsRevisionStore';
import { useRuntimeStore } from '@/state/runtimeStore';

import {
    moveGroupInOrder,
    moveGroupToEdge,
    normalizeGroupOrder,
    type GroupOrderEdge
} from './myGroupsOrder';
import { isOwnGroup, memberVisibility, type MyGroupRow } from './myGroupsRows';
import {
    useMyGroupsSectionPreferences,
    type MyGroupsGroupBy,
    type MyGroupsSectionKey
} from './useMyGroupsSectionPreferences';

export interface MyGroupsSection {
    key: MyGroupsSectionKey;
    groups: MyGroupRow[];
    open: boolean;
}

const sectionLayouts: Record<
    MyGroupsGroupBy,
    {
        keys: MyGroupsSectionKey[];
        keyOf(
            group: MyGroupRow,
            currentUserId: string | null
        ): MyGroupsSectionKey;
    }
> = {
    ownership: {
        keys: ['own', 'joined'],
        keyOf: (group, currentUserId) =>
            isOwnGroup(group, currentUserId) ? 'own' : 'joined'
    },
    visibility: {
        keys: ['hidden', 'friends', 'visible'],
        keyOf: (group) => memberVisibility(group)
    }
};

function matchesSearch(group: MyGroupRow, query: string) {
    if (!query) {
        return true;
    }
    const needle = query.trim().toLowerCase();
    if (!needle) {
        return true;
    }
    return (
        toSearchKey(group.name || '').includes(toSearchKey(needle)) ||
        (group.shortCode || '').toLowerCase().includes(needle)
    );
}

export function useMyGroupsPageState() {
    const { t } = useTranslation();
    const currentUserId = useRuntimeStore((state) => state.auth.currentUserId);
    const registryPrefs = useRuntimeStore(
        (state) => state.hostCapabilities.registryPrefs
    );
    const isGameRunning = useRuntimeStore(
        (state) => state.gameState.isGameRunning === true
    );

    const [groups, setGroups] = useState<MyGroupRow[]>([]);
    const [status, setStatus] = useState<LoadStatus>('idle');
    const [error, setError] = useState('');
    const [search, setSearch] = useState('');
    const [sort, setSortValue] = useState<UserDialogGroupSort>(() =>
        registryPrefs.state === 'available' ? 'inGame' : 'alphabetical'
    );
    const [reorderMode, setReorderMode] = useState(false);
    const [draftOrder, setDraftOrder] = useState<string[] | null>(null);
    const [reorderSearch, setReorderSearch] = useState('');
    const [inGameOrder, setInGameOrder] = useState<string[]>([]);
    const [orderSaving, setOrderSaving] = useState(false);
    const { groupBy, openSections, setGroupBy, toggleSection } =
        useMyGroupsSectionPreferences();
    const loadSequenceRef = useRef(0);
    const orderRefreshSequenceRef = useRef(0);
    const reorderSequenceRef = useRef(0);
    const sortManuallyChangedRef = useRef(false);

    const orderCapable = registryPrefs.state === 'available';

    useEffect(() => {
        if (orderCapable && !sortManuallyChangedRef.current) {
            setSortValue('inGame');
        }
    }, [orderCapable]);

    const load = useCallback(
        async (force = false) => {
            if (!currentUserId) {
                setGroups([]);
                setStatus('idle');
                return;
            }
            const sequence = loadSequenceRef.current + 1;
            loadSequenceRef.current = sequence;
            setStatus('running');
            setError('');
            try {
                const rows = await groupProfileRepository.getUserGroups({
                    userId: currentUserId,
                    force
                });
                if (loadSequenceRef.current !== sequence) {
                    return;
                }
                setGroups(rows);
                setStatus('ready');
            } catch (loadError) {
                if (loadSequenceRef.current !== sequence) {
                    return;
                }
                setError(
                    userFacingErrorMessage(
                        loadError,
                        t('common.error.failed_to_load_data')
                    )
                );
                setStatus('error');
            }
        },
        [currentUserId, t]
    );

    const groupsRevision = useMyGroupsRevisionStore((state) => state.revision);

    useEffect(() => {
        void load(groupsRevision > 0);
    }, [load, groupsRevision]);

    const groupIds = useMemo(
        () => groups.map((group) => groupIdForRow(group)).filter(Boolean),
        [groups]
    );

    const refreshInGameOrder = useCallback(async () => {
        const sequence = orderRefreshSequenceRef.current + 1;
        orderRefreshSequenceRef.current = sequence;
        const order = orderCapable
            ? await commands.appVrchatGroupOrderGet().catch((): string[] => [])
            : [];
        if (orderRefreshSequenceRef.current === sequence) {
            setInGameOrder(order);
        }
    }, [orderCapable]);

    useEffect(() => {
        void refreshInGameOrder();
    }, [refreshInGameOrder, currentUserId]);

    const normalizedOrder = useMemo(
        () => normalizeGroupOrder(inGameOrder, groupIds),
        [groupIds, inGameOrder]
    );

    const visibleGroups = useMemo(() => {
        const filtered = groups.filter((group) => matchesSearch(group, search));
        return sortUserGroupRows(
            filtered,
            sort,
            normalizedOrder
        ) as MyGroupRow[];
    }, [groups, normalizedOrder, search, sort]);

    const sections = useMemo(() => {
        const layout = sectionLayouts[groupBy];
        const groupsBySection = new Map<MyGroupsSectionKey, MyGroupRow[]>(
            layout.keys.map((key) => [key, []])
        );
        for (const group of visibleGroups) {
            groupsBySection
                .get(layout.keyOf(group, currentUserId))
                ?.push(group);
        }
        return layout.keys.flatMap((key): MyGroupsSection[] => {
            const sectionGroups = groupsBySection.get(key) ?? [];
            return sectionGroups.length
                ? [{ key, groups: sectionGroups, open: openSections[key] }]
                : [];
        });
    }, [currentUserId, groupBy, openSections, visibleGroups]);

    const selectableIds = useMemo(
        () =>
            sections.flatMap((section) =>
                section.open
                    ? section.groups
                          .map((group) => groupIdForRow(group))
                          .filter(Boolean)
                    : []
            ),
        [sections]
    );
    const selection = useTileSelectionState({
        keys: selectableIds,
        resetToken: currentUserId ?? ''
    });

    const selectedGroups = useMemo(
        () =>
            visibleGroups.filter((group) =>
                selection.selectedKeysSet.has(groupIdForRow(group))
            ),
        [selection.selectedKeysSet, visibleGroups]
    );

    const groupsById = useMemo(
        () => new Map(groups.map((group) => [groupIdForRow(group), group])),
        [groups]
    );
    const reorderIds = useMemo(
        () => (draftOrder ? normalizeGroupOrder(draftOrder, groupIds) : []),
        [draftOrder, groupIds]
    );
    const reorderDirty =
        draftOrder !== null &&
        reorderIds.some((groupId, index) => normalizedOrder[index] !== groupId);
    const reorderDragEnabled = !reorderSearch.trim();
    const reorderTotal = reorderIds.length;
    const reorderRows = useMemo(
        () =>
            reorderIds.flatMap((groupId, index) => {
                const group = groupsById.get(groupId);
                return group && matchesSearch(group, reorderSearch)
                    ? [{ group, position: index + 1 }]
                    : [];
            }),
        [groupsById, reorderIds, reorderSearch]
    );

    function exitReorder() {
        reorderSequenceRef.current += 1;
        setReorderMode(false);
        setDraftOrder(null);
    }

    useEffect(() => {
        reorderSequenceRef.current += 1;
        setReorderMode(false);
        setDraftOrder(null);
    }, [currentUserId]);

    function setSort(nextSort: UserDialogGroupSort) {
        sortManuallyChangedRef.current = true;
        setSortValue(nextSort);
    }

    async function enterReorderMode() {
        if (!orderCapable) {
            return;
        }
        const sequence = reorderSequenceRef.current + 1;
        reorderSequenceRef.current = sequence;
        selection.clearSelection();
        setReorderSearch('');
        setDraftOrder(null);
        setReorderMode(true);
        let order: string[];
        try {
            order = await commands.appVrchatGroupOrderGet();
        } catch (loadError) {
            if (reorderSequenceRef.current === sequence) {
                exitReorder();
                toast.add({
                    type: 'error',
                    title: userFacingErrorMessage(
                        loadError,
                        t('view.my_groups.order_load_failed')
                    )
                });
            }
            return;
        }
        if (reorderSequenceRef.current !== sequence) {
            return;
        }
        orderRefreshSequenceRef.current += 1;
        setInGameOrder(order);
        setDraftOrder(normalizeGroupOrder(order, groupIds));
    }

    function cancelReorder() {
        if (!orderSaving) {
            exitReorder();
        }
    }

    async function saveReorder() {
        if (orderSaving || draftOrder === null) {
            return;
        }
        if (!reorderDirty) {
            cancelReorder();
            return;
        }
        const sequence = reorderSequenceRef.current;
        setOrderSaving(true);
        try {
            await commands.appVrchatGroupOrderSet(reorderIds);
            if (reorderSequenceRef.current !== sequence) {
                return;
            }
            orderRefreshSequenceRef.current += 1;
            setInGameOrder(reorderIds);
            exitReorder();
        } catch (saveError) {
            if (reorderSequenceRef.current !== sequence) {
                return;
            }
            toast.add({
                type: 'error',
                title: userFacingErrorMessage(
                    saveError,
                    t('view.my_groups.order_save_failed')
                )
            });
        } finally {
            setOrderSaving(false);
        }
    }

    function applyDraft(nextOrder: string[] | null) {
        if (nextOrder && !orderSaving && draftOrder !== null) {
            setDraftOrder(nextOrder);
        }
    }

    function moveGroup(groupId: string, overGroupId: string) {
        if (reorderDragEnabled) {
            applyDraft(
                moveGroupInOrder(
                    reorderIds,
                    groupId,
                    reorderIds.indexOf(overGroupId)
                )
            );
        }
    }

    function moveGroupToOrderEdge(groupId: string, edge: GroupOrderEdge) {
        applyDraft(moveGroupToEdge(reorderIds, groupId, edge));
    }

    return {
        cancelReorder,
        currentUserId,
        enterReorderMode,
        error,
        groupBy,
        groups,
        isGameRunning,
        load,
        moveGroup,
        moveGroupToOrderEdge,
        openSections,
        orderCapable,
        orderSaving,
        registryPrefs,
        reorderDragEnabled,
        reorderLoading: reorderMode && draftOrder === null,
        reorderMode,
        reorderRows,
        reorderSearch,
        reorderTotal,
        saveReorder,
        search,
        sections,
        selectedGroups,
        selection,
        setGroupBy,
        setReorderSearch,
        setSearch,
        setSort,
        sort,
        status,
        toggleSection,
        visibleGroups
    };
}
