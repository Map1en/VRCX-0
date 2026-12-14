// @vitest-environment jsdom

import { act, cleanup, render } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { WindowAwayMarker } from './WindowAwayMarker';

afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
    document.documentElement.removeAttribute('data-window-away');
});

function setWindowFocused(focused: boolean) {
    vi.spyOn(document, 'hasFocus').mockReturnValue(focused);
    act(() => {
        window.dispatchEvent(new Event(focused ? 'focus' : 'blur'));
    });
}

describe('WindowAwayMarker', () => {
    it('marks the document while the window is unfocused so sidebar animations pause', () => {
        render(<WindowAwayMarker />);
        expect(document.documentElement.hasAttribute('data-window-away')).toBe(
            false
        );

        setWindowFocused(false);
        expect(document.documentElement.hasAttribute('data-window-away')).toBe(
            true
        );

        setWindowFocused(true);
        expect(document.documentElement.hasAttribute('data-window-away')).toBe(
            false
        );
    });
});
