// @vitest-environment jsdom

import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { FeedFriendActions, FeedRow } from '@/components/feed/feedTypes';
import { TooltipProvider } from '@/ui/shadcn/tooltip';

import { getFeedColumnDensityConfig } from '../feedColumnsDensity';
import {
    formatFeedExactTime,
    formatFeedRelativeTime
} from '../feedTimeDisplay';

vi.mock('../components/FeedTableParts', () => ({
    FeedUserAvatarButton: () => null,
    FeedUserLink: () => null
}));

vi.mock('@/components/feed/FeedDetailCell', () => ({
    FeedDetailCell: () => null
}));

import { FeedColumnItem } from './FeedColumnItem';

describe('FeedColumnItem', () => {
    afterEach(() => {
        vi.useRealTimers();
    });

    it('shows the exact time when the relative time is hovered', async () => {
        vi.useFakeTimers({ toFake: ['Date'] });
        vi.setSystemTime(new Date('2026-12-16T06:00:00.000Z'));
        const createdAt = '2026-12-16T05:39:00.000Z';
        render(
            <TooltipProvider>
                <FeedColumnItem
                    actions={{} as FeedFriendActions}
                    densityConfig={getFeedColumnDensityConfig('compact')}
                    loadingPreviousInstancesKey=""
                    onOpenPreviousInstances={() => {}}
                    row={{ type: 'GPS', created_at: createdAt } as FeedRow}
                    showTypeHint={false}
                    timeDisplayMode="relative"
                />
            </TooltipProvider>
        );

        const label = screen.getByText(
            formatFeedRelativeTime(createdAt, Date.now())
        );
        fireEvent.pointerEnter(label, { pointerType: 'mouse' });

        await waitFor(() => {
            expect(
                screen.getByText(formatFeedExactTime(createdAt, 'long'))
            ).toBeTruthy();
        });
    });
});
