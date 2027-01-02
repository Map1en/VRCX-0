// @vitest-environment jsdom

import {
    act,
    cleanup,
    fireEvent,
    render,
    screen,
    within
} from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { InventoryItemRecord } from '@/repositories/vrchatMediaRepository';

import {
    UserDialogHeaderSection,
    type UserHeaderCommands,
    type UserHeaderModel
} from './UserDialogHeaderSection';

let notifyResize: (() => void) | null = null;

class ResizeObserverMock {
    constructor(callback: ResizeObserverCallback) {
        notifyResize = () => callback([], this as unknown as ResizeObserver);
    }

    observe() {}
    unobserve() {}
    disconnect() {}
}

vi.stubGlobal('ResizeObserver', ResizeObserverMock);

afterEach(cleanup);

const nameplateEffect: InventoryItemRecord = {
    id: 'invt_nameplate',
    metadata: {
        assets: [
            {
                type: 'base',
                url: 'https://example.test/nameplate.webp'
            }
        ]
    }
};

const iconFrame: InventoryItemRecord = {
    id: 'invt_frame',
    metadata: {
        assets: [
            {
                type: 'base',
                url: 'https://example.test/frame.webp'
            }
        ]
    }
};

const profileEffect: InventoryItemRecord = {
    id: 'invt_profile',
    metadata: {
        assets: [
            {
                type: 'base',
                url: 'https://example.test/profile-effect.webp'
            }
        ]
    }
};

function createHeaderModel(effect?: InventoryItemRecord): UserHeaderModel {
    return {
        actionStatus: 'idle',
        appearanceVisibility: {
            profileBackground: true,
            avatarFrame: true,
            profileEffect: true,
            nameplateEffect: true
        },
        bioLinks: [],
        avatarOverrideState: {
            hideAvatar: false,
            showAvatar: false
        },
        bannerColor: '',
        bannerFallbackUrl: '',
        canInviteFromCurrentLocation: false,
        currentAvatarTarget: '',
        currentUserAccountStanding: '',
        currentUserBoopingEnabled: false,
        detail: '',
        extendedModerationState: {
            interactOff: false,
            muteChat: false
        },
        fallbackAvatarTarget: '',
        friendRequestState: {
            incoming: false,
            outgoing: false
        },
        imageUrl: '',
        isCurrentUser: true,
        isFriend: false,
        loadStatus: 'ready',
        moderationState: {
            block: false,
            mute: false
        },
        platform: {
            icon: null,
            label: 'PC'
        },
        PlatformIcon: null,
        previousDisplayNames: [],
        profile: {
            displayName: 'Map1en_',
            id: 'usr_test'
        },
        profileAppearance: effect ? { nameplateEffect: effect } : {},
        profileIconUrl: '',
        profileLanguages: [],
        profileTitle: 'Map1en_',
        recentDialogShortcut: () => null,
        statusDotClassName: '',
        statusStateText: '',
        username: '',
        userUrl: ''
    };
}

function createHeaderCommands(): UserHeaderCommands {
    const noop = () => undefined;

    return {
        onAvatarOverride: noop,
        onBoop: noop,
        onCopyDisplayName: noop,
        onCopyUserId: noop,
        onCopyUserUrl: noop,
        onCopyLink: noop,
        onOpenLink: noop,
        onEditMemo: noop,
        onEditSelfProfile: noop,
        onEditSelfStatus: noop,
        onExtendedModeration: noop,
        onFriendRequest: noop,
        onGroupModeration: noop,
        onImageClick: noop,
        onInvite: noop,
        onInviteMessage: noop,
        onInviteRequest: noop,
        onInviteRequestMessage: noop,
        onInviteToGroup: noop,
        onModeration: noop,
        onOpenDiscordProfile: noop,
        onOpenFallbackAvatar: noop,
        onOpenImagePreview: noop,
        onOpenUserIcon: noop,
        onOpenUserUrl: noop,
        onRefresh: noop,
        onReportUser: noop,
        onShowVrchatAccount: noop,
        onShowAvatarAuthor: noop,
        onShowInstanceHistory: noop,
        onToggleBadgeShowcased: noop,
        onToggleBadgeVisibility: noop,
        onToggleSelfAgeVerification: noop,
        onToggleSelfAvatarCopying: noop,
        onToggleSelfBooping: noop,
        onToggleSelfDiscordConnections: noop,
        onToggleSelfSharedConnections: noop,
        onUnfriend: noop
    };
}

describe('UserDialogHeaderSection nameplate', () => {
    it('copies the current display name from the title', () => {
        const headerCommands = createHeaderCommands();
        headerCommands.onCopyDisplayName = vi.fn();

        render(
            <UserDialogHeaderSection
                headerModel={createHeaderModel()}
                headerCommands={headerCommands}
            />
        );

        const displayNameButton = screen.getByText('Map1en_').closest('button');
        expect(displayNameButton).not.toBeNull();
        fireEvent.click(displayNameButton as HTMLButtonElement);

        expect(headerCommands.onCopyDisplayName).toHaveBeenCalledOnce();
        expect(headerCommands.onCopyDisplayName).toHaveBeenCalledWith(
            'Map1en_'
        );
    });

    it('shrinks a long display name to the available width', () => {
        const headerModel = createHeaderModel();
        headerModel.profile.displayName = 'A very long display name';
        headerModel.profileTitle = 'A very long display name';

        render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={createHeaderCommands()}
            />
        );

        const displayName = screen.getByText('A very long display name');
        Object.defineProperty(displayName, 'clientWidth', {
            configurable: true,
            value: 150
        });
        Object.defineProperty(displayName, 'scrollWidth', {
            configurable: true,
            value: 180
        });

        act(() => notifyResize?.());

        expect(displayName.style.fontSize).toBe('15px');
    });
});

describe('UserDialogHeaderSection facts', () => {
    it('lists bio links as rail rows', () => {
        const headerModel = createHeaderModel();
        headerModel.bioLinks = ['https://x.com/example'];

        render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={createHeaderCommands()}
            />
        );

        expect(screen.getByText('x.com')).toBeTruthy();
    });

    it('lists the account creation date with the identity facts', () => {
        const headerModel = createHeaderModel();
        headerModel.profile.date_joined = '2022-04-30';

        render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={createHeaderCommands()}
            />
        );

        expect(screen.getByText('dialog.user.info.date_joined')).toBeTruthy();
    });
});

describe('UserDialogHeaderSection age verification', () => {
    it.each([
        ['18+', true],
        ['verified', false]
    ])(
        'shows the 18+ label only for adult verification (%s)',
        (ageVerificationStatus, showsAdultLabel) => {
            const headerModel = createHeaderModel();
            headerModel.profile.ageVerified = true;
            headerModel.profile.ageVerificationStatus = ageVerificationStatus;

            render(
                <UserDialogHeaderSection
                    headerModel={headerModel}
                    headerCommands={createHeaderCommands()}
                />
            );

            expect(Boolean(screen.queryByText('18+'))).toBe(showsAdultLabel);
        }
    );

    function ageVerificationToggle() {
        const label = screen.queryByText(
            'dialog.user.info.show_age_verification'
        );
        return label?.parentElement
            ? within(label.parentElement).getByRole('button')
            : null;
    }

    it.each([false, undefined])(
        'hides the own age verification toggle when ageVerified is %s',
        (ageVerified) => {
            const headerModel = createHeaderModel();
            headerModel.profile.ageVerified = ageVerified;
            headerModel.profile.ageVerificationStatus = '18+';

            render(
                <UserDialogHeaderSection
                    headerModel={headerModel}
                    headerCommands={createHeaderCommands()}
                />
            );

            expect(ageVerificationToggle()).toBeNull();
        }
    );

    it.each([
        ['18+', 'true'],
        ['hidden', 'false']
    ])(
        'shows the own age verification toggle for a verified user (%s)',
        (ageVerificationStatus, pressed) => {
            const headerModel = createHeaderModel();
            headerModel.profile.ageVerified = true;
            headerModel.profile.ageVerificationStatus = ageVerificationStatus;
            const headerCommands = createHeaderCommands();
            headerCommands.onToggleSelfAgeVerification = vi.fn();

            render(
                <UserDialogHeaderSection
                    headerModel={headerModel}
                    headerCommands={headerCommands}
                />
            );

            const toggle = ageVerificationToggle();
            expect(toggle?.getAttribute('aria-pressed')).toBe(pressed);
            fireEvent.click(toggle as HTMLButtonElement);
            expect(
                headerCommands.onToggleSelfAgeVerification
            ).toHaveBeenCalledOnce();
        }
    );
});

describe('UserDialogHeaderSection appearance visibility', () => {
    it('hides the profile background without changing the card structure', () => {
        const headerModel = createHeaderModel();
        headerModel.profile.backgroundType = 'gradient';
        headerModel.profile.backgroundGradientTop = '#ff0000';
        headerModel.profile.backgroundGradientBottom = '#0000ff';
        headerModel.appearanceVisibility.profileBackground = false;

        const { container } = render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={createHeaderCommands()}
            />
        );
        const card = container.querySelector<HTMLElement>('[data-slot="card"]');

        expect(card).not.toBeNull();
        expect(card?.style.backgroundImage).toBe('');
    });

    it.each([
        ['avatar frame', 'avatarFrame', false, true],
        ['nameplate effect', 'nameplateEffect', true, false]
    ] as const)(
        'hides only the %s when its visibility is off',
        (_label, hiddenSlot, frameVisible, nameplateVisible) => {
            const headerModel = createHeaderModel(nameplateEffect);
            headerModel.profileAppearance.iconFrame = iconFrame;
            headerModel.profileIconUrl = 'https://example.test/icon.webp';
            headerModel.appearanceVisibility[hiddenSlot] = false;

            const { container } = render(
                <UserDialogHeaderSection
                    headerModel={headerModel}
                    headerCommands={createHeaderCommands()}
                />
            );

            expect(
                container.querySelector(
                    'img[src="https://example.test/frame.webp"]'
                ) !== null
            ).toBe(frameVisible);
            expect(
                container.querySelector(
                    'img[src="https://example.test/nameplate.webp"]'
                ) !== null
            ).toBe(nameplateVisible);
        }
    );

    it('hides the profile effect without hiding the nameplate effect', () => {
        const headerModel = createHeaderModel(nameplateEffect);
        headerModel.profileAppearance.profileEffect = profileEffect;
        headerModel.appearanceVisibility.profileEffect = false;

        const { container } = render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={createHeaderCommands()}
            />
        );

        expect(
            container.querySelector(
                'img[src="https://example.test/profile-effect.webp"]'
            )
        ).toBeNull();
        expect(
            container.querySelector(
                'img[src="https://example.test/nameplate.webp"]'
            )
        ).not.toBeNull();
    });
});

describe('UserDialogHeaderSection status', () => {
    it('shows the status only for friends and yourself', () => {
        const renderStatus = (relationship: {
            isCurrentUser: boolean;
            isFriend: boolean;
        }) => {
            const { unmount } = render(
                <UserDialogHeaderSection
                    headerModel={{
                        ...createHeaderModel(),
                        ...relationship,
                        statusDotClassName: 'bg-[var(--status-offline)]',
                        statusStateText: 'offline'
                    }}
                    headerCommands={createHeaderCommands()}
                />
            );
            const shown = screen.queryByRole('img', { name: 'offline' });
            unmount();
            return shown !== null;
        };

        expect(renderStatus({ isCurrentUser: true, isFriend: false })).toBe(
            true
        );
        expect(renderStatus({ isCurrentUser: false, isFriend: true })).toBe(
            true
        );
        expect(renderStatus({ isCurrentUser: false, isFriend: false })).toBe(
            false
        );
    });
});

describe('UserDialogHeaderSection friend number', () => {
    it('shows the stored friend number for a current friend', () => {
        const headerModel = createHeaderModel();
        headerModel.friendNumber = 42;
        headerModel.isCurrentUser = false;
        headerModel.isFriend = true;

        render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={createHeaderCommands()}
            />
        );

        expect(screen.getByText('#42')).toBeTruthy();
    });

    it('hides the stored friend number for a former friend', () => {
        const headerModel = createHeaderModel();
        headerModel.friendNumber = 42;
        headerModel.isCurrentUser = false;
        headerModel.isFriend = false;

        render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={createHeaderCommands()}
            />
        );

        expect(screen.queryByText('#42')).toBeNull();
    });
});

describe('UserDialogHeaderSection friend actions', () => {
    it('opens instance history before its rows have been loaded', async () => {
        const headerModel = createHeaderModel();
        headerModel.isCurrentUser = false;
        const headerCommands = createHeaderCommands();
        headerCommands.onShowInstanceHistory = vi.fn();

        render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={headerCommands}
            />
        );

        fireEvent.click(
            screen.getByRole('button', { name: 'common.actions.more_actions' })
        );

        const label = await screen.findByText(
            'dialog.user.actions.show_previous_instances'
        );
        fireEvent.click(label);

        expect(headerCommands.onShowInstanceHistory).toHaveBeenCalledOnce();
    });

    it('offers cancellation for an outgoing friend request', async () => {
        const headerModel = createHeaderModel();
        headerModel.isCurrentUser = false;
        headerModel.friendRequestState.outgoing = true;

        render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={createHeaderCommands()}
            />
        );

        fireEvent.click(
            screen.getByRole('button', { name: 'common.actions.more_actions' })
        );

        expect(
            await screen.findByText('dialog.user.actions.cancel_friend_request')
        ).toBeTruthy();
        expect(
            screen.queryByText('dialog.user.actions.send_friend_request')
        ).toBeNull();
    });

    it('marks unfriend as destructive', async () => {
        const headerModel = createHeaderModel();
        headerModel.isCurrentUser = false;
        headerModel.isFriend = true;

        render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={createHeaderCommands()}
            />
        );

        fireEvent.click(
            screen.getByRole('button', { name: 'common.actions.more_actions' })
        );

        const label = await screen.findByText('dialog.user.actions.unfriend');
        expect(
            label
                .closest('[data-slot="dropdown-menu-item"]')
                ?.getAttribute('data-variant')
        ).toBe('destructive');
    });
});

describe('UserDialogHeaderSection incoming friend request', () => {
    it('accepts and declines from the header banner', () => {
        const headerModel = createHeaderModel();
        headerModel.isCurrentUser = false;
        headerModel.friendRequestState.incoming = true;
        const headerCommands = createHeaderCommands();
        headerCommands.onFriendRequest = vi.fn();

        render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={headerCommands}
            />
        );

        const banner = screen.getByRole('group', {
            name: 'dialog.user.friend_request.incoming_banner'
        });
        fireEvent.click(
            within(banner).getByRole('button', {
                name: 'common.actions.accept'
            })
        );
        fireEvent.click(
            within(banner).getByRole('button', {
                name: 'common.actions.decline'
            })
        );

        expect(headerCommands.onFriendRequest).toHaveBeenNthCalledWith(
            1,
            'accept'
        );
        expect(headerCommands.onFriendRequest).toHaveBeenNthCalledWith(
            2,
            'decline'
        );
    });

    it('disables the banner actions while another action runs', () => {
        const headerModel = createHeaderModel();
        headerModel.isCurrentUser = false;
        headerModel.friendRequestState.incoming = true;
        headerModel.actionStatus = 'friend-request:accept';

        render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={createHeaderCommands()}
            />
        );

        const banner = screen.getByRole('group', {
            name: 'dialog.user.friend_request.incoming_banner'
        });
        expect(
            within(banner)
                .getByRole('button', { name: 'common.actions.accept' })
                .hasAttribute('disabled')
        ).toBe(true);
    });
});

describe('UserDialogHeaderSection relationship', () => {
    it('labels moderation states with text next to the header', () => {
        const headerModel = createHeaderModel();
        headerModel.isCurrentUser = false;
        headerModel.isFriend = true;
        headerModel.moderationState.mute = true;
        headerModel.extendedModerationState.muteChat = true;

        render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={createHeaderCommands()}
            />
        );

        expect(
            screen.getByText('dialog.user.relationship.friend')
        ).toBeTruthy();
        expect(screen.getByText('dialog.user.label.muted')).toBeTruthy();
        expect(
            screen.getByText('dialog.user.relationship.chatbox_muted')
        ).toBeTruthy();
    });
});

describe('UserDialogHeaderSection account standing', () => {
    function actionMenuIndicator() {
        return screen
            .getByRole('button', { name: 'common.actions.more_actions' })
            .querySelector('span.bg-primary');
    }

    it('opens account standing from the own action menu', async () => {
        const headerCommands = createHeaderCommands();
        headerCommands.onShowVrchatAccount = vi.fn();

        render(
            <UserDialogHeaderSection
                headerModel={createHeaderModel()}
                headerCommands={headerCommands}
            />
        );

        fireEvent.click(
            screen.getByRole('button', { name: 'common.actions.more_actions' })
        );
        fireEvent.click(
            await screen.findByText('dialog.user.actions.vrchat_account')
        );

        expect(headerCommands.onShowVrchatAccount).toHaveBeenCalledOnce();
    });

    it('marks the action menu only when the own standing is not good', () => {
        const headerModel = createHeaderModel();
        headerModel.currentUserAccountStanding = 'good';
        const { rerender } = render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={createHeaderCommands()}
            />
        );
        expect(actionMenuIndicator()).toBeNull();

        rerender(
            <UserDialogHeaderSection
                headerModel={{
                    ...headerModel,
                    currentUserAccountStanding: 'restricted'
                }}
                headerCommands={createHeaderCommands()}
            />
        );
        expect(actionMenuIndicator()).not.toBeNull();

        rerender(
            <UserDialogHeaderSection
                headerModel={{
                    ...headerModel,
                    currentUserAccountStanding: 'restricted',
                    isCurrentUser: false
                }}
                headerCommands={createHeaderCommands()}
            />
        );
        expect(actionMenuIndicator()).toBeNull();
    });
});

describe('UserDialogHeaderSection creator badge', () => {
    it('shows the economy creator fact when the profile provides it', () => {
        const headerModel = createHeaderModel();
        headerModel.profile.isEconomyCreator = true;

        render(
            <UserDialogHeaderSection
                headerModel={headerModel}
                headerCommands={createHeaderCommands()}
            />
        );

        expect(
            screen.getByText('dialog.user.label.economy_creator')
        ).toBeTruthy();
    });

    it('hides the economy creator fact when the profile omits it', () => {
        render(
            <UserDialogHeaderSection
                headerModel={createHeaderModel()}
                headerCommands={createHeaderCommands()}
            />
        );

        expect(
            screen.queryByText('dialog.user.label.economy_creator')
        ).toBeNull();
    });
});
