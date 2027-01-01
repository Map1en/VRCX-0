// @vitest-environment jsdom

import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';

vi.mock('react-i18next', async (importOriginal) => ({
    ...(await importOriginal<typeof import('react-i18next')>()),
    useTranslation: () => ({ t: (key: string) => key })
}));

import { TooltipProvider } from '@/ui/shadcn/tooltip';

import { UserDialogSearchHeader } from './UserDialogSearchHeader';

it('asks for a refetch when refresh is clicked', () => {
    const loadTab = vi.fn();
    render(
        <TooltipProvider>
            <UserDialogSearchHeader
                searchKey="groups"
                tab="groups"
                rows={[]}
                filteredRows={[]}
                remoteStatus={{}}
                loadTab={loadTab}
                search={{ groups: '' }}
                setSearch={vi.fn()}
            />
        </TooltipProvider>
    );

    fireEvent.click(
        screen.getByRole('button', { name: 'common.actions.refresh' })
    );

    expect(loadTab).toHaveBeenCalledExactlyOnceWith('groups', {
        force: true,
        refetch: true
    });
});
