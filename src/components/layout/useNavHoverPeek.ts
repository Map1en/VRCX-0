import { useEffect, useRef, useState } from 'react';
import type { PointerEvent as ReactPointerEvent } from 'react';
import { useLocation } from 'react-router';

export const NAV_PEEK_OPEN_DELAY_MS = 250;
export const NAV_PEEK_CLOSE_DELAY_MS = 150;

const NAV_RESIZE_HANDLE_SELECTOR = '[data-vrcx-0-resize="nav"]';
const OPEN_MENU_SELECTOR = '[role="menu"]';

export function isPointerInsideNavPeek(
    target: EventTarget | null,
    container: HTMLElement | null
): boolean {
    if (!(target instanceof Element)) {
        return false;
    }
    return Boolean(
        container?.contains(target) ||
        target.closest(NAV_RESIZE_HANDLE_SELECTOR)
    );
}

export function useNavHoverPeek(available: boolean) {
    const [peeking, setPeeking] = useState(false);
    const containerRef = useRef<HTMLDivElement | null>(null);
    const openTimerRef = useRef<number | null>(null);
    const closeTimerRef = useRef<number | null>(null);
    const resizingRef = useRef(false);
    const { pathname } = useLocation();
    const previousPathnameRef = useRef(pathname);
    const active = available && peeking;

    function clearOpenTimer() {
        if (openTimerRef.current !== null) {
            window.clearTimeout(openTimerRef.current);
            openTimerRef.current = null;
        }
    }

    function clearCloseTimer() {
        if (closeTimerRef.current !== null) {
            window.clearTimeout(closeTimerRef.current);
            closeTimerRef.current = null;
        }
    }

    useEffect(() => {
        return () => {
            clearOpenTimer();
            clearCloseTimer();
        };
    }, []);

    useEffect(() => {
        if (!available) {
            clearOpenTimer();
            clearCloseTimer();
            setPeeking(false);
        }
    }, [available]);

    useEffect(() => {
        if (previousPathnameRef.current === pathname) {
            return;
        }
        previousPathnameRef.current = pathname;
        clearOpenTimer();
        clearCloseTimer();
        setPeeking(false);
    }, [pathname]);

    useEffect(() => {
        if (!active) {
            return undefined;
        }

        function updateCloseTimer(pointerInside: boolean) {
            const keepOpen =
                resizingRef.current ||
                pointerInside ||
                document.querySelector(OPEN_MENU_SELECTOR) !== null;
            if (keepOpen) {
                clearCloseTimer();
                return;
            }
            if (closeTimerRef.current === null) {
                closeTimerRef.current = window.setTimeout(() => {
                    closeTimerRef.current = null;
                    setPeeking(false);
                }, NAV_PEEK_CLOSE_DELAY_MS);
            }
        }

        function handlePointerMove(event: PointerEvent) {
            updateCloseTimer(
                isPointerInsideNavPeek(event.target, containerRef.current)
            );
        }

        function handlePointerOut(event: PointerEvent) {
            if (event.relatedTarget === null) {
                updateCloseTimer(false);
            }
        }

        document.addEventListener('pointermove', handlePointerMove);
        document.addEventListener('pointerout', handlePointerOut);
        return () => {
            document.removeEventListener('pointermove', handlePointerMove);
            document.removeEventListener('pointerout', handlePointerOut);
            clearCloseTimer();
        };
    }, [active]);

    function handlePointerEnter(event: ReactPointerEvent<HTMLDivElement>) {
        if (!available || peeking || event.buttons !== 0) {
            return;
        }
        clearOpenTimer();
        openTimerRef.current = window.setTimeout(() => {
            openTimerRef.current = null;
            setPeeking(true);
        }, NAV_PEEK_OPEN_DELAY_MS);
    }

    return {
        peeking: active,
        containerRef,
        setResizing(resizing: boolean) {
            resizingRef.current = resizing;
        },
        containerProps: {
            onPointerEnter: handlePointerEnter,
            onPointerLeave: clearOpenTimer,
            onPointerDown: clearOpenTimer
        }
    };
}
