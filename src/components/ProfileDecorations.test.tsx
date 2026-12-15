// @vitest-environment jsdom

import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import {
    act,
    cleanup,
    fireEvent,
    render,
    renderHook,
    screen
} from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { useDialogStore } from '@/state/dialogStore';
import { usePreferencesStore } from '@/state/preferencesStore';

import {
    ProfileAvatarFrame,
    useDecorationHover,
    useUnobscuredDecorationActive
} from './ProfileDecorations';

const decorationItem = {
    metadata: {
        assets: [
            { type: 'base', url: 'https://example.test/frame.png' },
            { type: 'mainAnimation', url: 'https://example.test/frame.webp' }
        ]
    }
};

vi.mock('@/repositories/vrchatMediaRepository', () => ({
    default: {
        getProfileDecorationTemplate: async () => decorationItem
    }
}));

afterEach(() => {
    cleanup();
    vi.useRealTimers();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
    usePreferencesStore.getState().patchPreferences({
        reducedMotionAndBlur: false
    });
    useDialogStore.getState().clearDialogState();
});

function HoverProbe() {
    const { active, hoverProps } = useDecorationHover();
    return (
        <div data-testid="row" data-active={String(active)} {...hoverProps}>
            <span data-testid="inner" />
        </div>
    );
}

function movePointerTo(target: Element) {
    act(() => {
        target.dispatchEvent(new MouseEvent('pointermove', { bubbles: true }));
    });
}

describe('useDecorationHover', () => {
    it('stays active while the pointer moves inside the hovered element', () => {
        render(<HoverProbe />);
        const row = screen.getByTestId('row');

        fireEvent.pointerEnter(row);
        movePointerTo(screen.getByTestId('inner'));

        expect(row.dataset.active).toBe('true');
    });

    it('deactivates when the pointer moves elsewhere without a pointerleave, such as after a context menu closes', () => {
        render(<HoverProbe />);
        const row = screen.getByTestId('row');

        fireEvent.pointerEnter(row);
        movePointerTo(document.body);

        expect(row.dataset.active).toBe('false');
    });
});

describe('useDecorationHover re-entry', () => {
    it('reactivates when the pointer comes back from a portaled popup without a new pointerenter', () => {
        render(<HoverProbe />);
        const row = screen.getByTestId('row');

        fireEvent.pointerEnter(row);
        movePointerTo(document.body);
        expect(row.dataset.active).toBe('false');

        fireEvent.pointerMove(screen.getByTestId('inner'));
        expect(row.dataset.active).toBe('true');
    });
});

describe('useUnobscuredDecorationActive', () => {
    it('pauses background decorations while an entity dialog covers them and resumes after it closes', () => {
        const { result } = renderHook(() =>
            useUnobscuredDecorationActive(true)
        );
        expect(result.current).toBe(true);

        act(() => {
            useDialogStore.getState().openDialog({
                kind: 'user',
                entityId: 'usr_other',
                title: 'Other'
            });
        });
        expect(result.current).toBe(false);

        act(() => {
            useDialogStore.getState().clearDialogState();
        });
        expect(result.current).toBe(true);
    });
});

describe('ProfileAvatarFrame', () => {
    function renderFrame(active: boolean) {
        const queryClient = new QueryClient();
        queryClient.setQueryData(
            ['profileDecoration', 'iconFrame', 'tmpl'],
            decorationItem
        );
        const wrap = (node: ReactNode) => (
            <QueryClientProvider client={queryClient}>
                {node}
            </QueryClientProvider>
        );
        const view = render(
            wrap(<ProfileAvatarFrame templateId="tmpl" active={active} />)
        );
        return {
            ...view,
            setActive: (next: boolean) =>
                view.rerender(
                    wrap(<ProfileAvatarFrame templateId="tmpl" active={next} />)
                ),
            animationState: () =>
                view.container
                    .querySelector('[data-decoration-animation]')
                    ?.getAttribute('data-decoration-animation') ?? null
        };
    }

    it('fades the animation out before removing it when the frame deactivates', () => {
        vi.useFakeTimers();
        const frame = renderFrame(true);
        expect(frame.animationState()).toBe('on');

        frame.setActive(false);
        expect(frame.animationState()).toBe('fading');

        act(() => {
            vi.advanceTimersByTime(499);
        });
        expect(frame.animationState()).toBe('fading');

        act(() => {
            vi.advanceTimersByTime(1);
        });
        expect(frame.animationState()).toBeNull();
    });

    it('resumes the animation when reactivated while fading out', () => {
        vi.useFakeTimers();
        const frame = renderFrame(true);
        frame.setActive(false);
        frame.setActive(true);

        act(() => {
            vi.advanceTimersByTime(500);
        });
        expect(frame.animationState()).toBe('on');
    });

    it('stops the animation while the window is unfocused and resumes on focus', () => {
        vi.useFakeTimers();
        const frame = renderFrame(true);

        vi.spyOn(document, 'hasFocus').mockReturnValue(false);
        act(() => {
            window.dispatchEvent(new Event('blur'));
        });
        act(() => {
            vi.advanceTimersByTime(500);
        });
        expect(frame.animationState()).toBeNull();

        vi.spyOn(document, 'hasFocus').mockReturnValue(true);
        act(() => {
            window.dispatchEvent(new Event('focus'));
        });
        expect(frame.animationState()).toBe('on');
    });

    it('does not show the animation while inactive', () => {
        expect(renderFrame(false).animationState()).toBeNull();
    });

    it('skips the animation and its fade-out when the app reduces effects', () => {
        usePreferencesStore.getState().patchPreferences({
            reducedMotionAndBlur: true
        });
        const frame = renderFrame(true);
        expect(frame.animationState()).toBeNull();

        frame.setActive(false);
        expect(frame.animationState()).toBeNull();
    });

    it('requests a 128px static frame image instead of the full-size file', () => {
        const queryClient = new QueryClient();
        queryClient.setQueryData(['profileDecoration', 'iconFrame', 'vrc'], {
            metadata: {
                assets: [
                    {
                        type: 'base',
                        url: 'https://api.vrchat.cloud/api/1/file/file_0a1b-2c3d/3/file'
                    }
                ]
            }
        });
        const { container } = render(
            <QueryClientProvider client={queryClient}>
                <ProfileAvatarFrame templateId="vrc" active={false} />
            </QueryClientProvider>
        );

        expect(container.querySelector('img')?.getAttribute('src')).toBe(
            'https://api.vrchat.cloud/api/1/image/file_0a1b-2c3d/3/128'
        );
    });

    it('skips the animation when the system prefers reduced motion', () => {
        vi.stubGlobal('matchMedia', (query: string) => ({
            matches: query === '(prefers-reduced-motion: reduce)'
        }));
        expect(renderFrame(true).animationState()).toBeNull();
    });
});
