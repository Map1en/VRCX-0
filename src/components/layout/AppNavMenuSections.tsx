import {
    PanelLeftIcon,
    PinIcon,
    PinOffIcon,
    SettingsIcon,
    PlusIcon
} from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { ShortcutKey } from '@/components/keyboard/ShortcutHintPanel';
import { cn } from '@/lib/utils';
import {
    SidebarContent,
    SidebarFooter,
    SidebarGroup,
    SidebarGroupContent,
    SidebarHeader,
    SidebarMenu,
    SidebarMenuBadge,
    SidebarMenuButton,
    SidebarMenuItem
} from '@/ui/shadcn/sidebar';

import { navMenuLucideClassName } from './app-nav-menu/AppNavMenuIcons';
import type { NavMenuActionHandlers } from './app-nav-menu/types';
import {
    isEntryActive,
    NavItemContextMenu,
    NavMenuEntryItem,
    NavMenuFolderItem
} from './AppNavMenuParts';
import type { NavMenuItem } from './navMenuModel';

function AppNavCreateDashboardHeader({
    visible,
    disabled,
    onCreateDashboard
}: {
    visible: boolean;
    disabled: boolean;
    onCreateDashboard: () => void | Promise<void>;
}) {
    const { t } = useTranslation();

    if (!visible) {
        return null;
    }

    return (
        <SidebarHeader className="px-2 py-2">
            <SidebarMenu>
                <SidebarMenuItem>
                    <SidebarMenuButton
                        type="button"
                        tooltip={t('dashboard.new_dashboard')}
                        disabled={disabled}
                        className={cn(
                            'text-sidebar-foreground/65 border border-dashed',
                            navMenuLucideClassName
                        )}
                        onClick={() => {
                            onCreateDashboard();
                        }}
                    >
                        <PlusIcon />
                        <span>{t('dashboard.new_dashboard')}</span>
                    </SidebarMenuButton>
                </SidebarMenuItem>
            </SidebarMenu>
        </SidebarHeader>
    );
}

function AppNavMenuContent({
    menuItems,
    isCollapsed,
    shortcutHintsVisible,
    shortcutPositionByIndex,
    activeIndex,
    pathname,
    notifiedKeys,
    hasNotifications,
    onSelect,
    onMarkAllRead,
    onCreateDashboard,
    onEditDashboard,
    onDeleteDashboard,
    onUnpinTool,
    onOpenCustomNav
}: NavMenuActionHandlers & {
    menuItems: NavMenuItem[];
    isCollapsed: boolean;
    shortcutHintsVisible: boolean;
    shortcutPositionByIndex: ReadonlyMap<string, number>;
    activeIndex: string;
    pathname: string;
    notifiedKeys: ReadonlySet<string>;
    hasNotifications: boolean;
    onCreateDashboard: () => void | Promise<void>;
}) {
    return (
        <NavItemContextMenu
            hasNotifications={hasNotifications}
            showCreateDashboard
            onMarkAllRead={onMarkAllRead}
            onCreateDashboard={onCreateDashboard}
            onEditDashboard={onEditDashboard}
            onDeleteDashboard={onDeleteDashboard}
            onUnpinTool={onUnpinTool}
            onOpenCustomNav={onOpenCustomNav}
        >
            <SidebarContent className="text-sidebar-foreground/65 pt-2">
                <SidebarGroup>
                    <SidebarGroupContent>
                        <SidebarMenu>
                            {menuItems.map((item) => {
                                if (!item.children?.length) {
                                    return (
                                        <NavMenuEntryItem
                                            key={item.index}
                                            item={item}
                                            shortcutHintsVisible={
                                                shortcutHintsVisible
                                            }
                                            shortcutPositionByIndex={
                                                shortcutPositionByIndex
                                            }
                                            isActive={
                                                item.index === activeIndex
                                            }
                                            notifiedKeys={notifiedKeys}
                                            hasNotifications={hasNotifications}
                                            onSelect={onSelect}
                                            onMarkAllRead={onMarkAllRead}
                                            onEditDashboard={onEditDashboard}
                                            onDeleteDashboard={
                                                onDeleteDashboard
                                            }
                                            onUnpinTool={onUnpinTool}
                                            onOpenCustomNav={onOpenCustomNav}
                                        />
                                    );
                                }
                                const folderOwnsRoute = item.children.some(
                                    (entry) =>
                                        entry.index === activeIndex ||
                                        isEntryActive(entry, pathname)
                                );
                                return (
                                    <NavMenuFolderItem
                                        key={item.index}
                                        item={item}
                                        isCollapsed={isCollapsed}
                                        shortcutHintsVisible={
                                            shortcutHintsVisible
                                        }
                                        shortcutPositionByIndex={
                                            shortcutPositionByIndex
                                        }
                                        activeIndex={
                                            folderOwnsRoute ? activeIndex : ''
                                        }
                                        pathname={
                                            folderOwnsRoute ? pathname : ''
                                        }
                                        notifiedKeys={notifiedKeys}
                                        hasNotifications={hasNotifications}
                                        onSelect={onSelect}
                                        onMarkAllRead={onMarkAllRead}
                                        onEditDashboard={onEditDashboard}
                                        onDeleteDashboard={onDeleteDashboard}
                                        onUnpinTool={onUnpinTool}
                                        onOpenCustomNav={onOpenCustomNav}
                                    />
                                );
                            })}
                        </SidebarMenu>
                    </SidebarGroupContent>
                </SidebarGroup>
            </SidebarContent>
        </NavItemContextMenu>
    );
}

function navToggleLabelKey(sidebarOpen: boolean, pinToggle: boolean) {
    if (pinToggle) {
        return sidebarOpen ? 'nav_tooltip.unpin_nav' : 'nav_tooltip.pin_nav';
    }
    return sidebarOpen ? 'nav_tooltip.collapse_nav' : 'nav_tooltip.expand_nav';
}

function AppNavFooter({
    sidebarOpen,
    pinToggle,
    settingsActive,
    shortcutHintsVisible,
    onNavigateSettings,
    onToggleSidebar
}: {
    sidebarOpen: boolean;
    pinToggle: boolean;
    settingsActive: boolean;
    shortcutHintsVisible: boolean;
    onNavigateSettings: () => void;
    onToggleSidebar: () => void;
}) {
    const { t } = useTranslation();
    const toggleLabel = t(navToggleLabelKey(sidebarOpen, pinToggle));

    return (
        <SidebarFooter className="text-sidebar-foreground/65 px-2 py-3">
            <SidebarMenu>
                <SidebarMenuItem>
                    <SidebarMenuButton
                        type="button"
                        isActive={settingsActive}
                        tooltip={t('nav_tooltip.settings')}
                        className={cn(
                            navMenuLucideClassName,
                            shortcutHintsVisible && 'pr-8'
                        )}
                        onClick={onNavigateSettings}
                    >
                        <span className="relative inline-flex size-4 items-center justify-center">
                            <SettingsIcon />
                        </span>
                        <span>{t('nav_tooltip.settings')}</span>
                    </SidebarMenuButton>
                    {shortcutHintsVisible ? (
                        <SidebarMenuBadge className="p-0">
                            <ShortcutKey keys="," />
                        </SidebarMenuBadge>
                    ) : null}
                </SidebarMenuItem>

                <SidebarMenuItem>
                    <SidebarMenuButton
                        type="button"
                        tooltip={toggleLabel}
                        className={cn(
                            navMenuLucideClassName,
                            shortcutHintsVisible && 'pr-8'
                        )}
                        onClick={() => {
                            onToggleSidebar();
                        }}
                    >
                        {!pinToggle ? (
                            <PanelLeftIcon />
                        ) : sidebarOpen ? (
                            <PinOffIcon />
                        ) : (
                            <PinIcon />
                        )}
                        <span>{toggleLabel}</span>
                    </SidebarMenuButton>
                    {shortcutHintsVisible ? (
                        <SidebarMenuBadge className="p-0">
                            <ShortcutKey keys="B" />
                        </SidebarMenuBadge>
                    ) : null}
                </SidebarMenuItem>
            </SidebarMenu>
        </SidebarFooter>
    );
}

export {
    AppNavCreateDashboardHeader,
    AppNavFooter,
    AppNavMenuContent,
    navToggleLabelKey
};
