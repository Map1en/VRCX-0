// @vitest-environment jsdom

import { cleanup, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { ComponentProps } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type {
    CommunityThemeInstallMetadata,
    CommunityThemeManifest
} from '@/domain/themes/types';

vi.mock('@/services/entityMediaService', () => ({
    openExternalLink: vi.fn()
}));

import { CommunityThemesSection } from './CommunityThemesSection';

afterEach(cleanup);

function manifest(
    id: string,
    name: string,
    author: string,
    overrides: Partial<CommunityThemeManifest> = {}
): CommunityThemeManifest {
    return {
        id,
        name,
        version: '1.0.0',
        author: { name: author, github: author },
        description: '',
        tags: [],
        testedWith: '',
        remoteAssets: false,
        darkMode: true,
        accentMode: false,
        modeSwitch: false,
        previewUrl: '',
        readmeUrl: '',
        ...overrides
    };
}

function installed(
    themeId: string,
    themeName: string,
    overrides: Partial<CommunityThemeInstallMetadata> = {}
): CommunityThemeInstallMetadata {
    return {
        themeId,
        themeName,
        version: '1.0.0',
        sourceUrl: '',
        sha256: '',
        installedAt: '',
        updatedAt: '',
        darkMode: true,
        accentMode: false,
        modeSwitch: false,
        ...overrides
    };
}

type SectionProps = ComponentProps<typeof CommunityThemesSection>;

function renderSection(overrides: Partial<SectionProps> = {}) {
    const props: SectionProps = {
        error: '',
        catalog: [],
        installedThemeById: new Map(),
        enabled: false,
        installedTheme: null,
        themeStatsById: {},
        loading: false,
        enableTheme: vi.fn<SectionProps['enableTheme']>(),
        installTheme: vi.fn<SectionProps['installTheme']>(),
        updateTheme: vi.fn<SectionProps['updateTheme']>(),
        updateAllThemes: vi.fn<SectionProps['updateAllThemes']>(),
        refreshCatalog: vi.fn<SectionProps['refreshCatalog']>(),
        updateByThemeId: new Map(),
        installedThemes: [],
        disableTheme: vi.fn<SectionProps['disableTheme']>(),
        deleteTheme: vi.fn<SectionProps['deleteTheme']>(),
        themeModeSwitchable: false,
        themeMode: 'dark',
        updateThemeMode: vi.fn<SectionProps['updateThemeMode']>(),
        ...overrides
    };
    render(<CommunityThemesSection {...props} />);
    return props;
}

describe('CommunityThemesSection', () => {
    it('puts the update and light or dark switch of the active theme in the current theme bar', async () => {
        const user = userEvent.setup();
        const active = installed('cobalt', 'Cobalt Prism', {
            modeSwitch: true
        });
        const props = renderSection({
            catalog: [
                manifest('cobalt', 'Cobalt Prism', 'Mei', {
                    version: '1.1.0',
                    modeSwitch: true
                })
            ],
            installedThemeById: new Map([['cobalt', active]]),
            installedThemes: [active],
            installedTheme: active,
            enabled: true,
            themeModeSwitchable: true,
            updateByThemeId: new Map([
                [
                    'cobalt',
                    {
                        themeId: 'cobalt',
                        installedVersion: '1.0.0',
                        latestVersion: '1.1.0'
                    }
                ]
            ])
        });

        expect(screen.getByText('v1.0.0 → 1.1.0')).toBeTruthy();

        await user.click(
            screen.getByLabelText(
                'view.settings.appearance.appearance.theme_mode_light'
            )
        );
        expect(props.updateThemeMode).toHaveBeenCalledWith('light');

        await user.click(
            screen.getAllByRole('button', {
                name: 'view.community_themes.action.update'
            })[0]
        );

        expect(props.updateTheme).toHaveBeenCalledWith('cobalt');
    });

    it('hides the light or dark switch when the active theme does not declare modeSwitch', () => {
        const active = installed('aurora', 'Aurora');
        renderSection({
            catalog: [manifest('aurora', 'Aurora', 'PuddingKC')],
            installedThemeById: new Map([['aurora', active]]),
            installedThemes: [active],
            installedTheme: active,
            enabled: true,
            themeModeSwitchable: true
        });

        expect(
            screen.queryByLabelText(
                'view.settings.appearance.appearance.theme_mode_light'
            )
        ).toBeNull();
    });

    it('filters the list to themes with updates and by search text', async () => {
        const user = userEvent.setup();
        const aurora = installed('aurora', 'Aurora');
        renderSection({
            catalog: [
                manifest('aurora', 'Aurora', 'PuddingKC', {
                    version: '1.1.0'
                }),
                manifest('nord', 'Nord Light', 'PuddingKC'),
                manifest('vscode', 'VS Code Dark', 'FuLuTang')
            ],
            installedThemeById: new Map([['aurora', aurora]]),
            installedThemes: [aurora],
            updateByThemeId: new Map([
                [
                    'aurora',
                    {
                        themeId: 'aurora',
                        installedVersion: '1.0.0',
                        latestVersion: '1.1.0'
                    }
                ]
            ])
        });

        await user.click(
            screen.getByRole('tab', {
                name: /view\.community_themes\.tabs\.updates/
            })
        );
        expect(screen.getByText('Aurora')).toBeTruthy();
        expect(screen.queryByText('Nord Light')).toBeNull();

        await user.click(
            screen.getByRole('tab', {
                name: /view\.community_themes\.tabs\.all/
            })
        );
        await user.type(
            screen.getByPlaceholderText(
                'view.community_themes.search_placeholder'
            ),
            'fulu'
        );
        expect(screen.getByText('VS Code Dark')).toBeTruthy();
        expect(screen.queryByText('Aurora')).toBeNull();
    });

    it('opens the theme details from a card and installs from there', async () => {
        const user = userEvent.setup();
        const nord = manifest('nord', 'Nord Light', 'PuddingKC', {
            description: 'Clean light theme',
            testedWith: '2.3.0'
        });
        const props = renderSection({ catalog: [nord] });

        expect(
            screen.queryByRole('button', {
                name: 'view.community_themes.action.install'
            })
        ).toBeNull();

        await user.click(screen.getByRole('button', { name: /Nord Light/ }));

        const dialog = await screen.findByRole('dialog');
        expect(within(dialog).getByText('Clean light theme')).toBeTruthy();
        expect(within(dialog).getByText('2.3.0')).toBeTruthy();
        expect(
            within(dialog).getByRole('button', {
                name: 'view.community_themes.action.view_on_github'
            })
        ).toBeTruthy();

        await user.click(
            within(dialog).getByRole('button', {
                name: 'view.community_themes.action.install'
            })
        );

        expect(props.installTheme).toHaveBeenCalledWith(nord);
    });

    it('keeps listing an installed theme that left the catalog so it can still be enabled', async () => {
        const user = userEvent.setup();
        const legacy = installed('legacy', 'Legacy Theme');
        const props = renderSection({
            catalog: [manifest('nord', 'Nord Light', 'PuddingKC')],
            installedThemeById: new Map([['legacy', legacy]]),
            installedThemes: [legacy]
        });

        await user.click(screen.getByRole('button', { name: /Legacy Theme/ }));
        await user.click(
            within(await screen.findByRole('dialog')).getByRole('button', {
                name: 'view.community_themes.action.enable_theme'
            })
        );

        expect(props.enableTheme).toHaveBeenCalledWith('legacy');
    });

    it('marks light and dark support from the catalog version but keeps the switch off until that version is installed', async () => {
        const user = userEvent.setup();
        const active = installed('cobalt', 'Cobalt Prism');
        renderSection({
            catalog: [
                manifest('cobalt', 'Cobalt Prism', 'Mei', {
                    version: '1.1.0',
                    modeSwitch: true
                })
            ],
            installedThemeById: new Map([['cobalt', active]]),
            installedThemes: [active],
            installedTheme: active,
            enabled: true,
            themeModeSwitchable: true
        });

        expect(
            screen.queryByLabelText(
                'view.settings.appearance.appearance.theme_mode_light'
            )
        ).toBeNull();

        await user.click(
            screen.getAllByRole('button', { name: /Cobalt Prism/ }).at(-1)!
        );
        const dialog = await screen.findByRole('dialog');
        expect(
            within(dialog).getByText('view.community_themes.value.yes')
        ).toBeTruthy();
    });
});
