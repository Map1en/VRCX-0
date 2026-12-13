// @vitest-environment jsdom

import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import React, { type ReactNode } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
    controller: vi.fn(),
    enableSharing: vi.fn(),
    hud: vi.fn(),
    stageOverlay: vi.fn()
}));

vi.mock('@/components/layout/PageScaffold', async (importOriginal) => ({
    ...(await importOriginal<
        typeof import('@/components/layout/PageScaffold')
    >()),
    PageScaffold: ({ children }: { children: ReactNode }) => (
        <main>{children}</main>
    )
}));

vi.mock('./components/mutual-friends/MutualFriendsAutoFetch', () => ({
    MutualFriendsAutoFetch: () => null
}));
vi.mock('./components/mutual-friends/MutualFriendsHud', () => ({
    MutualFriendsHud: (props: { canFetch: boolean }) => {
        mocks.hud(props);
        return null;
    }
}));

vi.mock('./components/mutual-friends/MutualFriendsLegend', () => ({
    MutualFriendsLegend: () => null
}));

vi.mock('./components/mutual-friends/MutualFriendsNodeCard', () => ({
    MutualFriendsNodeCard: () => null
}));

vi.mock('./components/mutual-friends/MutualFriendsSettingsSheet', () => ({
    MutualFriendsSettingsSheet: () => null
}));

vi.mock('./components/mutual-friends/MutualFriendsStageOverlay', () => ({
    MutualFriendsLayoutBadge: () => null,
    MutualFriendsStageOverlay: () => {
        mocks.stageOverlay();
        return null;
    }
}));

vi.mock('./mutual-friends/useMutualFriendsPageState', () => ({
    useMutualFriendsPageState: mocks.controller
}));

import { MutualFriendsPage } from './MutualFriendsPageImpl';

function controllerValue(
    currentUserId: string,
    friendCount: number,
    sharing = { isEnabling: false, optedOut: false }
) {
    const noop = () => undefined;

    return {
        actions: {
            cancelFetch: noop,
            clearFilters: noop,
            clearSelection: noop,
            enableSharing: mocks.enableSharing,
            fetchGraph: noop,
            openNode: noop,
            refreshPage: noop,
            refreshSelectedNode: noop,
            resetLayoutSettings: noop,
            setMinDegree: noop,
            setSearchQuery: noop,
            toggleExcludedFriendId: noop,
            toggleCrossCommunityOnly: noop,
            toggleFocusedCommunity: noop
        },
        exclusions: {
            excludePickerOptions: [],
            excludedFriendIds: [],
            setExcludedFriendIds: noop
        },
        fetch: {
            fetchProgress: {
                cancelRequested: false,
                isFetching: false,
                processedFriends: 0,
                totalFriends: 0
            }
        },
        graph: {
            baseNodeCount: 0,
            communities: [],
            coverage: {
                friendCount,
                fetchedCount: 0,
                unavailableCount: 0,
                lastFetchedAt: null
            },
            currentUserId,
            detail: '',
            edgeCount: 0,
            friendCount,
            isolatedCounts: { noConnections: 0, unavailable: 0 },
            unknownCount: 0,
            isLayoutRunning: false,
            nodeCount: 0,
            setGraphElementRef: noop,
            status: 'ready'
        },
        layout: {
            layoutSettings: {},
            setLayoutSetting: noop
        },
        sharing,
        selection: {
            communityIndex: null,
            isRefreshing: false,
            node: null,
            user: null
        },
        view: {
            crossCommunityOnly: false,
            filters: {
                focusedCommunity: null,
                minDegree: 0,
                searchQuery: ''
            }
        }
    };
}

describe('MutualFriendsPage', () => {
    beforeEach(() => {
        mocks.controller.mockReset();
        mocks.enableSharing.mockReset();
        mocks.hud.mockReset();
        mocks.stageOverlay.mockReset();
    });

    afterEach(() => {
        cleanup();
    });

    it('keeps fetch available while a signed-in account has no roster entries yet', () => {
        mocks.controller.mockReturnValue(controllerValue('usr_self', 0));

        renderToStaticMarkup(React.createElement(MutualFriendsPage));

        expect(mocks.hud).toHaveBeenCalledWith(
            expect.objectContaining({ canFetch: true })
        );
    });

    it('keeps fetch unavailable before the signed-in account is known', () => {
        mocks.controller.mockReturnValue(controllerValue('', 0));

        renderToStaticMarkup(React.createElement(MutualFriendsPage));

        expect(mocks.hud).toHaveBeenCalledWith(
            expect.objectContaining({ canFetch: false })
        );
    });

    it('replaces the graph and its fetch controls with a turn-on prompt when the account opted out of mutual friend sharing', () => {
        mocks.controller.mockReturnValue(
            controllerValue('usr_self', 3, {
                isEnabling: false,
                optedOut: true
            })
        );

        render(React.createElement(MutualFriendsPage));

        expect(
            screen.getByText('empty_state.mutual_friends_sharing_off_title')
        ).toBeTruthy();
        expect(mocks.hud).not.toHaveBeenCalled();
        expect(mocks.stageOverlay).not.toHaveBeenCalled();

        fireEvent.click(
            screen.getByRole('button', {
                name: 'empty_state.turn_on_mutual_friends_sharing'
            })
        );

        expect(mocks.enableSharing).toHaveBeenCalledTimes(1);
    });

    it('disables the turn-on button while sharing is being turned on', () => {
        mocks.controller.mockReturnValue(
            controllerValue('usr_self', 3, {
                isEnabling: true,
                optedOut: true
            })
        );

        render(React.createElement(MutualFriendsPage));

        expect(
            screen
                .getByRole('button', {
                    name: 'empty_state.turn_on_mutual_friends_sharing'
                })
                .hasAttribute('disabled')
        ).toBe(true);
    });

    it('shows the graph controls once mutual friend sharing is on', () => {
        mocks.controller.mockReturnValue(controllerValue('usr_self', 3));

        render(React.createElement(MutualFriendsPage));

        expect(
            screen.queryByText('empty_state.mutual_friends_sharing_off_title')
        ).toBeNull();
        expect(mocks.hud).toHaveBeenCalled();
        expect(mocks.stageOverlay).toHaveBeenCalled();
    });
});
