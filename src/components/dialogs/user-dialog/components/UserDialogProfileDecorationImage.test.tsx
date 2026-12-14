// @vitest-environment jsdom

import { act, fireEvent, render } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { UserDialogProfileDecorationImage } from './UserDialogProfileDecorationImage';

afterEach(() => {
    vi.restoreAllMocks();
});

function setWindowFocused(focused: boolean) {
    vi.spyOn(document, 'hasFocus').mockReturnValue(focused);
    act(() => {
        window.dispatchEvent(new Event(focused ? 'focus' : 'blur'));
    });
}

describe('UserDialogProfileDecorationImage', () => {
    it('shows the base asset instead of the looping animation while the window is unfocused', () => {
        const { container } = render(
            <UserDialogProfileDecorationImage
                item={{
                    id: 'invt_frame',
                    metadata: {
                        assets: [
                            {
                                type: 'mainAnimation',
                                url: 'https://example.test/main.webp'
                            },
                            {
                                type: 'base',
                                url: 'https://example.test/base.webp'
                            }
                        ]
                    }
                }}
            />
        );

        setWindowFocused(false);
        let images = [...container.querySelectorAll('img')];
        expect(images).toHaveLength(1);
        expect(images[0]?.getAttribute('src')).toBe(
            'https://example.test/base.webp'
        );
        expect(images[0]?.classList.contains('hidden')).toBe(false);

        setWindowFocused(true);
        images = [...container.querySelectorAll('img')];
        expect(images[0]?.getAttribute('src')).toBe(
            'https://example.test/main.webp'
        );
        expect(images[1]?.classList.contains('hidden')).toBe(false);

        fireEvent.load(images[0]);
        expect(images[1]?.classList.contains('hidden')).toBe(true);
    });

    it('keeps an animation-only decoration visible while the window is unfocused', () => {
        const { container } = render(
            <UserDialogProfileDecorationImage
                item={{
                    id: 'invt_frame',
                    metadata: {
                        assets: [
                            {
                                type: 'mainAnimation',
                                url: 'https://example.test/main.webp'
                            }
                        ]
                    }
                }}
            />
        );

        setWindowFocused(false);
        const images = [...container.querySelectorAll('img')];
        expect(images).toHaveLength(1);
        expect(images[0]?.getAttribute('src')).toBe(
            'https://example.test/main.webp'
        );
    });

    it('keeps the base asset visible until the looping animation loads', () => {
        const { container } = render(
            <UserDialogProfileDecorationImage
                item={{
                    id: 'invt_frame',
                    metadata: {
                        assets: [
                            {
                                type: 'mainAnimation',
                                url: 'https://example.test/main.webp'
                            },
                            {
                                type: 'base',
                                url: 'https://example.test/base.webp'
                            }
                        ]
                    }
                }}
            />
        );

        const images = [...container.querySelectorAll('img')];
        expect(images).toHaveLength(2);
        expect(images[0]?.getAttribute('src')).toBe(
            'https://example.test/main.webp'
        );
        expect(images[0]?.getAttribute('data-profile-decoration-asset')).toBe(
            'animation'
        );
        expect(images[1]?.getAttribute('src')).toBe(
            'https://example.test/base.webp'
        );
        expect(images[1]?.getAttribute('data-profile-decoration-asset')).toBe(
            'fallback'
        );
        expect(images[1]?.classList.contains('hidden')).toBe(false);

        fireEvent.load(images[0]);
        expect(images[1]?.classList.contains('hidden')).toBe(true);
    });

    it('renders a base-only decoration as visible', () => {
        const { container } = render(
            <UserDialogProfileDecorationImage
                item={{
                    id: 'invt_frame',
                    metadata: {
                        assets: [
                            {
                                type: 'base',
                                url: 'https://example.test/base.webp'
                            }
                        ]
                    }
                }}
            />
        );

        const images = [...container.querySelectorAll('img')];
        expect(images).toHaveLength(1);
        expect(images[0]?.getAttribute('src')).toBe(
            'https://example.test/base.webp'
        );
        expect(images[0]?.classList.contains('hidden')).toBe(false);
    });

    it('falls back to the base asset when the looping animation fails', () => {
        const { container } = render(
            <UserDialogProfileDecorationImage
                item={{
                    id: 'invt_frame',
                    metadata: {
                        assets: [
                            {
                                type: 'mainAnimation',
                                url: 'https://example.test/main.webp'
                            },
                            {
                                type: 'base',
                                url: 'https://example.test/base.webp'
                            }
                        ]
                    }
                }}
            />
        );

        fireEvent.error(container.querySelectorAll('img')[0]);

        const images = [...container.querySelectorAll('img')];
        expect(images).toHaveLength(1);
        expect(images[0]?.getAttribute('src')).toBe(
            'https://example.test/base.webp'
        );
        expect(images[0]?.classList.contains('hidden')).toBe(false);
    });

    it('does not mount an intro-only animation as a persistent decoration', () => {
        const { container } = render(
            <UserDialogProfileDecorationImage
                item={{
                    id: 'invt_intro',
                    metadata: {
                        assets: [
                            {
                                type: 'introAnimation',
                                url: 'https://example.test/intro.webp'
                            }
                        ]
                    }
                }}
            />
        );

        expect(container.childElementCount).toBe(0);
    });
});
