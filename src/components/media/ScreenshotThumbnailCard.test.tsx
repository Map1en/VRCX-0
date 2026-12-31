// @vitest-environment jsdom

import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';

import type { ScreenshotLibraryImage } from '@/platform/tauri/bindings';
import { openWorldDialog } from '@/services/dialogService';

import { ScreenshotThumbnailCard } from './ScreenshotThumbnailCard';

vi.mock('react-i18next', async (importOriginal) => ({
    ...(await importOriginal<typeof import('react-i18next')>()),
    useTranslation: () => ({
        t: (key: string) => key,
        i18n: { language: 'en' }
    })
}));

vi.mock('@/components/media/useScreenshotThumbnailUrl', () => ({
    useScreenshotThumbnailUrl: () => ({ thumbnailUrl: '', loadState: 'error' })
}));

vi.mock('@/services/dialogService', () => ({ openWorldDialog: vi.fn() }));

afterEach(() => {
    cleanup();
    vi.clearAllMocks();
});

const worldId = 'wrld_00000000-0000-4000-8000-000000000001';

const item: ScreenshotLibraryImage = {
    path: '/photos/a.png',
    folderPath: '/photos',
    fileName: 'a.png',
    sizeBytes: 1,
    modifiedAt: 0,
    createdAt: null,
    width: null,
    height: null,
    worldId,
    worldName: 'Night Pier',
    capturedAt: null,
    capturedAtMs: 1,
    metadata: null,
    error: null
};

it('opens the world from its name without opening the image', () => {
    const onOpen = vi.fn();
    render(<ScreenshotThumbnailCard item={item} onOpen={onOpen} linkWorld />);

    fireEvent.click(screen.getByRole('button', { name: 'Night Pier' }));

    expect(openWorldDialog).toHaveBeenCalledWith({
        worldId,
        title: 'Night Pier'
    });
    expect(onOpen).not.toHaveBeenCalled();
});

it('keeps the world name part of the tile while images are being selected', () => {
    render(
        <ScreenshotThumbnailCard
            item={item}
            onOpen={vi.fn()}
            linkWorld
            selectable
            selectionActive
        />
    );

    expect(screen.queryByRole('button', { name: 'Night Pier' })).toBeNull();
});
