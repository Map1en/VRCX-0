import { beforeEach, describe, expect, it, vi } from 'vitest';

const commandMocks = vi.hoisted(() => ({
    appNotificationListQuery: vi.fn()
}));

const configMocks = vi.hoisted(() => ({
    getInt: vi.fn()
}));

vi.mock('@/platform/tauri/bindings', () => ({ commands: commandMocks }));
vi.mock('./configRepository', () => ({ default: configMocks }));

import notificationPersistenceRepository from './notificationPersistenceRepository';

describe('notificationPersistenceRepository', () => {
    beforeEach(() => {
        vi.resetAllMocks();
        configMocks.getInt.mockImplementation(
            async (key: string, fallback: number) =>
                key === 'maxTableSize_v2' ? 250 : fallback
        );
        commandMocks.appNotificationListQuery.mockResolvedValue([]);
    });

    it('loads a fixed default page that ignores the table limit setting', async () => {
        commandMocks.appNotificationListQuery.mockResolvedValueOnce([
            {
                id: 'notification_1',
                details: null,
                data: 'invalid',
                responses: [{ type: 'accept' }, null, 'invalid']
            }
        ]);

        await expect(
            notificationPersistenceRepository.queryNotifications({
                userId: ' usr_1 '
            })
        ).resolves.toEqual([
            {
                id: 'notification_1',
                details: {},
                data: {},
                responses: [{ type: 'accept' }]
            }
        ]);
        expect(commandMocks.appNotificationListQuery).toHaveBeenCalledWith({
            userId: 'usr_1',
            search: '',
            filters: [],
            perTableLimit: 1000,
            limit: 500,
            includeUnseen: true,
            cursor: null
        });
        expect(configMocks.getInt).not.toHaveBeenCalled();
    });

    it('continues after a cursor without expanding unseen rows', async () => {
        const cursor = { createdAt: '2026-09-01T00:00:00Z', id: 'not_1' };

        await notificationPersistenceRepository.queryNotifications({
            userId: 'usr_1',
            cursor,
            limit: 100
        });

        expect(commandMocks.appNotificationListQuery).toHaveBeenCalledWith({
            userId: 'usr_1',
            search: '',
            filters: [],
            perTableLimit: 200,
            limit: 100,
            includeUnseen: false,
            cursor
        });
    });

    it('uses the search limit and disables unseen expansion for filtered queries', async () => {
        configMocks.getInt.mockImplementation(async (key: string) =>
            key === 'searchLimit' ? 1200 : 250
        );

        await notificationPersistenceRepository.queryNotifications({
            userId: 'usr_1',
            search: ' sender ',
            filters: [' invite ', '']
        });

        expect(commandMocks.appNotificationListQuery).toHaveBeenCalledWith({
            userId: 'usr_1',
            search: 'sender',
            filters: ['invite'],
            perTableLimit: 1200,
            limit: 1200,
            includeUnseen: false,
            cursor: null
        });
    });

    it('skips list IPC when no current user id is available', async () => {
        await expect(
            notificationPersistenceRepository.queryNotifications({
                userId: ' '
            })
        ).resolves.toEqual([]);
        expect(configMocks.getInt).not.toHaveBeenCalled();
        expect(commandMocks.appNotificationListQuery).not.toHaveBeenCalled();
    });
});
