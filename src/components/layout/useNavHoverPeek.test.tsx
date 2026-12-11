// @vitest-environment jsdom

import {
    act,
    cleanup,
    fireEvent,
    render,
    screen
} from '@testing-library/react';
import { MemoryRouter, useNavigate } from 'react-router';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
    NAV_PEEK_CLOSE_DELAY_MS,
    NAV_PEEK_OPEN_DELAY_MS,
    useNavHoverPeek
} from './useNavHoverPeek';

function Harness({ available }: { available: boolean }) {
    const navPeek = useNavHoverPeek(available);
    const navigate = useNavigate();
    return (
        <>
            <div
                data-testid="nav"
                data-peeking={navPeek.peeking ? 'true' : 'false'}
                ref={navPeek.containerRef}
                {...navPeek.containerProps}
            >
                <span data-testid="nav-item">Feed</span>
            </div>
            <div data-vrcx-0-resize="nav" data-testid="resize-handle" />
            <div data-testid="content" />
            <button
                type="button"
                data-testid="navigate"
                onClick={() => navigate('/game-log')}
            >
                Navigate
            </button>
            <button
                type="button"
                data-testid="start-resize"
                onClick={() => navPeek.setResizing(true)}
            >
                Resize
            </button>
        </>
    );
}

function renderHarness(available = true) {
    const view = render(
        <MemoryRouter initialEntries={['/feed']}>
            <Harness available={available} />
        </MemoryRouter>
    );
    return {
        rerender(nextAvailable: boolean) {
            view.rerender(
                <MemoryRouter initialEntries={['/feed']}>
                    <Harness available={nextAvailable} />
                </MemoryRouter>
            );
        }
    };
}

function isPeeking() {
    return screen.getByTestId('nav').dataset.peeking === 'true';
}

function advance(ms: number) {
    act(() => {
        vi.advanceTimersByTime(ms);
    });
}

function openPeek() {
    fireEvent.pointerEnter(screen.getByTestId('nav'), { buttons: 0 });
    advance(NAV_PEEK_OPEN_DELAY_MS);
}

describe('useNavHoverPeek', () => {
    beforeEach(() => {
        vi.useFakeTimers();
    });

    afterEach(() => {
        cleanup();
        document.body.innerHTML = '';
        vi.useRealTimers();
    });

    it('opens only after the pointer rests on the rail', () => {
        renderHarness();
        fireEvent.pointerEnter(screen.getByTestId('nav'), { buttons: 0 });
        advance(NAV_PEEK_OPEN_DELAY_MS - 1);
        expect(isPeeking()).toBe(false);
        advance(1);
        expect(isPeeking()).toBe(true);
    });

    it('does not open when the icon is clicked before the delay', () => {
        renderHarness();
        const nav = screen.getByTestId('nav');
        fireEvent.pointerEnter(nav, { buttons: 0 });
        fireEvent.pointerDown(nav);
        advance(NAV_PEEK_OPEN_DELAY_MS * 2);
        expect(isPeeking()).toBe(false);
    });

    it('does not open while unavailable or when entering with a button held', () => {
        renderHarness(false);
        fireEvent.pointerEnter(screen.getByTestId('nav'), { buttons: 0 });
        advance(NAV_PEEK_OPEN_DELAY_MS);
        expect(isPeeking()).toBe(false);

        cleanup();
        renderHarness();
        fireEvent.pointerEnter(screen.getByTestId('nav'), { buttons: 1 });
        advance(NAV_PEEK_OPEN_DELAY_MS);
        expect(isPeeking()).toBe(false);
    });

    it('closes after the pointer leaves, but not while it stays inside or on the resize handle', () => {
        renderHarness();
        openPeek();

        fireEvent.pointerMove(screen.getByTestId('nav-item'));
        fireEvent.pointerMove(screen.getByTestId('resize-handle'));
        advance(NAV_PEEK_CLOSE_DELAY_MS * 2);
        expect(isPeeking()).toBe(true);

        fireEvent.pointerMove(screen.getByTestId('content'));
        advance(NAV_PEEK_CLOSE_DELAY_MS - 1);
        fireEvent.pointerMove(screen.getByTestId('nav-item'));
        advance(NAV_PEEK_CLOSE_DELAY_MS);
        expect(isPeeking()).toBe(true);

        fireEvent.pointerMove(screen.getByTestId('content'));
        advance(NAV_PEEK_CLOSE_DELAY_MS);
        expect(isPeeking()).toBe(false);
    });

    it('closes when the pointer leaves the window from the overlay', () => {
        renderHarness();
        openPeek();
        fireEvent.pointerOut(screen.getByTestId('nav-item'), {
            relatedTarget: null
        });
        advance(NAV_PEEK_CLOSE_DELAY_MS);
        expect(isPeeking()).toBe(false);
    });

    it('stays open while a menu is open or the width is being dragged', () => {
        renderHarness();
        openPeek();

        const menu = document.createElement('div');
        menu.setAttribute('role', 'menu');
        document.body.appendChild(menu);
        fireEvent.pointerMove(screen.getByTestId('content'));
        advance(NAV_PEEK_CLOSE_DELAY_MS * 2);
        expect(isPeeking()).toBe(true);
        menu.remove();

        fireEvent.click(screen.getByTestId('start-resize'));
        fireEvent.pointerMove(screen.getByTestId('content'));
        advance(NAV_PEEK_CLOSE_DELAY_MS * 2);
        expect(isPeeking()).toBe(true);
    });

    it('closes when the route changes or the peek becomes unavailable', () => {
        const view = renderHarness();
        openPeek();
        fireEvent.click(screen.getByTestId('navigate'));
        expect(isPeeking()).toBe(false);

        openPeek();
        expect(isPeeking()).toBe(true);
        view.rerender(false);
        expect(isPeeking()).toBe(false);
        view.rerender(true);
        expect(isPeeking()).toBe(false);
    });
});
