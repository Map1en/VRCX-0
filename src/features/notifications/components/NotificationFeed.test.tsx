// @vitest-environment jsdom

import { cleanup, render, screen } from '@testing-library/react';
import type { ComponentProps } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { NotificationFeed } from './NotificationFeed';

vi.mock('./NotificationRow', () => ({
    NotificationRow: () => null
}));

afterEach(() => {
    cleanup();
    vi.useRealTimers();
    vi.unstubAllEnvs();
});

describe('NotificationFeed', () => {
    it.each([
        ['America/New_York', '2026-03-09T00:30', '2026-03-08T12:00'],
        ['America/New_York', '2026-11-01T23:30', '2026-10-31T12:00'],
        ['America/Nuuk', '2026-03-29T23:30', '2026-03-28T12:00']
    ])(
        'labels the previous local day as yesterday in %s at %s',
        (timeZone, now, createdAt) => {
            vi.stubEnv('TZ', timeZone);
            vi.useFakeTimers({ now: new Date(now) });

            render(
                <NotificationFeed
                    canInviteFromCurrentLocation={false}
                    detail=""
                    handlers={
                        {} as ComponentProps<
                            typeof NotificationFeed
                        >['handlers']
                    }
                    loadStatus="ready"
                    hasActiveFilters={false}
                    hasMoreRows={false}
                    loadingMore={false}
                    onShowMore={vi.fn()}
                    onClearFilters={vi.fn()}
                    rows={[
                        {
                            id: 'not_1',
                            type: 'boop',
                            version: 2,
                            createdAt: new Date(createdAt).toISOString()
                        }
                    ]}
                    sourceRowsCount={1}
                />
            );

            expect(
                screen.getByRole('heading', {
                    name: 'view.notification.feed.yesterday'
                })
            ).toBeTruthy();
        }
    );
});
