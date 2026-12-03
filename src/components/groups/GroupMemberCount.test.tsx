// @vitest-environment jsdom

import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', async (importOriginal) => ({
    ...(await importOriginal<typeof import('react-i18next')>()),
    useTranslation: () => ({
        t: (_key: string, options?: { count?: number }) =>
            `${options?.count} members`
    })
}));

import { GroupMemberCount } from './GroupMemberCount';

describe('GroupMemberCount', () => {
    afterEach(() => cleanup());

    it('shows the bare number and keeps the full wording for hover and screen readers', () => {
        const { container } = render(<GroupMemberCount count={1946} />);

        expect(screen.getByText('1946')).toBeTruthy();
        expect(screen.getByText('1946 members').className).toContain('sr-only');
        expect(container.firstElementChild?.getAttribute('title')).toBe(
            '1946 members'
        );
    });
});
