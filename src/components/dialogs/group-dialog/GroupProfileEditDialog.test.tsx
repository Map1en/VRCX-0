// @vitest-environment jsdom

import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { GroupProfileRecord } from '@/domain/entities/group';

const config = vi.hoisted(() => ({
    snapshot: null as Record<string, unknown> | null
}));

vi.mock('@/state/vrchatConfigStore', () => ({
    useVrchatConfigStore: <T,>(
        selector: (state: { snapshot: Record<string, unknown> | null }) => T
    ) => selector({ snapshot: config.snapshot })
}));

import { GroupProfileEditDialog } from './GroupProfileEditDialog';

afterEach(() => {
    cleanup();
    config.snapshot = null;
});

async function waitForInitialFocus() {
    const name = screen.getByLabelText('dialog.group.info.name');
    await waitFor(() => expect(document.activeElement).toBe(name));
}

function createGroup(patch: Partial<GroupProfileRecord> = {}) {
    return {
        id: 'grp_test',
        name: 'Test Group',
        shortCode: 'TEST',
        discriminator: '1234',
        description: 'About us',
        joinState: 'open',
        languages: ['eng'],
        links: [],
        rules: 'Be kind',
        iconId: 'file_icon',
        bannerId: '',
        allowGroupJoinPrompt: true,
        ...patch
    } as GroupProfileRecord;
}

describe('GroupProfileEditDialog', () => {
    it('saves every group field with trimmed text and without blank links', async () => {
        const user = userEvent.setup();
        const onSave = vi.fn();
        render(
            <GroupProfileEditDialog
                open
                onOpenChange={vi.fn()}
                group={createGroup()}
                onSave={onSave}
            />
        );
        await waitForInitialFocus();

        const name = screen.getByLabelText('dialog.group.info.name');
        await user.clear(name);
        await user.type(name, '  Renamed Group  ');
        await user.type(
            screen.getByPlaceholderText('https://example.com/1'),
            ' https://example.test '
        );
        await user.click(
            screen.getByRole('button', {
                name: 'dialog.group.edit.add_link'
            })
        );
        await user.click(
            screen.getByRole('button', { name: 'common.actions.save' })
        );

        expect(onSave).toHaveBeenCalledWith({
            name: 'Renamed Group',
            shortCode: 'TEST',
            description: 'About us',
            joinState: 'open',
            languages: ['eng'],
            rules: 'Be kind',
            links: ['https://example.test'],
            iconId: 'file_icon',
            bannerId: null,
            allowGroupJoinPrompt: true
        });
    });

    it('does not save a short code outside 3-6 letters or digits', async () => {
        const user = userEvent.setup();
        const onSave = vi.fn();
        render(
            <GroupProfileEditDialog
                open
                onOpenChange={vi.fn()}
                group={createGroup()}
                onSave={onSave}
            />
        );
        await waitForInitialFocus();

        const shortCode = screen.getByLabelText('dialog.group.edit.short_code');
        await user.clear(shortCode);
        await user.type(shortCode, 'ab');
        const save = screen.getByRole('button', {
            name: 'common.actions.save'
        });

        expect((shortCode as HTMLInputElement).value).toBe('AB');
        expect(save.hasAttribute('disabled')).toBe(true);
    });

    it('only lets open groups prompt instance visitors to join', () => {
        const joinPromptDisabled = () =>
            screen
                .getByRole('checkbox', {
                    name: 'dialog.group.edit.allow_join_prompt'
                })
                .getAttribute('aria-disabled');

        render(
            <GroupProfileEditDialog
                open
                onOpenChange={vi.fn()}
                group={createGroup({ joinState: 'open' })}
                onSave={vi.fn()}
            />
        );
        expect(joinPromptDisabled()).not.toBe('true');
        cleanup();

        render(
            <GroupProfileEditDialog
                open
                onOpenChange={vi.fn()}
                group={createGroup({ joinState: 'request' })}
                onSave={vi.fn()}
            />
        );
        expect(joinPromptDisabled()).toBe('true');
    });

    it('caps group languages and links with the VRChat group config', async () => {
        const languages = [
            'eng',
            'jpn',
            'kor',
            'zho',
            'fra',
            'deu',
            'spa',
            'ita',
            'por'
        ];
        const links = ['https://a.test', 'https://b.test', 'https://c.test'];
        config.snapshot = {
            constants: { GROUPS: { MAX_LANGUAGES: 10, MAX_LINKS: 4 } }
        };
        const user = userEvent.setup();
        const onSave = vi.fn();
        render(
            <GroupProfileEditDialog
                open
                onOpenChange={vi.fn()}
                group={createGroup({ languages, links })}
                onSave={onSave}
            />
        );
        await waitForInitialFocus();

        expect(screen.getByText('9/10')).toBeTruthy();
        expect(screen.getByText('3/4')).toBeTruthy();
        expect(
            screen
                .getByLabelText('dialog.user.action.select_language')
                .hasAttribute('disabled')
        ).toBe(false);
        expect(
            screen.getByRole('button', { name: 'dialog.group.edit.add_link' })
        ).toBeTruthy();

        await user.click(
            screen.getByRole('button', { name: 'common.actions.save' })
        );
        expect(onSave).toHaveBeenCalledWith(
            expect.objectContaining({ languages, links })
        );
    });

    it('falls back to three group languages and links without a config', async () => {
        render(
            <GroupProfileEditDialog
                open
                onOpenChange={vi.fn()}
                group={createGroup({
                    languages: ['eng', 'jpn', 'kor'],
                    links: [
                        'https://a.test',
                        'https://b.test',
                        'https://c.test'
                    ]
                })}
                onSave={vi.fn()}
            />
        );
        await waitForInitialFocus();

        expect(screen.getAllByText('3/3')).toHaveLength(2);
        expect(
            screen
                .getByLabelText('dialog.user.action.select_language')
                .hasAttribute('disabled')
        ).toBe(true);
        expect(
            screen.queryByRole('button', { name: 'dialog.group.edit.add_link' })
        ).toBeNull();
    });
});
