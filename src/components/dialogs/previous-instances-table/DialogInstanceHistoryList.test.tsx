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
    PreviousInstanceWorldLocation: ({ showOwner }: { showOwner?: boolean }) => (
        <span>
            {showOwner === false ? 'location only' : 'location with owner'}
        </span>
    ),
    InstanceCreatorCell: ({ row }: { row: { location: string } }) => (
        <span>owner:{row.location}</span>
    )
}));

vi.mock('@/lib/useKnownUser', () => ({
    useKnownUserFacts: () => ({
        usr_owner: { id: 'usr_owner', displayName: 'Owner Person' }
    })
}));

import { DialogInstanceHistoryList } from './DialogInstanceHistoryList';

const instances = [
    {
        created_at: '2025-03-04T05:06:07.000Z',
        location: 'wrld_1:123~private(usr_owner)',
        worldName: 'World One',
        time: 60000
    },
    {
        created_at: '2024-01-02T05:06:07.000Z',
        location: 'wrld_2:456~private(usr_other)',
        worldName: 'World Two',
        time: 60000
    }
];

function search(value: string) {
    fireEvent.change(
        screen.getByPlaceholderText(
            'dialog.previous_instances.search_placeholder'
        ),
        { target: { value } }
    );
}

describe('DialogInstanceHistoryList', () => {
    afterEach(() => cleanup());

    it('shows the year and the instance owner for user history rows', () => {
        render(
            <DialogInstanceHistoryList instances={instances} variant="user" />
        );

        expect(screen.getByText(/2025/)).toBeTruthy();
        expect(
            screen.getByText('owner:wrld_1:123~private(usr_owner)')
        ).toBeTruthy();
    });

    it('offers a way back when opened from another tab', () => {
        const onBack = vi.fn();
        render(
            <DialogInstanceHistoryList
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

    it('finds rows by the date and creator name shown in the row', () => {
        render(
            <DialogInstanceHistoryList instances={instances} variant="user" />
        );
        const shownDate = screen.getByText(/2025/).textContent ?? '';

        search(shownDate);
        expect(screen.getByText('World One')).toBeTruthy();
        expect(screen.queryByText('World Two')).toBeNull();

        search('owner person');
        expect(screen.getByText('World One')).toBeTruthy();
        expect(screen.queryByText('World Two')).toBeNull();
    });

    it('labels the user history columns', () => {
        render(
            <DialogInstanceHistoryList instances={instances} variant="user" />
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

    it('renders only the 50 most recent rows and says so', () => {
        const manyRows = Array.from({ length: 60 }, (_, index) => ({
            created_at: new Date(Date.UTC(2025, 0, 1, 0, index)).toISOString(),
            location: `wrld_${index}:1~private(usr_owner)`,
            worldName: `Visit ${index}`,
            time: 60000
        }));
        render(
            <DialogInstanceHistoryList instances={manyRows} variant="group" />
        );

        expect(screen.getByText('Visit 59')).toBeTruthy();
        expect(screen.getByText('Visit 10')).toBeTruthy();
        expect(screen.queryByText('Visit 9')).toBeNull();
        expect(
            screen.getByText(
                'dialog.previous_instances.label.showing_recent_count'
            )
        ).toBeTruthy();
    });

    it('shows the world of each instance in group history', () => {
        render(
            <DialogInstanceHistoryList instances={instances} variant="group" />
        );

        expect(screen.getByText('table.previous_instances.world')).toBeTruthy();
        expect(screen.getByText('World One')).toBeTruthy();
        expect(screen.queryByText('location only')).toBeNull();
    });

    it('gives world history rows the same creator column as user history', () => {
        render(
            <DialogInstanceHistoryList instances={instances} variant="world" />
        );

        expect(
            screen.getByText('table.previous_instances.instance_name')
        ).toBeTruthy();
        expect(
            screen.getByText('table.previous_instances.instance_creator')
        ).toBeTruthy();
        expect(
            screen.getByText('owner:wrld_1:123~private(usr_owner)')
        ).toBeTruthy();
        expect(screen.getAllByText('location only')).toHaveLength(2);
        expect(screen.queryByText('location with owner')).toBeNull();
    });
});
