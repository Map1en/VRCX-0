// @vitest-environment jsdom

import { act, renderHook } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
    toastAdd: vi.fn(),
    updateCurrentUser: vi.fn()
}));

vi.mock('@/services/toastService', () => ({
    toast: { add: mocks.toastAdd }
}));

vi.mock('@/services/currentUserProfileService', () => ({
    default: { updateCurrentUser: mocks.updateCurrentUser }
}));

import { useRuntimeStore } from '@/state/runtimeStore';

import { useMutualFriendsSharing } from './useMutualFriendsSharing';

describe('useMutualFriendsSharing', () => {
    beforeEach(() => {
        vi.resetAllMocks();
        useRuntimeStore.getState().resetRuntimeState();
        useRuntimeStore.getState().setAuthBootstrap({
            currentUserId: 'usr_self',
            currentUserSnapshot: {
                id: 'usr_self',
                displayName: 'Self',
                hasSharedConnectionsOptOut: true
            }
        });
    });

    it('turns sharing back on and follows the updated current user', async () => {
        mocks.updateCurrentUser.mockResolvedValue({
            id: 'usr_self',
            displayName: 'Self',
            hasSharedConnectionsOptOut: false
        });
        const { result } = renderHook(() =>
            useMutualFriendsSharing('usr_self')
        );
        expect(result.current.optedOut).toBe(true);

        await act(async () => {
            await result.current.enableSharing();
        });

        expect(mocks.updateCurrentUser).toHaveBeenCalledWith({
            userId: 'usr_self',
            params: { hasSharedConnectionsOptOut: false }
        });
        expect(result.current.optedOut).toBe(false);
        expect(result.current.isEnabling).toBe(false);
        expect(mocks.toastAdd).toHaveBeenCalledWith({
            type: 'success',
            title: 'dialog.user.success.shared_connections_setting_updated'
        });
    });

    it('stays opted out and reports the failure when the update fails', async () => {
        mocks.updateCurrentUser.mockRejectedValue(new Error('denied'));
        const { result } = renderHook(() =>
            useMutualFriendsSharing('usr_self')
        );

        await act(async () => {
            await result.current.enableSharing();
        });

        expect(result.current.optedOut).toBe(true);
        expect(result.current.isEnabling).toBe(false);
        expect(mocks.toastAdd).toHaveBeenCalledWith(
            expect.objectContaining({ type: 'error' })
        );
    });

    it('sends one update when turning on is requested twice', async () => {
        let finishUpdate = () => undefined;
        mocks.updateCurrentUser.mockReturnValue(
            new Promise((resolve) => {
                finishUpdate = () => {
                    resolve({
                        id: 'usr_self',
                        hasSharedConnectionsOptOut: false
                    });
                    return undefined;
                };
            })
        );
        const { result } = renderHook(() =>
            useMutualFriendsSharing('usr_self')
        );
        let firstRequest = Promise.resolve();
        let secondRequest = Promise.resolve();

        act(() => {
            firstRequest = result.current.enableSharing();
            secondRequest = result.current.enableSharing();
        });

        expect(result.current.isEnabling).toBe(true);

        await act(async () => {
            finishUpdate();
            await Promise.all([firstRequest, secondRequest]);
        });

        expect(mocks.updateCurrentUser).toHaveBeenCalledTimes(1);
    });
});
