// @vitest-environment jsdom

import { act, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import {
    type DetailMap,
    EMPTY_FALLBACKS,
    filterRemoteEntityCacheFallbacksById,
    getRemoteEntityCacheFallbackIds,
    loadRemoteEntityCacheFallbacksById,
    useRemoteEntityCacheFallbackLoader
} from './remoteEntityCacheFallbacks';

function deferred<T>() {
    let resolve!: (value: T) => void;
    const promise = new Promise<T>((resolvePromise) => {
        resolve = resolvePromise;
    });
    return { promise, resolve };
}

describe('remoteEntityCacheFallbacks', () => {
    it('deduplicates ids and skips entities already available from any detail source', () => {
        expect(
            getRemoteEntityCacheFallbackIds({
                entityIds: [' wrld_a ', 'wrld_a', 'wrld_b', ''],
                detailSources: [
                    { wrld_a: { name: 'Cached World' } },
                    { wrld_b: {} }
                ],
                isReady: true
            })
        ).toEqual(['wrld_b']);
        expect(
            getRemoteEntityCacheFallbackIds({
                entityIds: ['wrld_a'],
                detailSources: [],
                isReady: false
            })
        ).toEqual([]);
    });

    it('loads every id in one batch and keeps only displayable rows', async () => {
        const fetchByIds = vi.fn(async () => ({
            wrld_query: { id: 'wrld_canonical', name: 'Canonical World' },
            wrld_empty: { id: 'wrld_empty' }
        }));

        await expect(
            loadRemoteEntityCacheFallbacksById(
                ['wrld_query', 'wrld_failed', 'wrld_empty'],
                fetchByIds
            )
        ).resolves.toEqual({
            wrld_canonical: {
                id: 'wrld_canonical',
                name: 'Canonical World'
            }
        });
        expect(fetchByIds).toHaveBeenCalledOnce();
        expect(fetchByIds).toHaveBeenCalledWith([
            'wrld_query',
            'wrld_failed',
            'wrld_empty'
        ]);
    });

    it('returns the shared empty value when no fallback is usable', async () => {
        await expect(
            loadRemoteEntityCacheFallbacksById([], vi.fn())
        ).resolves.toBe(EMPTY_FALLBACKS);
        await expect(
            loadRemoteEntityCacheFallbacksById(['wrld_a'], async () => ({
                wrld_a: {}
            }))
        ).resolves.toBe(EMPTY_FALLBACKS);
    });

    it('filters stale fallback rows when the current ids change', () => {
        const fallbacks = filterRemoteEntityCacheFallbacksById(
            {
                wrld_old: { id: 'wrld_old', name: 'Old World' },
                wrld_new: { id: 'wrld_new', name: 'New World' }
            },
            ['wrld_new']
        );

        expect(fallbacks).toEqual({
            wrld_new: { id: 'wrld_new', name: 'New World' }
        });
    });

    it('ignores stale async results after the requested id set changes', async () => {
        const first = deferred<DetailMap>();
        const second = deferred<DetailMap>();
        const fetchByIds = vi.fn((ids: string[]) =>
            ids[0] === 'wrld_first' ? first.promise : second.promise
        );
        const { result, rerender } = renderHook(
            ({ ids }) => useRemoteEntityCacheFallbackLoader(ids, fetchByIds),
            { initialProps: { ids: ['wrld_first'] } }
        );

        rerender({ ids: ['wrld_second'] });
        await act(async () => {
            second.resolve({
                wrld_second: { id: 'wrld_second', name: 'Second' }
            });
        });
        await waitFor(() => {
            expect(result.current).toEqual({
                wrld_second: { id: 'wrld_second', name: 'Second' }
            });
        });

        await act(async () => {
            first.resolve({
                wrld_first: { id: 'wrld_first', name: 'First' }
            });
        });
        expect(result.current).toEqual({
            wrld_second: { id: 'wrld_second', name: 'Second' }
        });
    });

    it('reloads the same ids when the revision changes without dropping loaded details', async () => {
        let imageUrl = 'https://example.test/old.png';
        const fetchByIds = vi.fn(async (ids: string[]) => ({
            [ids[0]]: { id: ids[0], name: 'World', imageUrl }
        }));
        const { result, rerender } = renderHook(
            ({ revision }) =>
                useRemoteEntityCacheFallbackLoader(
                    ['wrld_a'],
                    fetchByIds,
                    revision
                ),
            { initialProps: { revision: 0 } }
        );
        await waitFor(() => {
            expect(result.current.wrld_a).toMatchObject({
                imageUrl: 'https://example.test/old.png'
            });
        });

        imageUrl = 'https://example.test/new.png';
        rerender({ revision: 1 });
        expect(result.current.wrld_a).toMatchObject({
            imageUrl: 'https://example.test/old.png'
        });
        await waitFor(() => {
            expect(result.current.wrld_a).toMatchObject({
                imageUrl: 'https://example.test/new.png'
            });
        });
        expect(fetchByIds).toHaveBeenCalledTimes(2);
    });
});
