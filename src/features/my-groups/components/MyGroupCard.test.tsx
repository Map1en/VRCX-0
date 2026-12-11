// @vitest-environment jsdom

import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@/services/dialogService', () => ({
    openGroupDialog: vi.fn()
}));

import { openGroupDialog } from '@/services/dialogService';

import type { MyGroupRow } from '../myGroupsRows';
import { MyGroupCard } from './MyGroupCard';

const group: MyGroupRow = {
    bannerUrl: '',
    description: '',
    discriminator: '1234',
    displayName: 'Example Group',
    iconUrl: '',
    id: 'grp_example',
    languages: [],
    links: [],
    memberCount: 42,
    memberVisibility: 'hidden',
    membershipStatus: 'member',
    name: 'Example Group',
    onlineMemberCount: 0,
    ownerDisplayName: 'Owner',
    ownerId: 'usr_owner',
    privacy: 'default',
    roles: [],
    rules: '',
    shortCode: 'TEST',
    tags: [],
    url: ''
};

function renderCard({
    selectionActive,
    selected = false,
    actionsDisabled = false,
    onToggleSelected = vi.fn()
}: {
    selectionActive: boolean;
    selected?: boolean;
    actionsDisabled?: boolean;
    onToggleSelected?: (
        groupId: string,
        checked: boolean,
        shift: boolean
    ) => void;
}) {
    return render(
        <MyGroupCard
            group={group}
            selectionActive={selectionActive}
            selected={selected}
            actionsDisabled={actionsDisabled}
            isOwner
            onToggleSelected={onToggleSelected}
            onSetVisibility={vi.fn()}
            onLeave={vi.fn()}
        />
    );
}

describe('MyGroupCard', () => {
    beforeEach(() => {
        vi.mocked(openGroupDialog).mockClear();
    });
    afterEach(cleanup);

    it('toggles selection from the card instead of showing row actions while selecting', () => {
        const onToggleSelected = vi.fn();
        const { container } = renderCard({
            selectionActive: true,
            selected: true,
            onToggleSelected
        });

        expect(
            screen.queryByLabelText('view.my_groups.row_actions')
        ).toBeNull();

        const card = container.querySelector('button[aria-pressed="true"]');
        expect(card).not.toBeNull();
        fireEvent.click(card as Element, { shiftKey: true });
        expect(onToggleSelected).toHaveBeenCalledWith(
            'grp_example',
            false,
            true
        );
        expect(openGroupDialog).not.toHaveBeenCalled();
    });

    it('opens the group from the card and selects from the checkbox outside selection', () => {
        const onToggleSelected = vi.fn();
        renderCard({ selectionActive: false, onToggleSelected });

        fireEvent.click(
            screen.getByRole('checkbox', {
                name: 'common.actions.select Example Group'
            })
        );
        expect(onToggleSelected).toHaveBeenCalledWith(
            'grp_example',
            true,
            false
        );
        expect(openGroupDialog).not.toHaveBeenCalled();
    });

    it('shows ownership and visibility beside the name outside selection', () => {
        renderCard({ selectionActive: false });

        expect(
            screen.getByLabelText('dialog.group.label.owner_2')
        ).toBeTruthy();
        expect(
            screen.getByLabelText('dialog.group.actions.visibility_hidden')
        ).toBeTruthy();
        expect(
            screen.getByLabelText('view.my_groups.row_actions')
        ).toBeTruthy();
    });

    it('disables the row action trigger while a batch action is busy', () => {
        renderCard({ selectionActive: false, actionsDisabled: true });

        const trigger = screen.getByLabelText('view.my_groups.row_actions');
        expect(trigger.hasAttribute('disabled')).toBe(true);
    });
});
