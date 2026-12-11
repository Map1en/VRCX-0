import type { GroupProfileRecord } from '@/domain/entities/group';
import type { GroupMemberVisibility } from '@/platform/tauri/bindings';

export type MyGroupRow = GroupProfileRecord;

export function memberVisibility(group: MyGroupRow): GroupMemberVisibility {
    const value = group.memberVisibility;
    return value === 'friends' || value === 'hidden' ? value : 'visible';
}

export function isOwnGroup(
    group: MyGroupRow,
    currentUserId: string | null | undefined
) {
    return Boolean(group.ownerId) && group.ownerId === currentUserId;
}

export function formatGroupCode(
    group: Pick<MyGroupRow, 'shortCode' | 'discriminator'>
) {
    return group.shortCode
        ? `${group.shortCode}${group.discriminator ? `.${group.discriminator}` : ''}`
        : '';
}
