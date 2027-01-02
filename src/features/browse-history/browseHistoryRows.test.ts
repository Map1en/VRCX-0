import { describe, expect, it } from 'vitest';

import type { BrowseHistoryItemOutput } from '@/platform/tauri/bindings';

import {
    BROWSE_HISTORY_CARD_HEIGHT,
    BROWSE_HISTORY_GRID_GAP,
    BROWSE_HISTORY_HEADING_HEIGHT,
    buildBrowseHistoryRows
} from './browseHistoryRows';

function item(entityId: string, lastViewedAt: string): BrowseHistoryItemOutput {
    return {
        entityKind: 'world',
        entityId,
        title: entityId,
        imageUrl: '',
        firstViewedAt: lastViewedAt,
        lastViewedAt,
        viewCount: 1
    };
}

describe('buildBrowseHistoryRows', () => {
    it('groups days and chunks cards to the current column count', () => {
        const result = buildBrowseHistoryRows(
            [
                item('a', new Date(2026, 7, 5, 12).toISOString()),
                item('b', new Date(2026, 7, 5, 11).toISOString()),
                item('c', new Date(2026, 7, 5, 10).toISOString()),
                item('d', new Date(2026, 7, 4, 10).toISOString())
            ],
            2
        );

        expect(result.rows.map((row) => row.kind)).toEqual([
            'heading',
            'cards',
            'cards',
            'heading',
            'cards'
        ]);
        expect(result.totalHeight).toBe(
            BROWSE_HISTORY_HEADING_HEIGHT * 2 +
                (BROWSE_HISTORY_CARD_HEIGHT + BROWSE_HISTORY_GRID_GAP) * 3
        );
    });
});
