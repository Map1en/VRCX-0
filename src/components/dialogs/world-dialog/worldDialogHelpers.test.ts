import { describe, expect, it } from 'vitest';

import {
    canCreateGroupInstance,
    instanceGroupOptions,
    isInstanceCreatableGroup
} from './worldDialogHelpers';

describe('group instance create permissions', () => {
    it('allows each access type only with its matching create permission', () => {
        const group = {
            id: 'grp_1',
            permissions: ['group-instance-plus-create']
        };

        expect(canCreateGroupInstance(group, 'plus')).toBe(true);
        expect(canCreateGroupInstance(group, 'members')).toBe(false);
        expect(canCreateGroupInstance(group, 'public')).toBe(false);
    });

    it('treats the wildcard permission as every create permission', () => {
        const group = { id: 'grp_1', permissions: ['*'] };

        expect(canCreateGroupInstance(group, 'members')).toBe(true);
        expect(canCreateGroupInstance(group, 'plus')).toBe(true);
        expect(canCreateGroupInstance(group, 'public')).toBe(true);
    });

    it('blocks public instances for private groups', () => {
        const group = { id: 'grp_1', privacy: 'private', permissions: ['*'] };

        expect(canCreateGroupInstance(group, 'public')).toBe(false);
        expect(canCreateGroupInstance(group, 'plus')).toBe(true);
    });

    it('allows every access type when permissions are unknown', () => {
        expect(canCreateGroupInstance({ id: 'grp_1' }, 'public')).toBe(true);
        expect(canCreateGroupInstance(null, 'members')).toBe(true);
    });

    it('keeps groups without any create permission out of the creatable set', () => {
        expect(
            isInstanceCreatableGroup({
                id: 'grp_1',
                permissions: ['group-members-manage']
            })
        ).toBe(false);
        expect(
            isInstanceCreatableGroup({
                id: 'grp_1',
                permissions: ['group-instance-open-create']
            })
        ).toBe(true);
    });
});

describe('instanceGroupOptions', () => {
    const group = {
        groupId: 'grp_1',
        name: 'One',
        shortCode: null,
        iconUrl: null,
        memberCount: null,
        privacy: 'default',
        permissions: ['group-members-manage']
    };

    it('carries permissions and privacy into the picker options', () => {
        expect(
            instanceGroupOptions({
                currentUserId: 'usr_self',
                groups: [group],
                permissionsDegraded: false
            })
        ).toEqual([
            {
                id: 'grp_1',
                groupId: 'grp_1',
                name: 'One',
                privacy: 'default',
                permissions: ['group-members-manage']
            }
        ]);
    });

    it('drops permissions when the permission request failed so nothing is filtered', () => {
        const [option] = instanceGroupOptions({
            currentUserId: 'usr_self',
            groups: [group],
            permissionsDegraded: true
        });

        expect(option.permissions).toBeUndefined();
        expect(isInstanceCreatableGroup(option)).toBe(true);
    });
});
