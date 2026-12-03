import { describe, expect, it } from 'vitest';

import { placeNodeLabels } from './mutualFriendsLabelPlacement';

const VIEWPORT = {
    width: 400,
    height: 300,
    labelHeight: 14,
    margin: 5,
    gap: 2
};

function node(id: string, x: number, y: number, priority = 0) {
    return { id, x, y, radius: 10, labelWidth: 60, priority };
}

describe('placeNodeLabels', () => {
    it('puts a lone label on the right', () => {
        expect(placeNodeLabels([node('a', 100, 100)], VIEWPORT)).toEqual(
            new Map([['a', 'right']])
        );
    });

    it('moves a label to another side instead of covering a neighbor node', () => {
        const placements = placeNodeLabels(
            [node('a', 100, 100, 2), node('b', 140, 100, 1)],
            VIEWPORT
        );

        expect(placements.get('a')).toBe('left');
        expect(placements.get('b')).toBe('right');
    });

    it('keeps labels inside the viewport', () => {
        expect(placeNodeLabels([node('a', 380, 150)], VIEWPORT)).toEqual(
            new Map([['a', 'left']])
        );
    });

    it('hides the lower priority label when every side is taken', () => {
        const crowded = [
            node('hub', 200, 150, 5),
            node('right', 240, 150),
            node('left', 160, 150),
            node('below', 200, 185),
            node('above', 200, 115)
        ];

        const placements = placeNodeLabels(crowded, VIEWPORT);

        expect(placements.has('hub')).toBe(false);
        for (const id of ['right', 'left', 'below', 'above']) {
            expect(placements.has(id)).toBe(true);
        }
    });
});
