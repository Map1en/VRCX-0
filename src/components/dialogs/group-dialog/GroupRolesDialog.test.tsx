// @vitest-environment jsdom

import { cleanup, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { normalize } from '@/repositories/group-profile/profile';

const mocks = vi.hoisted(() => ({
    snapshot: null as Record<string, unknown> | null,
    appVrchatGroupRolesGet: vi.fn(),
    appVrchatGroupPermissionsGet: vi.fn()
}));

vi.mock('@/platform/tauri/bindings', () => ({
    commands: {
        appVrchatGroupRolesGet: mocks.appVrchatGroupRolesGet,
        appVrchatGroupPermissionsGet: mocks.appVrchatGroupPermissionsGet
    }
}));

vi.mock('@/repositories/groupProfileRepository', () => ({ default: {} }));

vi.mock('@/services/toastService', () => ({ toast: { add: vi.fn() } }));

vi.mock('@/state/modalStore', () => ({
    useModalStore: <T,>(selector: (state: { confirm: () => void }) => T) =>
        selector({ confirm: vi.fn() })
}));

vi.mock('@/state/vrchatConfigStore', () => ({
    useVrchatConfigStore: <T,>(
        selector: (state: { snapshot: Record<string, unknown> | null }) => T
    ) => selector({ snapshot: mocks.snapshot })
}));

import { GroupRolesDialog } from './GroupRolesDialog';

const group = normalize({
    id: 'grp_1',
    name: 'Club',
    myMember: {
        membershipStatus: 'member',
        permissions: ['group-roles-manage']
    }
});

function respondWithRoles(count: number) {
    mocks.appVrchatGroupRolesGet.mockResolvedValue({
        status: 200,
        data: JSON.stringify(
            Array.from({ length: count }, (_, index) => ({
                id: `grol_${index}`,
                name: `Role ${index}`,
                order: index
            }))
        )
    });
}

async function newRoleButton(count: string) {
    render(
        <GroupRolesDialog
            open
            group={group}
            currentUserId="usr_me"
            onOpenChange={vi.fn()}
            onChanged={vi.fn()}
        />
    );
    await waitFor(() => expect(screen.getByText(count)).toBeTruthy());
    return screen.getByRole('button', { name: 'dialog.group_roles.new_role' });
}

beforeEach(() => {
    mocks.snapshot = null;
    mocks.appVrchatGroupPermissionsGet.mockResolvedValue({
        status: 200,
        data: '[]'
    });
});

afterEach(cleanup);

describe('GroupRolesDialog', () => {
    it('stops creating roles once the group reaches the VRChat role limit', async () => {
        mocks.snapshot = { constants: { GROUPS: { MAX_ROLES: 3 } } };
        respondWithRoles(3);

        expect((await newRoleButton('3/3')).hasAttribute('disabled')).toBe(
            true
        );
    });

    it('allows a new role below the 50 role fallback limit', async () => {
        respondWithRoles(49);

        expect((await newRoleButton('49/50')).hasAttribute('disabled')).toBe(
            false
        );
    });
});
