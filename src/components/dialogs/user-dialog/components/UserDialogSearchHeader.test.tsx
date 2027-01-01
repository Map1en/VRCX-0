// @vitest-environment jsdom

import {
    act,
    cleanup,
    fireEvent,
    render,
    screen
} from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
    groupsGet: vi.fn(),
    licensedAvatarsGet: vi.fn(),
    worldsGet: vi.fn()
}));

vi.mock('react-i18next', async (importOriginal) => ({
    ...(await importOriginal<typeof import('react-i18next')>()),
    useTranslation: () => ({ t: (key: string) => key })
}));
vi.mock('@/platform/tauri/bindings', () => ({
    commands: {
        appConfigListValues: vi.fn(async () => []),
        appUserDialogTabCountsGet: vi.fn(async () => ({})),
        appVrchatEconomyLicensedAvatarsGet: mocks.licensedAvatarsGet,
        appVrchatGroupUserGroupsGet: mocks.groupsGet,
        appVrchatWorldListByUserGet: mocks.worldsGet
    }
}));
vi.mock('@/repositories/myAvatarRepository', () => ({
    default: { getMyAvatars: vi.fn(async () => []) }
}));
vi.mock('@/services/telemetry/telemetryDialogTabs', () => ({
    recordDialogTabLanding: vi.fn(),
    recordDialogTabSwitch: vi.fn()
}));

import { queryClient } from '@/lib/queryClient';
import { TooltipProvider } from '@/ui/shadcn/tooltip';

import type { UserDialogDataTab } from '../userDialogTabService';
import { useUserDialogTabData } from '../useUserDialogTabData';
import { UserDialogSearchHeader } from './UserDialogSearchHeader';

const profile = { id: 'usr_self' };
const friendsById = {};
const inGameGroupOrder: string[] = [];
let tabData: ReturnType<typeof useUserDialogTabData>;

function RefreshableTab({ tab }: { tab: UserDialogDataTab }) {
    tabData = useUserDialogTabData({
        profile,
        reloadToken: 0,
        isCurrentUser: true,
        currentEndpoint: '',
        currentUserId: 'usr_self',
        currentUserHasSharedConnectionsOptOut: false,
        friendsById,
        inGameGroupOrder
    });
    return (
        <UserDialogSearchHeader
            searchKey="groups"
            tab={tab}
            rows={[]}
            filteredRows={[]}
            remoteStatus={tabData.remoteStatus}
            loadTab={tabData.loadTab}
            search={tabData.search}
            setSearch={tabData.setSearch}
        />
    );
}

function response(...ids: string[]) {
    return { status: 200, data: JSON.stringify(ids.map((id) => ({ id }))) };
}

describe('UserDialogSearchHeader refresh', () => {
    beforeEach(() => {
        queryClient.clear();
    });

    afterEach(() => {
        act(() => tabData.changeTab('info'));
        cleanup();
    });

    it.each([
        ['groups', mocks.groupsGet, 'groups'],
        ['worlds', mocks.worldsGet, 'worlds'],
        ['avatars', mocks.licensedAvatarsGet, 'avatars']
    ] as const)(
        'shows %s changed since the tab was loaded',
        async (tab, command, dataKey) => {
            command
                .mockResolvedValueOnce(response('kept', 'removed'))
                .mockResolvedValueOnce(response('kept'));
            render(
                <TooltipProvider>
                    <RefreshableTab tab={tab} />
                </TooltipProvider>
            );
            const loadedIds = () =>
                tabData.remoteData[dataKey].map((row) => row.id);
            await act(async () => {
                if (tab === 'avatars') {
                    tabData.changeAvatarReleaseStatus('licensed');
                }
                tabData.changeTab(tab);
            });
            await vi.waitFor(() =>
                expect(loadedIds()).toEqual(['kept', 'removed'])
            );

            await act(async () => {
                fireEvent.click(
                    screen.getByRole('button', {
                        name: 'common.actions.refresh'
                    })
                );
            });

            await vi.waitFor(() => expect(loadedIds()).toEqual(['kept']));
        }
    );
});
