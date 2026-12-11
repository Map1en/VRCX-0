import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';

import {
    Sidebar,
    SidebarGroupLabel,
    SidebarMenu,
    SidebarMenuButton,
    SidebarMenuItem,
    SidebarProvider
} from './sidebar';

function getSlotClassName(markup: string, slot: string): string {
    const element = Array.from(markup.matchAll(/<[^>]+>/g))
        .map((match) => match[0])
        .find((tag) => tag.includes(`data-slot="${slot}"`));
    const className = element?.match(/class="([^"]+)"/)?.[1];
    if (!className) {
        throw new Error(`Missing ${slot} class name.`);
    }
    return className;
}

function renderSidebarTransitions(instantSidebarTransition: boolean): string {
    return renderToStaticMarkup(
        <SidebarProvider instantSidebarTransition={instantSidebarTransition}>
            <SidebarGroupLabel>Group</SidebarGroupLabel>
            <SidebarMenu>
                <SidebarMenuItem>
                    <SidebarMenuButton>Item</SidebarMenuButton>
                </SidebarMenuItem>
            </SidebarMenu>
        </SidebarProvider>
    );
}

describe('Sidebar transitions', () => {
    it('disables group-label and menu-button layout transitions only when instant', () => {
        const instant = renderSidebarTransitions(true);
        const animated = renderSidebarTransitions(false);

        for (const slot of ['sidebar-group-label', 'sidebar-menu-button']) {
            expect(getSlotClassName(instant, slot)).toContain(
                'transition-none'
            );
            expect(getSlotClassName(animated, slot)).not.toContain(
                'transition-none'
            );
        }
    });
});

function getSidebarRootTag(markup: string): string {
    const tag = Array.from(markup.matchAll(/<[^>]+>/g))
        .map((match) => match[0])
        .find((element) => element.includes('data-slot="sidebar"'));
    if (!tag) {
        throw new Error('Missing sidebar root.');
    }
    return tag;
}

function renderCollapsedSidebar(peek: boolean): string {
    return renderToStaticMarkup(
        <SidebarProvider open={false} peek={peek}>
            <Sidebar collapsible="icon">Nav</Sidebar>
        </SidebarProvider>
    );
}

describe('Sidebar hover peek', () => {
    it('renders the full navigation while keeping the collapsed layout state', () => {
        const peekTag = getSidebarRootTag(renderCollapsedSidebar(true));
        expect(peekTag).toContain('data-state="collapsed"');
        expect(peekTag).toContain('data-collapsible=""');
        expect(peekTag).toContain('data-peek="true"');

        const collapsedTag = getSidebarRootTag(renderCollapsedSidebar(false));
        expect(collapsedTag).toContain('data-collapsible="icon"');
        expect(collapsedTag).not.toContain('data-peek');
    });

    it('keeps the layout gap at the icon width while peeking', () => {
        expect(
            getSlotClassName(renderCollapsedSidebar(true), 'sidebar-gap')
        ).toContain('group-data-[peek=true]:w-(--sidebar-width-icon)');
    });
});
