// @vitest-environment jsdom

import { act, fireEvent, render } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { UserDialogProfileDecorationImage } from './UserDialogProfileDecorationImage';

afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
});

function setWindowFocused(focused: boolean) {
    vi.spyOn(document, 'hasFocus').mockReturnValue(focused);
    act(() => {
        window.dispatchEvent(new Event(focused ? 'focus' : 'blur'));
    });
}

describe('UserDialogProfileDecorationImage', () => {
    it('requests a resized base asset when a static resolution is given', () => {
        const item = {
            id: 'invt_frame',
            metadata: {
                assets: [
                    {
                        type: 'base',
                        url: 'https://api.vrchat.cloud/api/1/file/file_0a1b-2c3d/2/file'
                    }
                ]
            }
        };
        const view = render(
            <UserDialogProfileDecorationImage
                item={item}
                animated={false}
                staticResolution={256}
            />
        );

        expect(
            view.container
                .querySelector('[data-profile-decoration-asset="fallback"]')
                ?.getAttribute('src')
        ).toBe('https://api.vrchat.cloud/api/1/image/file_0a1b-2c3d/2/256');
    });

    it('cross-fades from the looping animation back to the base asset when playback stops', () => {
        vi.useFakeTimers();
        const item = {
            id: 'invt_frame',
            metadata: {
                assets: [
                    {
                        type: 'mainAnimation',
                        url: 'https://example.test/main.webp'
                    },
                    { type: 'base', url: 'https://example.test/base.webp' }
                ]
            }
        };
        const view = render(
            <UserDialogProfileDecorationImage item={item} animated />
        );
        fireEvent.load(view.container.querySelectorAll('img')[0]);
        const animationState = () =>
            view.container
                .querySelector('[data-decoration-animation]')
                ?.getAttribute('data-decoration-animation') ?? null;
        const baseImage = () =>
            view.container.querySelector(
                '[data-profile-decoration-asset="fallback"]'
            );
        expect(animationState()).toBe('on');
        expect(baseImage()?.classList.contains('hidden')).toBe(true);

        view.rerender(
            <UserDialogProfileDecorationImage item={item} animated={false} />
        );
        expect(animationState()).toBe('fading');
        expect(baseImage()?.classList.contains('hidden')).toBe(false);

        act(() => {
            vi.advanceTimersByTime(500);
        });
        expect(animationState()).toBeNull();
        expect(baseImage()?.classList.contains('hidden')).toBe(false);
    });

    it('hides the base asset again when playback resumes during the fade-out', () => {
        vi.useFakeTimers();
        const item = {
            id: 'invt_frame',
            metadata: {
                assets: [
                    {
                        type: 'mainAnimation',
                        url: 'https://example.test/main.webp'
                    },
                    { type: 'base', url: 'https://example.test/base.webp' }
                ]
            }
        };
        const view = render(
            <UserDialogProfileDecorationImage item={item} animated />
        );
        fireEvent.load(view.container.querySelectorAll('img')[0]);

        view.rerender(
            <UserDialogProfileDecorationImage item={item} animated={false} />
        );
        act(() => {
            vi.advanceTimersByTime(200);
        });
        view.rerender(
            <UserDialogProfileDecorationImage item={item} animated />
        );

        expect(
            view.container
                .querySelector('[data-profile-decoration-asset="fallback"]')
                ?.classList.contains('hidden')
        ).toBe(true);
        expect(
            view.container
                .querySelector('[data-decoration-animation]')
                ?.getAttribute('data-decoration-animation')
        ).toBe('on');
    });

    it('keeps playing an animation-only decoration even when playback is off', () => {
        const { container } = render(
            <UserDialogProfileDecorationImage
                animated={false}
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

        expect(
            container
                .querySelector('[data-decoration-animation]')
                ?.getAttribute('data-decoration-animation')
        ).toBe('on');
    });

    it('shows the base asset instead of the looping animation while the window is unfocused', () => {
        const { container } = render(
            <UserDialogProfileDecorationImage
                animated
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

        vi.useFakeTimers();
        setWindowFocused(false);
        act(() => {
            vi.advanceTimersByTime(500);
        });
        vi.useRealTimers();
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
                animated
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
                animated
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
                animated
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
                animated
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
                animated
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
