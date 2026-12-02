import { describe, expect, it } from 'vitest';

import { sanitizeNotificationFilters } from './notificationTableState';

describe('notification filter helpers', () => {
    it('keeps only known notification types', () => {
        expect(
            sanitizeNotificationFilters(
                ['invite', 'unknown', 'message'],
                ['invite', 'message']
            )
        ).toEqual(['invite', 'message']);
    });
});
