// @vitest-environment jsdom

import {
    act,
    cleanup,
    fireEvent,
    render,
    renderHook,
    screen
} from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import {
    PROFILE_DECORATION_INTRO_MS,
    useProfileDecorationPlayback
} from './useProfileDecorationPlayback';

afterEach(() => {
    cleanup();
    vi.useRealTimers();
});

function HeaderProbe() {
    const { active, hoverProps } = useProfileDecorationPlayback('usr_a');
    return (
        <div
            data-testid="header"
            data-active={String(active)}
            {...hoverProps}
        />
    );
}

describe('useProfileDecorationPlayback', () => {
    it('plays for eight seconds after a profile opens and restarts for the next profile', () => {
        vi.useFakeTimers();
        const { result, rerender } = renderHook(
            ({ profileId }) => useProfileDecorationPlayback(profileId),
            { initialProps: { profileId: 'usr_a' } }
        );
        expect(PROFILE_DECORATION_INTRO_MS).toBe(8000);
        expect(result.current.active).toBe(true);

        act(() => {
            vi.advanceTimersByTime(PROFILE_DECORATION_INTRO_MS - 1);
        });
        expect(result.current.active).toBe(true);
        act(() => {
            vi.advanceTimersByTime(1);
        });
        expect(result.current.active).toBe(false);

        rerender({ profileId: 'usr_b' });
        expect(result.current.active).toBe(true);
        act(() => {
            vi.advanceTimersByTime(PROFILE_DECORATION_INTRO_MS);
        });
        expect(result.current.active).toBe(false);
    });

    it('plays again while the pointer hovers the profile header', () => {
        vi.useFakeTimers();
        render(<HeaderProbe />);
        const header = screen.getByTestId('header');
        act(() => {
            vi.advanceTimersByTime(PROFILE_DECORATION_INTRO_MS);
        });
        expect(header.dataset.active).toBe('false');

        fireEvent.pointerEnter(header);
        expect(header.dataset.active).toBe('true');

        fireEvent.pointerLeave(header);
        expect(header.dataset.active).toBe('false');
    });
});
