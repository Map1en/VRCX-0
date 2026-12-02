// @vitest-environment jsdom

import { describe, expect, it } from 'vitest';

import {
    groupModerationHistoryRowAttributes,
    readGroupModerationHistoryUser
} from './GroupModerationUserHistoryMenu';

describe('GroupModerationUserHistoryMenu', () => {
    it('reads the user of the row that was right-clicked', () => {
        const row = document.createElement('tr');
        for (const [key, value] of Object.entries(
            groupModerationHistoryRowAttributes('usr_bob', 'Bob')
        )) {
            row.setAttribute(key, value);
        }
        const cell = document.createElement('td');
        row.append(cell);

        expect(readGroupModerationHistoryUser(cell)).toEqual({
            id: 'usr_bob',
            name: 'Bob'
        });
    });

    it('offers nothing for rows without a user', () => {
        const row = document.createElement('tr');
        for (const [key, value] of Object.entries(
            groupModerationHistoryRowAttributes('', 'Nobody')
        )) {
            row.setAttribute(key, value);
        }

        expect(readGroupModerationHistoryUser(row)).toBeNull();
        expect(readGroupModerationHistoryUser(null)).toBeNull();
    });
});
