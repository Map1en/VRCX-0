import type { TFunction } from 'i18next';

import {
    commands,
    type ScreenshotImageExport
} from '@/platform/tauri/bindings';
import { openFolderAndSelectItem } from '@/services/shellIntegrationService';
import { toast } from '@/services/toastService';

const IMAGE_EXPORTS: {
    format: ScreenshotImageExport;
    labelKey: string;
    size?: number;
}[] = [
    {
        format: 'png',
        labelKey: 'dialog.screenshot_metadata.export_image.original_png'
    },
    {
        format: 'jpeg',
        labelKey: 'dialog.screenshot_metadata.export_image.original_jpeg'
    },
    ...([3840, 2560, 1920] as const).map((size) => ({
        format: `jpeg${size}` as const,
        labelKey: 'dialog.screenshot_metadata.export_image.long_edge',
        size
    }))
];

export function screenshotImageExports(longEdge: number) {
    return IMAGE_EXPORTS.map((option) => ({
        ...option,
        disabled: longEdge > 0 && (option.size ?? 0) >= longEdge
    }));
}

export function screenshotLongEdge(resolution: string): number {
    return Math.max(...resolution.split('x').map(Number)) || 0;
}

export async function exportScreenshotImage(
    path: string,
    format: ScreenshotImageExport,
    t: TFunction
): Promise<void> {
    const failed = (error: unknown) =>
        toast.add({
            type: 'error',
            title:
                error instanceof Error
                    ? error.message
                    : t('message.image.download_failed')
        });
    try {
        const saved = await commands.appExportScreenshotImage(path, format);
        if (saved) {
            toast.add({
                type: 'success',
                title: t('message.image.downloaded'),
                actionProps: {
                    children: t('dialog.screenshot_metadata.open_folder'),
                    onClick: () => {
                        openFolderAndSelectItem(saved, false).catch(failed);
                    }
                }
            });
        }
    } catch (error) {
        failed(error);
    }
}
