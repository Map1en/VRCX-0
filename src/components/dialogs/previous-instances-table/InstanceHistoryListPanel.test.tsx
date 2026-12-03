// @vitest-environment jsdom

import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', async (importOriginal) => ({
    ...(await importOriginal<typeof import('react-i18next')>()),
    useTranslation: () => ({ t: (key: string) => key })
}));

vi.mock('@/components/instances/InstanceActionBar', () => ({
    InstanceActionBar: () => null
}));

vi.mock('@/components/location/StaticLocation', () => ({
    StaticLocation: ({ hint }: { hint: string }) => <span>{hint}</span>
}));

vi.mock('./PreviousInstancesViewParts', () => ({
    DialogEmptyState: () => null,
    PreviousInstanceDetailsPanel: () => null,
    PreviousInstanceWorldLocation: () => null,
    InstanceCreatorCell: ({ row }: { row: { location: string } }) => (
        <span>owner:{row.location}</span>
    )
}));

import { InstanceHistoryListPanel } from './InstanceHistoryListPanel';

const instances = [
    {
        created_at: '2025-03-04T05:06:07.000Z',
        location: 'wrld_1:123~private(usr_owner)',
        worldName: 'World One',
        time: 60000
    }
];

describe('InstanceHistoryListPanel', () => {
    afterEach(() => cleanup());

    it('shows the year and the instance owner for user history rows', () => {
        render(
            <InstanceHistoryListPanel instances={instances} variant="user" />
        );

        expect(screen.getByText(/2025/)).toBeTruthy();
        expect(
            screen.getByText('owner:wrld_1:123~private(usr_owner)')
        ).toBeTruthy();
    });

    it('offers a way back when opened from another tab', () => {
        const onBack = vi.fn();
        render(
            <InstanceHistoryListPanel
                instances={instances}
                variant="user"
                onBack={onBack}
            />
        );

        fireEvent.click(screen.getByText('dialog.user.info.header'));

        expect(onBack).toHaveBeenCalledOnce();
        expect(
            screen.getByText('dialog.previous_instances.header')
        ).toBeTruthy();
    });

    it('labels the user history columns', () => {
        render(
            <InstanceHistoryListPanel instances={instances} variant="user" />
        );

        for (const key of [
            'table.previous_instances.date',
            'table.previous_instances.world',
            'table.previous_instances.instance_creator',
            'table.previous_instances.time'
        ]) {
            expect(screen.getByText(key)).toBeTruthy();
        }
    });

    it('labels the world history columns without a creator column', () => {
        render(
            <InstanceHistoryListPanel instances={instances} variant="world" />
        );

        expect(
            screen.getByText('table.previous_instances.instance_name')
        ).toBeTruthy();
        expect(
            screen.queryByText('table.previous_instances.instance_creator')
        ).toBeNull();
    });

    it('leaves the owner to the location summary for world history rows', () => {
        render(
            <InstanceHistoryListPanel instances={instances} variant="world" />
        );

        expect(screen.queryByText(/^owner:/)).toBeNull();
    });
});
