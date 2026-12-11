import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';

import { SidebarProvider } from '@/ui/shadcn/sidebar';

import { AppNavFooter } from './AppNavMenuSections';

describe('AppNavFooter', () => {
    it('highlights the settings menu while the settings page is open', () => {
        const markup = renderToStaticMarkup(
            <SidebarProvider>
                <AppNavFooter
                    sidebarOpen
                    pinToggle={false}
                    settingsActive
                    shortcutHintsVisible={false}
                    onNavigateSettings={() => undefined}
                    onToggleSidebar={() => undefined}
                />
            </SidebarProvider>
        );

        expect(markup).toContain('data-active=""');
    });

    it('shows settings and sidebar shortcut keys while hints are visible', () => {
        const markup = renderToStaticMarkup(
            <SidebarProvider>
                <AppNavFooter
                    sidebarOpen
                    pinToggle={false}
                    settingsActive={false}
                    shortcutHintsVisible
                    onNavigateSettings={() => undefined}
                    onToggleSidebar={() => undefined}
                />
            </SidebarProvider>
        );

        expect(markup).toContain('data-slot="kbd"');
        expect(markup).toContain('>,</kbd>');
        expect(markup).toContain('>B</kbd>');
    });

    it('shows pin and unpin instead of expand and collapse while hover peek is on', () => {
        const render = (sidebarOpen: boolean, pinToggle: boolean) =>
            renderToStaticMarkup(
                <SidebarProvider open={sidebarOpen}>
                    <AppNavFooter
                        sidebarOpen={sidebarOpen}
                        pinToggle={pinToggle}
                        settingsActive={false}
                        shortcutHintsVisible={false}
                        onNavigateSettings={() => undefined}
                        onToggleSidebar={() => undefined}
                    />
                </SidebarProvider>
            );

        expect(render(false, true)).toContain('nav_tooltip.pin_nav');
        expect(render(true, true)).toContain('nav_tooltip.unpin_nav');
        expect(render(false, false)).toContain('nav_tooltip.expand_nav');
        expect(render(true, false)).toContain('nav_tooltip.collapse_nav');
    });
});
