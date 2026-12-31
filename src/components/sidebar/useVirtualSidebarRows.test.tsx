// @vitest-environment jsdom

import { act, cleanup, renderHook } from '@testing-library/react';
import { useLayoutEffect } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { Avatar, AvatarFallback, AvatarImage } from '@/ui/shadcn/avatar';

import { useVirtualSidebarRows } from './useVirtualSidebarRows';

type Row = { key: string };

describe('useVirtualSidebarRows scroll anchoring', () => {
    afterEach(cleanup);

    it('keeps the focused row mounted outside the viewport without rendering the intervening rows', () => {
        const rows = Array.from({ length: 160 }, (_, index) => ({
            key: String(index)
        }));
        const { result, rerender } = renderHook(
            ({ keepMountedKey }: { keepMountedKey: string | null }) =>
                useVirtualSidebarRows(rows, () => 40, { keepMountedKey }),
            { initialProps: { keepMountedKey: '120' as string | null } }
        );
        expect(
            result.current.virtualItems.some((item) => item.key === '120')
        ).toBe(true);
        expect(result.current.virtualItems.length).toBeLessThan(20);
        rerender({ keepMountedKey: null });
        expect(
            result.current.virtualItems.some((item) => item.key === '120')
        ).toBe(false);
    });

    it('keeps the first visible row at the same offset when rows prepend', () => {
        const { result, rerender } = renderHook(
            ({ resetKey, rows }: { resetKey: string; rows: Row[] }) =>
                useVirtualSidebarRows(rows, () => 40, {
                    preserveScrollAnchor: true,
                    resetKey
                }),
            {
                initialProps: {
                    resetKey: 'normal',
                    rows: [{ key: 'a' }, { key: 'b' }, { key: 'c' }]
                }
            }
        );
        const viewport = document.createElement('div');
        Object.defineProperty(viewport, 'clientHeight', { value: 80 });
        act(() => result.current.viewportRef(viewport));
        viewport.scrollTop = 80;

        rerender({
            resetKey: 'normal',
            rows: [
                { key: 'new-1' },
                { key: 'new-2' },
                { key: 'a' },
                { key: 'b' },
                { key: 'c' }
            ]
        });

        expect(viewport.scrollTop).toBe(160);
    });

    it('follows the newest rows while scrolled within the anchor threshold', () => {
        const { result, rerender } = renderHook(
            ({ rows }: { rows: Row[] }) =>
                useVirtualSidebarRows(rows, () => 40, {
                    preserveScrollAnchor: true,
                    anchorThreshold: 40,
                    resetKey: 'normal'
                }),
            { initialProps: { rows: [{ key: 'a' }, { key: 'b' }] } }
        );
        const viewport = document.createElement('div');
        Object.defineProperty(viewport, 'clientHeight', { value: 80 });
        act(() => result.current.viewportRef(viewport));
        viewport.scrollTop = 20;

        rerender({ rows: [{ key: 'new' }, { key: 'a' }, { key: 'b' }] });

        expect(viewport.scrollTop).toBe(20);
    });

    it('keeps rows in place under an open popup even at the top', () => {
        const { result, rerender } = renderHook(
            ({ rows }: { rows: Row[] }) =>
                useVirtualSidebarRows(rows, () => 40, {
                    preserveScrollAnchor: true,
                    anchorThreshold: 40,
                    resetKey: 'normal'
                }),
            { initialProps: { rows: [{ key: 'a' }, { key: 'b' }] } }
        );
        const viewport = document.createElement('div');
        const menuTrigger = document.createElement('button');
        menuTrigger.setAttribute('data-popup-open', '');
        viewport.append(menuTrigger);
        Object.defineProperty(viewport, 'clientHeight', { value: 80 });
        act(() => result.current.viewportRef(viewport));
        viewport.scrollTop = 0;

        rerender({ rows: [{ key: 'new' }, { key: 'a' }, { key: 'b' }] });

        expect(viewport.scrollTop).toBe(40);
    });

    it('anchors on the first surviving row when leading rows are dropped', () => {
        const { result, rerender } = renderHook(
            ({ resetKey, rows }: { resetKey: string; rows: Row[] }) =>
                useVirtualSidebarRows(rows, () => 40, {
                    preserveScrollAnchor: true,
                    resetKey
                }),
            {
                initialProps: {
                    resetKey: 'normal',
                    rows: [
                        { key: 'a' },
                        { key: 'b' },
                        { key: 'c' },
                        { key: 'd' },
                        { key: 'e' },
                        { key: 'f' },
                        { key: 'g' },
                        { key: 'h' }
                    ]
                }
            }
        );
        const viewport = document.createElement('div');
        Object.defineProperty(viewport, 'clientHeight', { value: 80 });
        act(() => result.current.viewportRef(viewport));
        viewport.scrollTop = 120;

        rerender({
            resetKey: 'normal',
            rows: [
                { key: 'f' },
                { key: 'g' },
                { key: 'h' },
                { key: 'i' },
                { key: 'j' }
            ]
        });

        expect(viewport.scrollTop).toBe(0);
    });

    it('returns to the start when the data set changes', () => {
        const { result, rerender } = renderHook(
            ({ resetKey, rows }: { resetKey: string; rows: Row[] }) =>
                useVirtualSidebarRows(rows, () => 40, {
                    preserveScrollAnchor: true,
                    resetKey
                }),
            {
                initialProps: {
                    resetKey: 'first',
                    rows: [{ key: 'a' }, { key: 'b' }, { key: 'c' }]
                }
            }
        );
        const viewport = document.createElement('div');
        act(() => result.current.viewportRef(viewport));
        viewport.scrollTop = 80;

        rerender({
            resetKey: 'second',
            rows: [{ key: 'x' }, { key: 'y' }]
        });

        expect(viewport.scrollTop).toBe(0);
    });
});

const SCROLL_STEPS = 120;
const SCROLL_STEP_PX = 120;
const SCROLL_ROWS = Array.from({ length: 500 }, (_, index) => ({
    key: String(index)
}));

describe('useVirtualSidebarRows continuous scrolling', () => {
    afterEach(() => {
        vi.unstubAllGlobals();
        vi.restoreAllMocks();
    });

    it.each([
        { name: 'rows with avatars', measured: false },
        { name: 'rows taller than their estimate', measured: true }
    ])(
        'survives sustained scrolling through $name',
        async ({ measured }) => {
            vi.spyOn(
                HTMLElement.prototype,
                'offsetHeight',
                'get'
            ).mockReturnValue(47);
            vi.spyOn(Element.prototype, 'clientHeight', 'get').mockReturnValue(
                80
            );
            vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', false);
            vi.stubGlobal('requestAnimationFrame', (callback: () => void) => {
                queueMicrotask(callback);
                return 1;
            });
            const container = document.createElement('div');
            const errors: unknown[] = [];
            let steps = 0;
            let scrollTop = 0;

            function ScrollingList() {
                const list = useVirtualSidebarRows(SCROLL_ROWS, () => 40);
                scrollTop = list.scrollTop;

                useLayoutEffect(() => {
                    const viewport = container.firstElementChild;
                    if (viewport && steps < SCROLL_STEPS) {
                        steps += 1;
                        viewport.scrollTop = steps * SCROLL_STEP_PX;
                        viewport.dispatchEvent(new Event('scroll'));
                    }
                }, [list.scrollTop]);

                return (
                    <div ref={list.viewportRef}>
                        {list.virtualItems.map(({ key }) => (
                            <Avatar
                                key={key}
                                ref={measured ? list.getRowRef(key) : undefined}
                            >
                                <AvatarImage
                                    src={`https://example.invalid/${key}.png`}
                                />
                                <AvatarFallback>{key}</AvatarFallback>
                            </Avatar>
                        ))}
                    </div>
                );
            }

            const root = createRoot(container, {
                onUncaughtError: (error) => errors.push(error)
            });
            root.render(<ScrollingList />);
            try {
                await vi.waitUntil(
                    () =>
                        errors.length > 0 ||
                        scrollTop === SCROLL_STEPS * SCROLL_STEP_PX,
                    { timeout: 20_000 }
                );
                expect(errors).toEqual([]);
            } finally {
                root.unmount();
            }
        },
        30_000
    );
});
