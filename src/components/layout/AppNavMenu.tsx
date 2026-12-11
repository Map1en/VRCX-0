import {
    PanelLeftIcon,
    PanelLeftOpenIcon,
    PinIcon,
    PinOffIcon,
    SettingsIcon
} from 'lucide-react';
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocation, useNavigate } from 'react-router';

import {
    ShortcutHintPanel,
    type ShortcutHintItem
} from '@/components/keyboard/ShortcutHintPanel';
import type { Dashboard } from '@/repositories/dashboardRepository';
import {
    createDashboard,
    deleteDashboard,
    ensureDashboardsLoaded
} from '@/services/dashboardService';
import { startInventoryBundleWatch } from '@/services/inventoryBundleService';
import { markAllNotificationsSeenWithFeedback } from '@/services/notificationMarkAllSeenService';
import { setNavbarCollapsedPreference } from '@/services/preferencesService';
import { removeShellMenuNotify } from '@/services/shellNotificationDotService';
import { toast } from '@/services/toastService';
import { triggerToolByKey } from '@/services/toolActionService';
import { refreshVrcNotificationsForCurrentUser } from '@/services/vrcNotificationService';
import { DASHBOARD_NAV_KEY_PREFIX } from '@/shared/constants/dashboard';
import { useDashboardStore } from '@/state/dashboardStore';
import {
    hasUnseenInventoryBundles,
    useInventoryBundleStore
} from '@/state/inventoryBundleStore';
import { useModalStore } from '@/state/modalStore';
import { usePreferencesStore } from '@/state/preferencesStore';
import { useRuntimeStore } from '@/state/runtimeStore';
import { useSessionStore, type SessionPhase } from '@/state/sessionStore';
import { useShellStore } from '@/state/shellStore';
import { useVrcNotificationStore } from '@/state/vrcNotificationStore';

import { NavIcon } from './app-nav-menu/AppNavMenuIcons';
import type { NavMenuActionHandlers } from './app-nav-menu/types';
import {
    isDashboardEntry,
    isEntryActive,
    isToolEntry,
    labelForEntry,
    removeNavKeyFromLayout
} from './AppNavMenuParts';
import {
    AppNavCreateDashboardHeader,
    AppNavFooter,
    AppNavMenuContent,
    navToggleLabelKey
} from './AppNavMenuSections';
import type { CustomNavLayout } from './custom-nav-dialog/customNavLayout';
import { CustomNavDialog } from './CustomNavDialog';
import {
    getPathForNavEntry,
    getNavShortcutEntries,
    loadNavMenuModel,
    NAV_CUSTOMIZE_REQUESTED_EVENT,
    NAV_LAYOUT_UPDATED_EVENT,
    NAV_SHORTCUT_REQUESTED_EVENT,
    routePathByName,
    saveNavMenuModel,
    type NavDefinition,
    type NavLayoutEntry,
    type NavMenuItem,
    type NavMenuModel
} from './navMenuModel';

type Navigation = ReturnType<typeof useNavigate>;
type RouteLocation = ReturnType<typeof useLocation>;
type SaveAndApplyNavLayout = (
    layout: CustomNavLayout,
    hiddenKeys: string[]
) => Promise<NavMenuModel>;

function resolveActiveIndex(menuItems: NavMenuItem[], pathname: string) {
    for (const item of menuItems) {
        if (item.children?.length) {
            const activeChild = item.children.find((entry) =>
                isEntryActive(entry, pathname)
            );
            if (activeChild) {
                return activeChild.index;
            }
            continue;
        }
        if (isEntryActive(item, pathname)) {
            return item.index;
        }
    }
    return '';
}

function useAppNavModel({
    dashboards,
    notificationLayout,
    preferencesHydrated
}: {
    dashboards: Dashboard[];
    notificationLayout: string;
    preferencesHydrated: boolean;
}) {
    const { t } = useTranslation();
    const [menuItems, setMenuItems] = useState<NavMenuItem[]>([]);
    const [navLayout, setNavLayout] = useState<NavLayoutEntry[]>([]);
    const [navHiddenKeys, setNavHiddenKeys] = useState<string[]>([]);
    const [navDefinitions, setNavDefinitions] = useState<NavDefinition[]>([]);
    const [defaultNavLayout, setDefaultNavLayout] = useState<NavLayoutEntry[]>(
        []
    );

    function applyModel(model: NavMenuModel) {
        setNavLayout(model.layout);
        setNavHiddenKeys(model.hiddenKeys);
        setNavDefinitions(model.definitions);
        setDefaultNavLayout(model.defaultLayout);
        setMenuItems(model.menuItems);
    }

    useEffect(() => {
        if (!preferencesHydrated) {
            return undefined;
        }
        let active = true;
        async function loadModel() {
            const model = await loadNavMenuModel({
                dashboards: useDashboardStore.getState().dashboards,
                notificationLayout,
                t
            });
            if (!active || !model) {
                return;
            }
            applyModel(model);
        }

        loadModel().catch((error: unknown) => {
            console.warn('Failed to load navigation layout:', error);
            if (active) {
                setMenuItems([]);
            }
        });

        const handleNavLayoutUpdated = () => {
            loadModel().catch((error: unknown) => {
                console.warn('Failed to reload navigation layout:', error);
            });
        };
        window.addEventListener(
            NAV_LAYOUT_UPDATED_EVENT,
            handleNavLayoutUpdated
        );
        return () => {
            active = false;
            window.removeEventListener(
                NAV_LAYOUT_UPDATED_EVENT,
                handleNavLayoutUpdated
            );
        };
    }, [dashboards, notificationLayout, preferencesHydrated, t]);

    async function saveAndApplyNavLayout(
        nextLayout: CustomNavLayout,
        nextHiddenKeys: string[]
    ) {
        const model = await saveNavMenuModel({
            layout: nextLayout,
            hiddenKeys: nextHiddenKeys,
            dashboards: useDashboardStore.getState().dashboards,
            notificationLayout,
            t
        });
        applyModel(model);
        return model;
    }

    return {
        defaultNavLayout,
        menuItems,
        navDefinitions,
        navHiddenKeys,
        navLayout,
        saveAndApplyNavLayout
    };
}

function useAppNavNotifications({
    activeIndex,
    currentUserId,
    sessionPhase
}: {
    activeIndex: string;
    currentUserId: string | null;
    sessionPhase: SessionPhase;
}) {
    const { t } = useTranslation();
    const notifiedMenus = useShellStore((state) => state.notifiedMenus);
    const vrcUnseenNotificationCount = useVrcNotificationStore(
        (state) => state.unseenCount
    );
    const hasUnseenBundles = useInventoryBundleStore(hasUnseenInventoryBundles);
    const hasUnseenVrcNotifications = vrcUnseenNotificationCount > 0;
    const notifiedKeys = useMemo(() => {
        const keys = new Set(notifiedMenus);
        if (hasUnseenVrcNotifications) {
            keys.add('notification');
        }
        if (hasUnseenBundles) {
            keys.add('inventory');
        }
        return keys;
    }, [hasUnseenBundles, hasUnseenVrcNotifications, notifiedMenus]);

    useEffect(() => {
        if (sessionPhase !== 'ready' || !currentUserId) {
            return;
        }
        refreshVrcNotificationsForCurrentUser().catch(() => {});
    }, [currentUserId, sessionPhase]);

    useEffect(() => {
        if (sessionPhase !== 'ready' || !currentUserId) {
            return undefined;
        }
        return startInventoryBundleWatch(currentUserId);
    }, [currentUserId, sessionPhase]);

    useEffect(() => {
        if (!activeIndex) {
            return;
        }
        removeShellMenuNotify(activeIndex);
    }, [activeIndex]);

    async function markAllRead() {
        await markAllNotificationsSeenWithFeedback(
            t(
                'component.app_nav_menu.toast.failed_to_mark_notifications_as_seen'
            )
        );
        removeShellMenuNotify('notification');
    }

    return {
        hasNotifications: notifiedKeys.size > 0,
        markAllRead,
        notifiedKeys
    };
}

function useAppNavDashboardActions({
    location,
    navigate
}: {
    location: RouteLocation;
    navigate: Navigation;
}) {
    const { t } = useTranslation();
    const setEditingDashboardId = useDashboardStore(
        (state) => state.setEditingDashboardId
    );
    const confirm = useModalStore((state) => state.confirm);
    const [isCreatingDashboard, setIsCreatingDashboard] = useState(false);

    async function createDashboardFromNav() {
        setIsCreatingDashboard(true);
        try {
            const dashboard = await createDashboard(
                t('dashboard.default_name')
            );
            setEditingDashboardId(dashboard.id);
            navigate(`/dashboard/${dashboard.id}`);
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t(
                              'component.app_nav_menu.toast.failed_to_create_dashboard'
                          )
            });
        } finally {
            setIsCreatingDashboard(false);
        }
    }

    async function editDashboard(entry: NavMenuItem) {
        if (!isDashboardEntry(entry)) {
            return;
        }
        const dashboardId = String(entry.index || '').replace(
            DASHBOARD_NAV_KEY_PREFIX,
            ''
        );
        if (!dashboardId) {
            return;
        }
        setEditingDashboardId(dashboardId);
        if (location.pathname !== `/dashboard/${dashboardId}`) {
            navigate(`/dashboard/${dashboardId}`);
        }
    }

    async function deleteDashboardFromNav(entry: NavMenuItem) {
        if (!isDashboardEntry(entry)) {
            return;
        }
        const dashboardId = String(entry.index || '').replace(
            DASHBOARD_NAV_KEY_PREFIX,
            ''
        );
        if (!dashboardId) {
            return;
        }
        const result = await confirm({
            title: t('dashboard.confirmations.delete_title'),
            description: t('dashboard.confirmations.delete_description'),
            destructive: true
        });
        if (!result.ok) {
            return;
        }
        try {
            await deleteDashboard(dashboardId);
            if (location.pathname === `/dashboard/${dashboardId}`) {
                navigate('/feed', { replace: true });
            }
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t(
                              'component.app_nav_menu.toast.failed_to_delete_dashboard'
                          )
            });
        }
    }

    return {
        createDashboardFromNav,
        deleteDashboardFromNav,
        editDashboard,
        isCreatingDashboard,
        setEditingDashboardId
    };
}

function useAppNavToolActions({
    navHiddenKeys,
    navLayout,
    saveAndApplyNavLayout
}: {
    navHiddenKeys: string[];
    navLayout: NavLayoutEntry[];
    saveAndApplyNavLayout: SaveAndApplyNavLayout;
}) {
    const { t } = useTranslation();
    async function unpinToolEntry(entry: NavMenuItem) {
        if (!isToolEntry(entry)) {
            return;
        }
        try {
            const navKey = entry.index;
            await saveAndApplyNavLayout(
                removeNavKeyFromLayout(navLayout, navKey),
                navHiddenKeys
            );
            toast.add({
                type: 'success',
                title: t('nav_menu.custom_nav.unpinned')
            });
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t(
                              'component.app_nav_menu.toast.failed_to_unpin_tool_from_navigation'
                          )
            });
        }
    }

    return { unpinToolEntry };
}

type AppNavMenuActions = NavMenuActionHandlers & {
    onCreateDashboard: () => void | Promise<void>;
};

function useStableNavMenuActions(actions: AppNavMenuActions) {
    const latestActions = useRef(actions);
    useLayoutEffect(() => {
        latestActions.current = actions;
    });
    return useMemo<AppNavMenuActions>(
        () => ({
            onSelect: (entry) => latestActions.current.onSelect(entry),
            onMarkAllRead: () => latestActions.current.onMarkAllRead(),
            onCreateDashboard: () => latestActions.current.onCreateDashboard(),
            onEditDashboard: (entry) =>
                latestActions.current.onEditDashboard(entry),
            onDeleteDashboard: (entry) =>
                latestActions.current.onDeleteDashboard(entry),
            onUnpinTool: (entry) => latestActions.current.onUnpinTool(entry),
            onOpenCustomNav: () => latestActions.current.onOpenCustomNav()
        }),
        []
    );
}

function placeCollapsedShortcutHintPanel(panel: HTMLDivElement | null) {
    const sidebar = document.querySelector(
        '[data-slot="sidebar-container"][data-side="left"]'
    );
    if (!panel || !sidebar) {
        return;
    }
    panel.style.left = `${sidebar.getBoundingClientRect().right}px`;
}

export function AppNavMenu({ isCollapsed }: { isCollapsed: boolean }) {
    const navigate = useNavigate();
    const location = useLocation();
    const { t } = useTranslation();
    const sidebarOpen = useShellStore((state) => state.sidebarOpen);
    const shortcutHintsVisible = useShellStore(
        (state) => state.shortcutHintsVisible
    );
    const dashboards = useDashboardStore((state) => state.dashboards);
    const sessionPhase = useSessionStore((state) => state.sessionPhase);
    const currentUserId = useRuntimeStore((state) => state.auth.currentUserId);
    const preferencesHydrated = usePreferencesStore(
        (state) => state.preferencesHydrated
    );
    const notificationLayout = usePreferencesStore(
        (state) => state.notificationLayout
    );
    const [customNavDialogOpen, setCustomNavDialogOpen] = useState(false);
    const showNewDashboardButton = usePreferencesStore(
        (state) => state.showNewDashboardButton
    );
    const navPeekOnHover = usePreferencesStore((state) => state.navPeekOnHover);
    const {
        defaultNavLayout,
        menuItems,
        navDefinitions,
        navHiddenKeys,
        navLayout,
        saveAndApplyNavLayout
    } = useAppNavModel({
        dashboards,
        notificationLayout,
        preferencesHydrated
    });
    const navShortcutEntries = useMemo(
        () => getNavShortcutEntries(menuItems),
        [menuItems]
    );
    const shortcutPositionByIndex = useMemo(
        () =>
            new Map(
                navShortcutEntries.map(({ entry, position }) => [
                    entry.index,
                    position
                ])
            ),
        [navShortcutEntries]
    );
    const activeIndex = resolveActiveIndex(menuItems, location.pathname);
    const { hasNotifications, markAllRead, notifiedKeys } =
        useAppNavNotifications({
            activeIndex,
            currentUserId,
            sessionPhase
        });
    const {
        createDashboardFromNav,
        deleteDashboardFromNav,
        editDashboard,
        isCreatingDashboard,
        setEditingDashboardId
    } = useAppNavDashboardActions({ location, navigate });
    const { unpinToolEntry } = useAppNavToolActions({
        navHiddenKeys,
        navLayout,
        saveAndApplyNavLayout
    });

    useEffect(() => {
        ensureDashboardsLoaded().catch(() => {});
    }, []);

    useEffect(() => {
        const handleCustomizeRequested = () => {
            setCustomNavDialogOpen(true);
        };
        window.addEventListener(
            NAV_CUSTOMIZE_REQUESTED_EVENT,
            handleCustomizeRequested
        );
        return () => {
            window.removeEventListener(
                NAV_CUSTOMIZE_REQUESTED_EVENT,
                handleCustomizeRequested
            );
        };
    }, []);

    const shouldShowCreateDashboard = showNewDashboardButton;

    async function handleSelectEntry(entry: NavMenuItem) {
        if (entry.action?.type === 'tool') {
            await triggerToolByKey(entry.action.toolKey, { navigate, t });
            return;
        }
        const path = getPathForNavEntry(entry);
        if (path) {
            navigate(path);
        }
    }

    const menuActions = useStableNavMenuActions({
        onSelect: handleSelectEntry,
        onMarkAllRead: markAllRead,
        onCreateDashboard: createDashboardFromNav,
        onEditDashboard: editDashboard,
        onDeleteDashboard: deleteDashboardFromNav,
        onUnpinTool: unpinToolEntry,
        onOpenCustomNav: () => setCustomNavDialogOpen(true)
    });

    useEffect(() => {
        function handleNavShortcutRequested(event: Event) {
            if (
                !(event instanceof CustomEvent) ||
                typeof event.detail !== 'number'
            ) {
                return;
            }
            const entry = navShortcutEntries[event.detail - 1]?.entry;
            if (entry) {
                void menuActions.onSelect(entry);
            }
        }

        window.addEventListener(
            NAV_SHORTCUT_REQUESTED_EVENT,
            handleNavShortcutRequested
        );
        return () => {
            window.removeEventListener(
                NAV_SHORTCUT_REQUESTED_EVENT,
                handleNavShortcutRequested
            );
        };
    }, [menuActions, navShortcutEntries]);

    const collapsedNavShortcutItems: ShortcutHintItem[] =
        navShortcutEntries.map(({ entry, position }) => ({
            icon: <NavIcon entry={entry} />,
            id: `nav-${entry.index}`,
            keys: String(position),
            label: labelForEntry(entry, t)
        }));
    const collapsedNavUtilityItems: ShortcutHintItem[] = [
        {
            icon: <SettingsIcon />,
            id: 'nav-settings',
            keys: ',',
            label: t('nav_tooltip.settings')
        },
        {
            icon: navPeekOnHover ? (
                sidebarOpen ? (
                    <PinOffIcon />
                ) : (
                    <PinIcon />
                )
            ) : sidebarOpen ? (
                <PanelLeftIcon />
            ) : (
                <PanelLeftOpenIcon />
            ),
            id: 'nav-toggle',
            keys: 'B',
            label: t(navToggleLabelKey(sidebarOpen, navPeekOnHover))
        }
    ];

    async function handleCustomNavSave(
        nextLayout: CustomNavLayout,
        nextHiddenKeys: string[]
    ) {
        try {
            await saveAndApplyNavLayout(nextLayout, nextHiddenKeys);
            setCustomNavDialogOpen(false);
            toast.add({ type: 'success', title: t('message.update_success') });
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t(
                              'component.app_nav_menu.toast.failed_to_save_custom_navigation'
                          )
            });
        }
    }

    async function handleDashboardCreatedFromCustomNav(
        dashboardId: string,
        nextLayout: CustomNavLayout,
        nextHiddenKeys: string[]
    ) {
        try {
            await saveAndApplyNavLayout(nextLayout, nextHiddenKeys);
            setCustomNavDialogOpen(false);
            setEditingDashboardId(dashboardId);
            navigate(`/dashboard/${dashboardId}`);
        } catch (error) {
            toast.add({
                type: 'error',
                title:
                    error instanceof Error
                        ? error.message
                        : t(
                              'component.app_nav_menu.toast.failed_to_save_dashboard_navigation'
                          )
            });
        }
    }

    return (
        <>
            <AppNavCreateDashboardHeader
                visible={shouldShowCreateDashboard}
                disabled={isCreatingDashboard}
                onCreateDashboard={menuActions.onCreateDashboard}
            />

            <AppNavMenuContent
                menuItems={menuItems}
                isCollapsed={isCollapsed}
                shortcutHintsVisible={shortcutHintsVisible && !isCollapsed}
                shortcutPositionByIndex={shortcutPositionByIndex}
                activeIndex={activeIndex}
                pathname={location.pathname}
                notifiedKeys={notifiedKeys}
                hasNotifications={hasNotifications}
                {...menuActions}
            />

            <AppNavFooter
                sidebarOpen={sidebarOpen}
                pinToggle={navPeekOnHover}
                settingsActive={location.pathname === routePathByName.settings}
                shortcutHintsVisible={shortcutHintsVisible && !isCollapsed}
                onNavigateSettings={() => navigate(routePathByName.settings)}
                onToggleSidebar={() =>
                    setNavbarCollapsedPreference(sidebarOpen)
                }
            />
            {shortcutHintsVisible && isCollapsed ? (
                <ShortcutHintPanel
                    ref={placeCollapsedShortcutHintPanel}
                    className="motion-safe:slide-in-from-left-1 fixed bottom-3 ml-2 origin-bottom-left"
                    groups={[
                        collapsedNavShortcutItems,
                        collapsedNavUtilityItems
                    ]}
                />
            ) : null}
            <CustomNavDialog
                open={customNavDialogOpen}
                layout={navLayout}
                hiddenKeys={navHiddenKeys}
                defaultLayout={defaultNavLayout}
                defaultHiddenKeys={[]}
                definitions={navDefinitions}
                onOpenChange={setCustomNavDialogOpen}
                onSave={handleCustomNavSave}
                onDashboardCreated={handleDashboardCreatedFromCustomNav}
            />
        </>
    );
}
