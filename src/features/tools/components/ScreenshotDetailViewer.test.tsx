// @vitest-environment jsdom

import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import type { ReactNode } from 'react';
import { afterEach, expect, it, vi } from 'vitest';

import { ContextMenuContent, ContextMenuItem } from '@/ui/shadcn/context-menu';

import { ScreenshotDetailViewer } from './ScreenshotDetailViewer';

vi.mock('react-i18next', async (importOriginal) => ({
    ...(await importOriginal<typeof import('react-i18next')>()),
    useTranslation: () => ({ t: (key: string) => key, i18n: {} })
}));

vi.mock('@/components/media/useProgressiveImageSource', () => ({
    useProgressiveImageSource: (url: string) => ({
        isInterim: false,
        shownSrc: url,
        status: 'loaded'
    })
}));

afterEach(cleanup);

function renderViewer(contextMenu: ReactNode) {
    const noop = () => undefined;
    render(
        <ScreenshotDetailViewer
            contextMenu={contextMenu}
            readOnly={false}
            offline={false}
            metadata={null}
            metadataError=""
            imageUrl="photo.png"
            placeholderUrl=""
            isMetadataLoading={false}
            filmstripImages={[]}
            positionLabel=""
            canNavigatePrev={false}
            canNavigateNext={false}
            isDetailsVisible={false}
            isFavorite={false}
            isVrcPlusSupporter={false}
            isUploadingScreenshot={false}
            isDeletingMetadata={false}
            isDeletingFile={false}
            backLabel="Back"
            onBack={noop}
            onNavigatePrev={noop}
            onNavigateNext={noop}
            onSelectPath={noop}
            onToggleDetails={noop}
            onToggleFavorite={noop}
            onCopyImage={noop}
            onSaveImage={noop}
            onExportImage={noop}
            onOpenPrint={noop}
            onOpenFolder={noop}
            onOpenFullscreen={noop}
            onUpload={noop}
            onDeleteMetadata={noop}
            onDeleteFile={noop}
        />
    );
    return screen.getByAltText('Screenshot preview');
}

const menu = (
    <ContextMenuContent>
        <ContextMenuItem>Copy</ContextMenuItem>
    </ContextMenuContent>
);

it('opens the menu from the image and from the empty area around it', async () => {
    const image = renderViewer(menu);
    fireEvent.contextMenu(image);
    expect(await screen.findByRole('menuitem', { name: 'Copy' })).toBeTruthy();

    cleanup();
    fireEvent.contextMenu(renderViewer(menu).parentElement!);
    expect(await screen.findByRole('menuitem', { name: 'Copy' })).toBeTruthy();
});
