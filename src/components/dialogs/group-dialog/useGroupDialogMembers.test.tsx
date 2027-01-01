// @vitest-environment jsdom

import { act, renderHook, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { GroupMemberRow } from '@/domain/entities/group';

const mocks = vi.hoisted(() => ({
    getGroupMembers: vi.fn(),
    getGroupMembersSearch: vi.fn(),
    getAllGroupMembers: vi.fn()
}));

vi.mock('@/repositories/groupProfileRepository', () => ({
    default: {
        getGroupMembers: mocks.getGroupMembers,
        getGroupMembersSearch: mocks.getGroupMembersSearch,
        getAllGroupMembers: mocks.getAllGroupMembers
    }
}));

import { useGroupDialogMembers } from './useGroupDialogMembers';

function member(index: number): GroupMemberRow {
    return {
        id: `gmem_${index}`,
        userId: `usr_${index}`,
        groupId: 'grp_1',
        joinedAt: '2026-01-01T00:00:00.000Z'
    } as GroupMemberRow;
}

function page(from: number, count: number) {
    return Array.from({ length: count }, (_, offset) => member(from + offset));
}

describe('useGroupDialogMembers', () => {
    beforeEach(() => {
        vi.useFakeTimers({ shouldAdvanceTime: true });
        mocks.getGroupMembers.mockReset();
        mocks.getGroupMembersSearch.mockReset();
        mocks.getAllGroupMembers.mockReset();
    });

    afterEach(() => {
        vi.useRealTimers();
    });

    it('loads the first page on activation and appends the next page on load more', async () => {
        mocks.getGroupMembers
            .mockResolvedValueOnce(page(0, 100))
            .mockResolvedValueOnce(page(100, 3));

        const { result } = renderHook(() =>
            useGroupDialogMembers({
                endpoint: 'api',
                groupId: 'grp_1',
                active: true,
                totalCount: 103,
                staffRoleIds: [],
                seedRows: []
            })
        );

        await waitFor(() => expect(result.current.model.status).toBe('ready'));
        expect(result.current.model.loadedCount).toBe(100);
        expect(result.current.model.hasMore).toBe(true);
        expect(mocks.getGroupMembers).toHaveBeenLastCalledWith(
            expect.objectContaining({ offset: 0 })
        );

        await act(async () => {
            await result.current.loadMore();
        });

        expect(mocks.getGroupMembers).toHaveBeenLastCalledWith(
            expect.objectContaining({ offset: 100 })
        );
        expect(result.current.model.loadedCount).toBe(103);
        expect(result.current.model.hasMore).toBe(false);
    });

    it('searches on the server after a debounce and shows results instead of the paged list', async () => {
        mocks.getGroupMembers.mockResolvedValue(page(0, 100));
        mocks.getGroupMembersSearch.mockResolvedValue([member(4242)]);

        const { result } = renderHook(() =>
            useGroupDialogMembers({
                endpoint: 'api',
                groupId: 'grp_1',
                active: true,
                totalCount: 5000,
                staffRoleIds: [],
                seedRows: []
            })
        );
        await waitFor(() => expect(result.current.model.status).toBe('ready'));

        act(() => {
            result.current.setQuery('Map1en');
        });
        expect(mocks.getGroupMembersSearch).not.toHaveBeenCalled();

        await act(async () => {
            await vi.advanceTimersByTimeAsync(300);
        });

        expect(mocks.getGroupMembersSearch).toHaveBeenCalledWith(
            expect.objectContaining({ groupId: 'grp_1', query: 'Map1en' })
        );
        expect(result.current.model.isSearching).toBe(true);
        expect(result.current.model.rows.map((row) => row.userId)).toEqual([
            'usr_4242'
        ]);
        expect(result.current.model.hasMore).toBe(false);

        act(() => {
            result.current.setQuery('');
        });
        expect(result.current.model.isSearching).toBe(false);
        expect(result.current.model.rows).toHaveLength(100);
    });

    it('adds loaded members whose names match when the server search index lags behind', async () => {
        const loaded = page(0, 3).map((row, index) => ({
            ...row,
            user: { displayName: ['Maple', 'Snow Maple', 'Ocean'][index] }
        })) as GroupMemberRow[];
        mocks.getGroupMembers.mockResolvedValue(loaded);
        mocks.getGroupMembersSearch.mockResolvedValue([loaded[0]]);

        const { result } = renderHook(() =>
            useGroupDialogMembers({
                endpoint: 'api',
                groupId: 'grp_1',
                active: true,
                totalCount: 3,
                staffRoleIds: [],
                seedRows: []
            })
        );
        await waitFor(() => expect(result.current.model.status).toBe('ready'));

        act(() => {
            result.current.setQuery('maple');
        });
        await act(async () => {
            await vi.advanceTimersByTimeAsync(300);
        });

        expect(result.current.model.rows.map((row) => row.userId)).toEqual([
            'usr_0',
            'usr_1'
        ]);
    });

    it('clears a failed search error when the next search starts or the search is cleared', async () => {
        mocks.getGroupMembers.mockResolvedValue(page(0, 100));
        mocks.getGroupMembersSearch
            .mockRejectedValueOnce(new Error('rate limited'))
            .mockResolvedValueOnce([member(4242)])
            .mockRejectedValueOnce(new Error('rate limited'));

        const { result } = renderHook(() =>
            useGroupDialogMembers({
                endpoint: 'api',
                groupId: 'grp_1',
                active: true,
                totalCount: 5000,
                staffRoleIds: [],
                seedRows: []
            })
        );
        await waitFor(() => expect(result.current.model.status).toBe('ready'));
        const search = async (query: string) => {
            act(() => result.current.setQuery(query));
            await act(async () => {
                await vi.advanceTimersByTimeAsync(300);
            });
        };

        await search('Map1');
        expect(result.current.model.error).toBe('rate limited');

        await search('Map1en');
        expect(result.current.model.error).toBe('');
        expect(result.current.model.rows.map((row) => row.userId)).toEqual([
            'usr_4242'
        ]);

        await search('Snow');
        expect(result.current.model.error).toBe('rate limited');
        act(() => result.current.setQuery(''));
        expect(result.current.model.error).toBe('');
    });

    it('loads staff by management role alongside the first page and dedupes across roles', async () => {
        mocks.getGroupMembers.mockImplementation(
            async ({ roleId, offset }: { roleId?: string; offset: number }) => {
                if (roleId === 'grol_owner') {
                    return [member(1)];
                }
                if (roleId === 'grol_mod') {
                    return [member(1), member(2)];
                }
                return offset === 0 ? page(0, 3) : [];
            }
        );

        const { result } = renderHook(() =>
            useGroupDialogMembers({
                endpoint: 'api',
                groupId: 'grp_1',
                active: true,
                totalCount: 3,
                staffRoleIds: ['grol_owner', 'grol_mod'],
                seedRows: []
            })
        );

        await waitFor(() => expect(result.current.model.status).toBe('ready'));
        await waitFor(() =>
            expect(
                result.current.model.staffRows.map((row) => row.userId)
            ).toEqual(['usr_1', 'usr_2'])
        );
        expect(result.current.model.loadedCount).toBe(3);
        expect(result.current.model.hasMore).toBe(false);
    });

    it('keeps loaded members, reports the error and lets the next load more retry', async () => {
        mocks.getGroupMembers
            .mockResolvedValueOnce(page(0, 100))
            .mockRejectedValueOnce(new Error('rate limited'))
            .mockResolvedValueOnce(page(100, 50));
        const { result } = renderHook(() =>
            useGroupDialogMembers({
                endpoint: 'api',
                groupId: 'grp_1',
                active: true,
                totalCount: 300,
                staffRoleIds: [],
                seedRows: []
            })
        );
        await waitFor(() => expect(result.current.model.status).toBe('ready'));

        await act(async () => {
            await result.current.loadMore();
        });

        expect(result.current.model.error).toBe('rate limited');
        expect(result.current.model.loadedCount).toBe(100);
        expect(result.current.model.hasMore).toBe(true);

        await act(async () => {
            await result.current.loadMore();
        });

        expect(result.current.model.error).toBe('');
        expect(result.current.model.loadedCount).toBe(150);
        expect(result.current.model.hasMore).toBe(false);
        expect(mocks.getGroupMembers).toHaveBeenLastCalledWith(
            expect.objectContaining({ offset: 100 })
        );
    });

    it('asks for the next page after every fetched member even when a page repeats members', async () => {
        mocks.getGroupMembers
            .mockResolvedValueOnce(page(0, 100))
            .mockResolvedValueOnce(page(95, 100))
            .mockResolvedValueOnce([]);
        const { result } = renderHook(() =>
            useGroupDialogMembers({
                endpoint: 'api',
                groupId: 'grp_1',
                active: true,
                totalCount: 300,
                staffRoleIds: [],
                seedRows: []
            })
        );
        await waitFor(() => expect(result.current.model.status).toBe('ready'));

        await act(async () => {
            await result.current.loadMore();
        });
        await act(async () => {
            await result.current.loadMore();
        });

        expect(result.current.model.loadedCount).toBe(195);
        expect(mocks.getGroupMembers).toHaveBeenLastCalledWith(
            expect.objectContaining({ offset: 200 })
        );
    });

    it('loads the next group once the dialog switches groups while open', async () => {
        mocks.getGroupMembers
            .mockResolvedValueOnce(page(0, 3))
            .mockResolvedValueOnce(page(10, 2));
        const { result, rerender } = renderHook(
            ({ groupId }: { groupId: string }) =>
                useGroupDialogMembers({
                    endpoint: 'api',
                    groupId,
                    active: true,
                    totalCount: null,
                    staffRoleIds: [],
                    seedRows: []
                }),
            { initialProps: { groupId: 'grp_1' } }
        );
        await waitFor(() => expect(result.current.model.loadedCount).toBe(3));

        rerender({ groupId: 'grp_2' });

        await waitFor(() => expect(result.current.model.loadedCount).toBe(2));
        expect(mocks.getGroupMembers).toHaveBeenLastCalledWith(
            expect.objectContaining({ groupId: 'grp_2', offset: 0 })
        );
    });
});
