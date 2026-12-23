// @vitest-environment jsdom

import {
    cleanup,
    fireEvent,
    render,
    screen,
    waitFor
} from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { UserVrchatAccountDialog } from './UserVrchatAccountDialog';

const mocks = vi.hoisted(() => ({
    standingGet: vi.fn(),
    toastAdd: vi.fn(),
    updateCurrentUser: vi.fn()
}));

vi.mock('react-i18next', async (importOriginal) => {
    const t = (key: string, options?: { count?: number }) =>
        options?.count === undefined ? key : `${key}:${options.count}`;
    return {
        ...(await importOriginal<typeof import('react-i18next')>()),
        useTranslation: () => ({ t })
    };
});

vi.mock('@/platform/tauri/bindings', () => ({
    commands: {
        appVrchatCurrentUserAccountStandingGet: mocks.standingGet
    }
}));

vi.mock('@/repositories/vrchatRequest', () => ({
    unwrapVrchatResponse: (response: unknown) => ({ json: response })
}));

vi.mock('@/services/currentUserProfileService', () => ({
    default: { updateCurrentUser: mocks.updateCurrentUser }
}));

vi.mock('@/services/toastService', () => ({
    toast: { add: mocks.toastAdd }
}));

afterEach(cleanup);

beforeEach(() => {
    mocks.standingGet.mockReset();
    mocks.standingGet.mockResolvedValue({ standing: 'good' });
    mocks.toastAdd.mockReset();
    mocks.updateCurrentUser.mockReset();
});

function renderDialog(
    overrides: Partial<Parameters<typeof UserVrchatAccountDialog>[0]> = {}
) {
    return render(
        <UserVrchatAccountDialog
            open
            onOpenChange={vi.fn()}
            currentUserId="usr_self"
            contentFilters={['content_horror']}
            hideContentFilterSettings={false}
            {...overrides}
        />
    );
}

function openContentFilters() {
    fireEvent.click(
        screen.getByRole('tab', {
            name: 'dialog.user.vrchat_account.tabs.content_filters'
        })
    );
}

function filterSwitch(item: string) {
    return screen.getByRole('switch', {
        name: `dialog.user.vrchat_account.content_filters.items.${item}`
    });
}

describe('UserVrchatAccountDialog content filters', () => {
    it('sends the existing filters plus the newly enabled one', async () => {
        mocks.updateCurrentUser.mockResolvedValue({
            contentFilters: ['content_horror', 'content_gore']
        });
        renderDialog();
        openContentFilters();

        expect(filterSwitch('horror').getAttribute('aria-checked')).toBe(
            'true'
        );
        fireEvent.click(filterSwitch('gore'));

        expect(mocks.updateCurrentUser).toHaveBeenCalledWith({
            userId: 'usr_self',
            params: { contentFilters: ['content_horror', 'content_gore'] }
        });
        await waitFor(() =>
            expect(filterSwitch('gore').getAttribute('aria-checked')).toBe(
                'true'
            )
        );
    });

    it('removes only the disabled filter', () => {
        mocks.updateCurrentUser.mockResolvedValue({
            contentFilters: ['content_gore']
        });
        renderDialog({ contentFilters: ['content_horror', 'content_gore'] });
        openContentFilters();

        fireEvent.click(filterSwitch('horror'));

        expect(mocks.updateCurrentUser).toHaveBeenCalledWith({
            userId: 'usr_self',
            params: { contentFilters: ['content_gore'] }
        });
    });

    it('restores the previous state when the update fails', async () => {
        mocks.updateCurrentUser.mockRejectedValue(new Error('network'));
        renderDialog();
        openContentFilters();

        fireEvent.click(filterSwitch('gore'));

        await waitFor(() => expect(mocks.toastAdd).toHaveBeenCalledOnce());
        expect(mocks.toastAdd.mock.calls[0]?.[0]).toMatchObject({
            type: 'error'
        });
        expect(filterSwitch('gore').getAttribute('aria-checked')).toBe('false');
        expect(filterSwitch('horror').getAttribute('aria-checked')).toBe(
            'true'
        );
    });

    it('shows a notice instead of switches when VRChat hides the settings', () => {
        renderDialog({ hideContentFilterSettings: true });
        openContentFilters();

        expect(
            screen.getByText(
                'dialog.user.vrchat_account.content_filters.unavailable'
            )
        ).toBeTruthy();
        expect(screen.queryAllByRole('switch')).toHaveLength(0);
    });
});

describe('UserVrchatAccountDialog account standing', () => {
    it('opens on the account standing tab', async () => {
        mocks.standingGet.mockResolvedValue({
            standing: 'restricted',
            sanctions: [{}]
        });
        renderDialog();

        expect(await screen.findByText('restricted')).toBeTruthy();
        expect(screen.queryAllByRole('switch')).toHaveLength(0);
    });

    describe('sanctions', () => {
        const key = 'dialog.user.account_standing';
        const sanction = {
            created: '2026-09-27T14:05:22.088Z',
            expires: '2026-10-04T14:05:22.058Z',
            id: 'mod_1',
            isPermanent: false,
            reason: 'Broke a guideline',
            type: 'ban'
        };

        beforeEach(() => {
            vi.spyOn(Date, 'now').mockReturnValue(
                Date.parse('2026-12-22T20:16:00.000Z')
            );
        });

        afterEach(() => {
            vi.restoreAllMocks();
        });

        function renderSanctions(sanctions: unknown[]) {
            mocks.standingGet.mockResolvedValue({
                standing: 'caution',
                issueClearDays: 90,
                sanctions
            });
            renderDialog();
            return screen.findAllByRole('listitem');
        }

        it('shows the same day counts as VRChat for an expired restriction', async () => {
            const [card] = await renderSanctions([sanction]);

            expect(card?.textContent).toContain(`${key}.restriction:6`);
            expect(card?.textContent).toContain(`${key}.expired`);
            expect(card?.textContent).toContain('Broke a guideline');
            expect(card?.textContent).toContain(`${key}.removed_in_days:3`);
        });

        it('counts a restriction a moment short of one day as one day', async () => {
            const [card] = await renderSanctions([
                { ...sanction, expires: '2026-09-28T14:05:22.058Z' }
            ]);

            expect(card?.textContent).toContain(`${key}.restriction:1`);
        });

        it('shows when a running restriction ends', async () => {
            const [card] = await renderSanctions([
                {
                    ...sanction,
                    created: '2026-12-20T14:05:22.088Z',
                    expires: '2026-12-27T14:05:22.088Z'
                }
            ]);

            expect(card?.textContent).toContain(`${key}.expires_at`);
            expect(card?.textContent).toContain(`${key}.restriction:7`);
            expect(card?.textContent).toContain(`${key}.removed_in_days:87`);
        });

        it('gives a permanent restriction no removal countdown', async () => {
            const [card] = await renderSanctions([
                { ...sanction, expires: null, isPermanent: true }
            ]);

            expect(card?.textContent).toContain(`${key}.permanent_restriction`);
            expect(card?.textContent).not.toContain(`${key}.removed_in_days`);
        });

        it('falls back to the raw type when the data is not recognized', async () => {
            const [card] = await renderSanctions([
                { type: 'warn', created: 'soon' }
            ]);

            expect(card?.textContent).toBe('warn');
        });
    });
});
