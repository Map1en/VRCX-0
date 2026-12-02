import {
    commands,
    type HttpApiExecuteResponse,
    type NotificationListCursor,
    type NotificationListItemOutput,
    type NotificationListQueryInput,
    type RequestInviteRequest,
    type VrchatBoopInput,
    type VrchatRequestInvitePhotoSendInput,
    type VrchatRequestInviteSendInput
} from '@/platform/tauri/bindings';
import { isRecord } from '@/shared/utils/record';

import configRepository from './configRepository';
import { unwrapVrchatResponse } from './vrchatRequest';

type NotificationDetails = Record<string, unknown> & {
    displayLocation?: string;
    emojiId?: unknown;
    inventoryItemId?: unknown;
    groupId?: string;
    groupName?: string;
    imageUrl?: string;
    inviteMessage?: string;
    requestMessage?: string;
    responseMessage?: string;
    senderDisplayName?: string;
    worldId?: string;
    worldName?: string;
};
type NotificationData = Record<string, unknown> & {
    announcementTitle?: string;
    groupId?: string;
    groupName?: string;
    senderDisplayName?: string;
};
export type NotificationResponse = Record<string, unknown> & {
    data?: unknown;
    icon?: string;
    text?: string;
    textKey?: string;
    type?: string;
};
type NotificationListRow = Omit<
    NotificationListItemOutput,
    'details' | 'data' | 'responses'
> & {
    details: NotificationDetails;
    data: NotificationData;
    responses: NotificationResponse[];
};
export type NotificationRow = Omit<
    Partial<NotificationListRow>,
    'createdAt' | 'created_at' | 'updatedAt' | 'expiresAt'
> &
    Record<string, unknown> & {
        createdAt?: string | number | null;
        created_at?: string | number | null;
        updatedAt?: string | number | null;
        expiresAt?: string | null;
        displayLocation?: string;
        groupName?: string;
        senderDisplayName?: string;
        senderUserIcon?: string;
        worldName?: string;
    };

type NotificationRecord = NotificationRow;

interface NotificationUserOptions {
    userId?: string;
}

interface NotificationActionOptions {
    imageData?: string;
    receiverUserId?: string;
    userId?: string;
    emojiId?: string;
    inventoryItemId?: string;
    params?: RequestInviteRequest;
}

export type { NotificationListCursor };

export const NOTIFICATION_LIST_LOAD_LIMIT = 500;
export const NOTIFICATION_OLDER_PAGE_SIZE = 100;

export const NOTIFICATION_TYPES = Object.freeze([
    'requestInvite',
    'invite',
    'requestInviteResponse',
    'inviteResponse',
    'invite.instance.contentGated',
    'friendRequest',
    'ignoredFriendRequest',
    'message',
    'boop',
    'event.announcement',
    'groupChange',
    'group.announcement',
    'group.event.created',
    'group.event.starting',
    'group.post',
    'group.informative',
    'group.invite',
    'group.joinRequest',
    'group.transfer',
    'group.queueReady',
    'moderation.warning.group',
    'moderation.report.closed',
    'moderation.contentrestriction',
    'moderation.notice',
    'moderation.sanction',
    'votetokick',
    'instance.closed',
    'economy.alert',
    'economy.received.gift',
    'badge.earned',
    'vrcplus.gift',
    'avatarreview.success',
    'avatarreview.failure',
    'promo.redeem',
    'twitchdrop.fulfilled',
    'text.adventure'
]);

function normalizeUserId(value?: string | null): string {
    return value?.trim() ?? '';
}

function normalizeNotificationFilters(filters: readonly string[]): string[] {
    return filters.map((value) => value.trim()).filter(Boolean);
}

function normalizeNotificationLimit(value: number, fallback: number): number {
    return Number.isFinite(value) && value > 0 ? Math.floor(value) : fallback;
}

function normalizeNotificationObject(value: unknown): Record<string, unknown> {
    return isRecord(value) ? value : {};
}

function normalizeNotificationResponses(
    value: unknown
): NotificationResponse[] {
    return Array.isArray(value)
        ? value.filter(isRecord).map((response) => ({ ...response }))
        : [];
}

function normalizeNotificationListRow(
    row: NotificationListItemOutput
): NotificationListRow {
    return {
        ...row,
        details: normalizeNotificationObject(row.details),
        data: normalizeNotificationObject(row.data),
        responses: normalizeNotificationResponses(row.responses)
    };
}

function unwrapVrchatNotificationResponse<TJson = NotificationRecord>(
    response: HttpApiExecuteResponse,
    path: string
) {
    return unwrapVrchatResponse<TJson>(response, path, {
        fallbackMessage: 'VRChat notification request failed'
    });
}

export function notificationListCursorOf(
    row: Pick<NotificationListRow, 'createdAt' | 'id'> | undefined
): NotificationListCursor | null {
    return row?.id && row.createdAt
        ? { createdAt: row.createdAt, id: row.id }
        : null;
}

async function queryNotifications({
    userId,
    search = '',
    filters = [],
    cursor = null,
    limit
}: NotificationUserOptions & {
    search?: string;
    filters?: string[];
    cursor?: NotificationListCursor | null;
    limit?: number;
} = {}): Promise<NotificationListRow[]> {
    const normalizedUserId = normalizeUserId(userId);
    if (!normalizedUserId) {
        return [];
    }

    const normalizedSearch = String(search || '').trim();
    const normalizedFilters = normalizeNotificationFilters(filters);
    const isSearchOrFiltered =
        Boolean(normalizedSearch) || normalizedFilters.length > 0;
    const resolvedLimit =
        limit ??
        (isSearchOrFiltered
            ? normalizeNotificationLimit(
                  await configRepository.getInt('searchLimit', 50000),
                  50000
              )
            : NOTIFICATION_LIST_LOAD_LIMIT);
    const query = {
        userId: normalizedUserId,
        search: normalizedSearch,
        filters: normalizedFilters,
        perTableLimit: isSearchOrFiltered ? resolvedLimit : resolvedLimit * 2,
        limit: resolvedLimit,
        includeUnseen: !isSearchOrFiltered && !cursor,
        cursor
    } satisfies NotificationListQueryInput;
    const rows = await commands.appNotificationListQuery(query);
    return rows.map(normalizeNotificationListRow);
}

async function expireNotificationV2({
    userId,
    id
}: NotificationUserOptions & { id?: string } = {}) {
    const normalizedUserId = normalizeUserId(userId);
    const normalizedId = normalizeUserId(id);
    if (!normalizedUserId || !normalizedId) {
        return;
    }

    await commands.appNotificationV2Expire(normalizedUserId, normalizedId);
}

async function seenNotificationV2({
    userId,
    id
}: NotificationUserOptions & { id?: string } = {}) {
    const normalizedUserId = normalizeUserId(userId);
    const normalizedId = normalizeUserId(id);
    if (!normalizedUserId || !normalizedId) {
        return;
    }

    await commands.appNotificationV2MarkSeen(normalizedUserId, normalizedId);
}

async function updateNotificationExpired({
    userId,
    notification
}: NotificationUserOptions & { notification?: NotificationRecord } = {}) {
    const normalizedUserId = normalizeUserId(userId);
    const normalizedId = normalizeUserId(notification?.id);
    if (!normalizedUserId || !normalizedId) {
        return;
    }

    await commands.appNotificationUpdateExpired(
        normalizedUserId,
        normalizedId,
        Boolean(notification?.$isExpired)
    );
}

async function deleteNotification({
    userId,
    id
}: NotificationUserOptions & { id?: string }) {
    const normalizedUserId = normalizeUserId(userId);
    const normalizedId = id?.trim() ?? '';
    if (!normalizedUserId || !normalizedId) {
        return;
    }

    await commands.appNotificationDelete(normalizedUserId, normalizedId);
}

async function expireNotification({
    userId,
    id
}: NotificationUserOptions & { id?: string }) {
    const normalizedUserId = normalizeUserId(userId);
    const normalizedId = id?.trim() ?? '';
    if (!normalizedUserId || !normalizedId) {
        return;
    }

    await commands.appNotificationExpire(normalizedUserId, normalizedId);
}

async function sendRequestInvite({
    receiverUserId,
    params = {}
}: NotificationActionOptions = {}) {
    const normalizedReceiverUserId = receiverUserId?.trim() ?? '';
    if (!normalizedReceiverUserId) {
        return null;
    }

    const input = {
        receiverUserId: normalizedReceiverUserId,
        params
    } satisfies VrchatRequestInviteSendInput;
    const response = await commands.appVrchatRequestInviteSend(input);
    return unwrapVrchatNotificationResponse(
        response,
        `requestInvite/${encodeURIComponent(normalizedReceiverUserId)}`
    );
}

async function sendRequestInvitePhoto({
    receiverUserId,
    params = {},
    imageData
}: NotificationActionOptions = {}) {
    const normalizedReceiverUserId = receiverUserId?.trim() ?? '';
    const normalizedImageData = imageData?.trim() ?? '';
    if (!normalizedReceiverUserId || !normalizedImageData) {
        return null;
    }

    const input = {
        receiverUserId: normalizedReceiverUserId,
        params,
        imageData: normalizedImageData
    } satisfies VrchatRequestInvitePhotoSendInput;
    const response = await commands.appVrchatRequestInvitePhotoSend(input);
    return unwrapVrchatNotificationResponse(
        response,
        `requestInvite/${encodeURIComponent(normalizedReceiverUserId)}/photo`
    );
}

async function sendBoop({
    userId,
    emojiId = '',
    inventoryItemId = ''
}: NotificationActionOptions = {}) {
    const normalizedUserId = userId?.trim() ?? '';
    if (!normalizedUserId) {
        return null;
    }

    const input = {
        userId: normalizedUserId,
        emojiId: emojiId.trim(),
        inventoryItemId: inventoryItemId.trim()
    } satisfies VrchatBoopInput;
    const response = await commands.appVrchatBoopSend(input);
    return unwrapVrchatNotificationResponse(
        response,
        `users/${encodeURIComponent(normalizedUserId)}/boop`
    );
}

const notificationPersistenceRepository = Object.freeze({
    expireNotificationV2,
    queryNotifications,
    deleteNotification,
    expireNotification,
    sendRequestInvite,
    sendRequestInvitePhoto,
    sendBoop,
    seenNotificationV2,
    updateNotificationExpired
});

export default notificationPersistenceRepository;
