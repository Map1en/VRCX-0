import { useEffect, useMemo, useRef, useState } from 'react';

import type { GroupInstanceRecord } from '@/domain/entities/group';
import { useRuntimeStore } from '@/state/runtimeStore';

import {
    createEmptyQuickSearchState,
    loadQuickSearchResults
} from '../quickSearch';
import {
    mergeQuickSearchGroupInstances,
    USER_QUERY_MIN_LENGTH
} from './quickSearchResultModel';

const EMPTY_GROUP_INSTANCES: GroupInstanceRecord[] = [];

export function useQuickSearchResults({
    currentEndpoint,
    currentUserId,
    normalizedQuery,
    open
}: {
    currentEndpoint?: string | null;
    currentUserId?: string | null;
    normalizedQuery: string;
    open: boolean;
}) {
    const [state, setState] = useState(() => createEmptyQuickSearchState());
    const [searchingRemote, setSearchingRemote] = useState(false);
    const resultsAccountRef = useRef('');
    const groupInstancesState = useRuntimeStore(
        (runtimeState) => runtimeState.groupInstances
    );
    const groupInstances =
        groupInstancesState.userId === currentUserId &&
        groupInstancesState.endpoint === currentEndpoint
            ? groupInstancesState.instances
            : EMPTY_GROUP_INSTANCES;

    useEffect(() => {
        if (
            !open ||
            !currentUserId ||
            normalizedQuery.length < USER_QUERY_MIN_LENGTH
        ) {
            setState(createEmptyQuickSearchState());
            setSearchingRemote(false);
            return;
        }

        let active = true;
        const account = `${currentUserId}|${currentEndpoint ?? ''}`;
        setState((current) =>
            resultsAccountRef.current === account
                ? { ...current, status: 'running', detail: '' }
                : createEmptyQuickSearchState('running')
        );
        setSearchingRemote(true);
        const timer = window.setTimeout(() => {
            let remoteSettled = false;
            loadQuickSearchResults(normalizedQuery, false)
                .then((results) => {
                    if (active && !remoteSettled) {
                        resultsAccountRef.current = account;
                        setState(results);
                    }
                })
                .catch(() => {});
            loadQuickSearchResults(normalizedQuery, true)
                .then((results) => {
                    remoteSettled = true;
                    if (active) {
                        setSearchingRemote(false);
                        resultsAccountRef.current = account;
                        setState((current) =>
                            JSON.stringify(current) === JSON.stringify(results)
                                ? current
                                : results
                        );
                    }
                })
                .catch((error: unknown) => {
                    remoteSettled = true;
                    if (active) {
                        setSearchingRemote(false);
                        setState(
                            createEmptyQuickSearchState(
                                'error',
                                error instanceof Error
                                    ? error.message
                                    : 'Search failed.'
                            )
                        );
                    }
                });
        }, 250);

        return () => {
            active = false;
            window.clearTimeout(timer);
        };
    }, [currentEndpoint, currentUserId, normalizedQuery, open]);

    return useMemo(
        () => ({
            ...mergeQuickSearchGroupInstances(
                state,
                normalizedQuery,
                groupInstances
            ),
            searchingRemote
        }),
        [groupInstances, normalizedQuery, searchingRemote, state]
    );
}
