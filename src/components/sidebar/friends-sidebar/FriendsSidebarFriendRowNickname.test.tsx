// @vitest-environment jsdom

import { act, cleanup, render, screen } from '@testing-library/react';
import type { PropsWithChildren } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
    getAllUserMemos: vi.fn()
}));

vi.mock('@/repositories/memoPersistenceRepository', () => ({
    default: { getAllUserMemos: mocks.getAllUserMemos }
}));

vi.mock('@/components/user-hover-card/UserHoverCard', () => ({
    UserHoverCard: ({ children }: PropsWithChildren) => children
}));

vi.mock('./AccountSwitcherPopover', () => ({
    AccountSwitcherPopover: () => null
}));

import { useShellStore } from '@/state/shellStore';
import { useUserNicknameStore } from '@/state/userNicknameStore';

import { useUserNicknameHydration } from '../useUserNicknameHydration';
import { FriendRow } from './FriendsSidebarFriendRow';

function Row({ isCurrentUser = false }: { isCurrentUser?: boolean }) {
    useUserNicknameHydration();
    return (
        <FriendRow
            friend={{ id: 'usr_friend', displayName: 'mrwhxLEmE' }}
            rowModel={{ isCurrentUser }}
        />
    );
}

async function renderRow(memo: string, isCurrentUser = false) {
    mocks.getAllUserMemos.mockResolvedValue([{ userId: 'usr_friend', memo }]);
    await act(async () => {
        render(<Row isCurrentUser={isCurrentUser} />);
    });
}

beforeEach(() => {
    useUserNicknameStore.setState({ nicknameByUserId: {} });
    useShellStore.setState({ hideNicknames: false });
});

afterEach(() => {
    cleanup();
    useShellStore.setState({ hideNicknames: false });
});

describe('FriendRow nickname', () => {
    it('shows the first line of the local note after the display name', async () => {
        await renderRow('Whale\r\nmet in Japan');

        expect(screen.getByText('mrwhxLEmE (Whale)')).toBeTruthy();
    });

    it('shows only the display name when the first line is blank', async () => {
        await renderRow('  \nmet in Japan');

        expect(screen.getByText('mrwhxLEmE')).toBeTruthy();
    });

    it('follows the nickname setting while the list is open', async () => {
        await renderRow('Whale');

        act(() => useShellStore.setState({ hideNicknames: true }));
        expect(screen.getByText('mrwhxLEmE')).toBeTruthy();

        act(() => useShellStore.setState({ hideNicknames: false }));
        expect(screen.getByText('mrwhxLEmE (Whale)')).toBeTruthy();
    });

    it('updates the row when the local note is edited or cleared', async () => {
        await renderRow('Whale');

        act(() =>
            useUserNicknameStore.getState().setMemo('usr_friend', 'Dolphin')
        );
        expect(screen.getByText('mrwhxLEmE (Dolphin)')).toBeTruthy();

        act(() => useUserNicknameStore.getState().setMemo('usr_friend', ''));
        expect(screen.getByText('mrwhxLEmE')).toBeTruthy();
    });

    it('does not show a nickname on the current user row', async () => {
        await renderRow('Me', true);

        expect(screen.getByText('mrwhxLEmE')).toBeTruthy();
    });
});
