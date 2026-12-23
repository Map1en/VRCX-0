// @vitest-environment jsdom

import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';

import { Command, CommandList } from '@/ui/shadcn/command';

import type { QuickSearchResult } from './quickSearch';
import { ResultGroup } from './QuickSearchResults';

vi.stubGlobal(
    'ResizeObserver',
    class {
        observe() {}
        unobserve() {}
        disconnect() {}
    }
);
Object.defineProperty(HTMLElement.prototype, 'scrollIntoView', {
    configurable: true,
    value: vi.fn()
});

afterEach(cleanup);

function renderNameMatch(source: string) {
    const item: QuickSearchResult = {
        id: 'usr_alice',
        type: 'friend',
        source,
        name: 'Alice',
        memo: 'fixed my mic',
        note: 'sells prints',
        matchedField: 'name'
    };
    render(
        <Command shouldFilter={false}>
            <CommandList>
                <ResultGroup title="Group" items={[item]} onSelect={vi.fn()} />
            </CommandList>
        </Command>
    );
}

it('shows the notes of a noted player even when the name matched', () => {
    renderNameMatch('notes');

    expect(screen.getByText(/fixed my mic/)).toBeTruthy();
    expect(screen.getByText(/sells prints/)).toBeTruthy();
});

it('keeps notes hidden on a friend found by name', () => {
    renderNameMatch('friends');

    expect(screen.getByText('Alice')).toBeTruthy();
    expect(screen.queryByText(/fixed my mic/)).toBeNull();
});
