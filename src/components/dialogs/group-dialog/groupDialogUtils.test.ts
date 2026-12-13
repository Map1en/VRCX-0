import { describe, expect, it } from 'vitest';

import { normalize } from '@/repositories/group-profile/profile';

import {
    groupConfigLimits,
    groupProfileUpdateFromGroup,
    hasGroupModerationPermission,
    hasGroupPermission
} from './groupDialogUtils';

describe('group dialog permissions', () => {
    it('allows direct member permission and direct wildcard permission', () => {
        expect(
            hasGroupPermission(
                {
                    myMember: {
                        permissions: ['group-announcement-manage']
                    }
                },
                'group-announcement-manage'
            )
        ).toBe(true);

        expect(
            hasGroupPermission(
                {
                    myMember: {
                        permissions: ['*']
                    }
                },
                'group-members-manage'
            )
        ).toBe(true);
    });

    it('inherits permissions from matching member role ids only', () => {
        const group = {
            myMember: {
                permissions: [],
                roleIds: ['role_moderator']
            },
            roles: [
                {
                    id: 'role_moderator',
                    permissions: ['group-members-remove']
                },
                {
                    id: 'role_other',
                    permissions: ['group-data-manage']
                }
            ]
        };

        expect(hasGroupPermission(group, 'group-members-remove')).toBe(true);
        expect(hasGroupPermission(group, 'group-data-manage')).toBe(false);
    });

    it('inherits wildcard permissions from a matching role', () => {
        expect(
            hasGroupPermission(
                {
                    myMember: {
                        roleIds: ['role_owner']
                    },
                    roles: [
                        {
                            id: 'role_owner',
                            permissions: ['*']
                        }
                    ]
                },
                'group-audit-view'
            )
        ).toBe(true);
    });

    it('denies malformed member and role permission payloads', () => {
        expect(hasGroupPermission(null, 'group-members-manage')).toBe(false);
        expect(
            hasGroupPermission(
                {
                    myMember: {
                        permissions: 'group-members-manage',
                        roleIds: 'role_moderator'
                    },
                    roles: [
                        {
                            id: 'role_moderator',
                            permissions: ['group-members-manage']
                        }
                    ]
                },
                'group-members-manage'
            )
        ).toBe(false);
    });

    it('detects any moderation permission but ignores non-moderation permissions', () => {
        expect(
            hasGroupModerationPermission({
                myMember: {
                    permissions: ['group-bans-manage']
                }
            })
        ).toBe(true);

        expect(
            hasGroupModerationPermission({
                myMember: {
                    permissions: ['group-members-remove']
                }
            })
        ).toBe(true);

        expect(
            hasGroupModerationPermission({
                myMember: {
                    permissions: ['group-roles-assign']
                }
            })
        ).toBe(true);

        expect(
            hasGroupModerationPermission({
                myMember: {
                    permissions: ['group-announcement-manage']
                }
            })
        ).toBe(false);
    });
});

describe('group profile update', () => {
    it('carries every editable field from the group snapshot', () => {
        expect(
            groupProfileUpdateFromGroup(
                normalize({
                    id: 'grp_1',
                    name: 'Group',
                    shortCode: 'GRP',
                    description: 'Description',
                    joinState: 'request',
                    languages: ['eng', 'jpn', 'kor', 'zho'],
                    rules: 'Rules',
                    links: ['https://example.com'],
                    iconId: 'file_icon',
                    bannerId: '',
                    allowGroupJoinPrompt: true
                })
            )
        ).toEqual({
            name: 'Group',
            shortCode: 'GRP',
            description: 'Description',
            joinState: 'request',
            languages: ['eng', 'jpn', 'kor', 'zho'],
            rules: 'Rules',
            links: ['https://example.com'],
            iconId: 'file_icon',
            bannerId: null,
            allowGroupJoinPrompt: true
        });
    });

    it('refuses to build an update without a known join state', () => {
        expect(
            groupProfileUpdateFromGroup(
                normalize({ id: 'grp_1', name: 'Group', joinState: '' })
            )
        ).toBeNull();
    });
});

describe('group config limits', () => {
    it('reads link, language and role limits from the VRChat config', () => {
        expect(
            groupConfigLimits({
                GROUPS: { MAX_LINKS: 3, MAX_LANGUAGES: 10, MAX_ROLES: 50 }
            })
        ).toEqual({ links: 3, languages: 10, roles: 50 });
    });

    it('falls back to 3 links, 3 languages and 50 roles', () => {
        const fallback = { links: 3, languages: 3, roles: 50 };
        expect(groupConfigLimits(undefined)).toEqual(fallback);
        expect(groupConfigLimits({ GROUPS: null })).toEqual(fallback);
        expect(
            groupConfigLimits({
                GROUPS: { MAX_LINKS: '5', MAX_LANGUAGES: 0, MAX_ROLES: 2.5 }
            })
        ).toEqual(fallback);
    });
});
