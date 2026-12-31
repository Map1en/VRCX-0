import {
    CopyIcon,
    DownloadIcon,
    EyeIcon,
    FileOutputIcon,
    FolderOpenIcon,
    ImageIcon,
    LinkIcon,
    MaximizeIcon,
    SendIcon,
    Settings2Icon,
    StarIcon,
    Trash2Icon,
    UploadIcon
} from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { cn } from '@/lib/utils';
import type { ScreenshotImageExport } from '@/platform/tauri/bindings';
import { useScreenshotShareStore } from '@/state/screenshotShareStore';
import {
    ContextMenuContent,
    ContextMenuGroup,
    ContextMenuItem,
    ContextMenuLabel,
    ContextMenuSeparator,
    ContextMenuSub,
    ContextMenuSubContent,
    ContextMenuSubTrigger
} from '@/ui/shadcn/context-menu';

import { useScreenshotShareTargets } from '../screenshot-share/useScreenshotShareTargets';
import { screenshotImageExports } from '../screenshotImageExport';

function ScreenshotShareSubmenu({
    onShare,
    onManageTargets
}: {
    onShare: (targetId: string) => void;
    onManageTargets: () => void;
}) {
    const { t } = useTranslation();
    const targets = useScreenshotShareTargets();
    const sending = useScreenshotShareStore((state) => state.sending);

    return (
        <ContextMenuSub disabled={sending}>
            <ContextMenuSubTrigger>
                <SendIcon />
                {t('view.tools.screenshot_share.send')}
            </ContextMenuSubTrigger>
            <ContextMenuSubContent className="w-max max-w-80">
                {targets.length ? (
                    <>
                        <ContextMenuGroup>
                            <ContextMenuLabel>
                                {t('view.tools.screenshot_share.choose_target')}
                            </ContextMenuLabel>
                            {targets.map((target) => (
                                <ContextMenuItem
                                    key={target.id}
                                    disabled={target.invalid}
                                    onClick={() => onShare(target.id)}
                                >
                                    {target.quick ? (
                                        <StarIcon className="fill-current text-amber-400" />
                                    ) : (
                                        <SendIcon />
                                    )}
                                    {target.name}
                                </ContextMenuItem>
                            ))}
                        </ContextMenuGroup>
                        <ContextMenuSeparator />
                    </>
                ) : null}
                <ContextMenuItem onClick={onManageTargets}>
                    <Settings2Icon />
                    {t('view.tools.screenshot_share.manage')}
                </ContextMenuItem>
            </ContextMenuSubContent>
        </ContextMenuSub>
    );
}

function ScreenshotExportSubmenu({
    longEdge,
    onExport
}: {
    longEdge: number;
    onExport: (format: ScreenshotImageExport) => void;
}) {
    const { t } = useTranslation();

    return (
        <ContextMenuSub>
            <ContextMenuSubTrigger>
                <FileOutputIcon />
                {t('dialog.screenshot_metadata.export_image.title')}
            </ContextMenuSubTrigger>
            <ContextMenuSubContent className="w-max max-w-80">
                {screenshotImageExports(longEdge).map((option) => (
                    <ContextMenuItem
                        key={option.format}
                        disabled={option.disabled}
                        onClick={() => onExport(option.format)}
                    >
                        <ImageIcon />
                        {t(option.labelKey, { size: option.size })}
                    </ContextMenuItem>
                ))}
            </ContextMenuSubContent>
        </ContextMenuSub>
    );
}

export function ScreenshotContextMenuContent({
    longEdge,
    readOnly,
    isFavorite,
    canUpload,
    isDeleting,
    onOpenDetails,
    onOpenFullscreen,
    onToggleFavorite,
    onCopyImage,
    onCopyPath,
    onSaveImage,
    onExportImage,
    onOpenPrint,
    onOpenFolder,
    onUpload,
    onShare,
    onManageShareTargets,
    onDeleteMetadata,
    onDeleteFile
}: {
    longEdge: number;
    readOnly: boolean;
    isFavorite: boolean;
    canUpload: boolean;
    isDeleting: boolean;
    onOpenDetails?: () => void;
    onOpenFullscreen?: () => void;
    onToggleFavorite: () => void;
    onCopyImage: () => void;
    onCopyPath: () => void;
    onSaveImage: () => void;
    onExportImage: (format: ScreenshotImageExport) => void;
    onOpenPrint: () => void;
    onOpenFolder: () => void;
    onUpload: () => void;
    onShare: (targetId: string) => void;
    onManageShareTargets: () => void;
    onDeleteMetadata?: () => void;
    onDeleteFile: () => void;
}) {
    const { t } = useTranslation();

    return (
        <ContextMenuContent className="w-max max-w-[calc(100vw-1rem)] min-w-48">
            <ContextMenuGroup>
                {onOpenDetails ? (
                    <ContextMenuItem onClick={onOpenDetails}>
                        <EyeIcon />
                        {t('common.actions.view_details')}
                    </ContextMenuItem>
                ) : null}
                {onOpenFullscreen ? (
                    <ContextMenuItem onClick={onOpenFullscreen}>
                        <MaximizeIcon />
                        {t('dialog.screenshot_metadata.fullscreen')}
                    </ContextMenuItem>
                ) : null}
                <ContextMenuItem onClick={onToggleFavorite}>
                    <StarIcon
                        className={cn(
                            isFavorite && 'fill-current text-amber-400'
                        )}
                    />
                    {t(
                        isFavorite
                            ? 'dialog.screenshot_metadata.unfavorite'
                            : 'dialog.screenshot_metadata.favorite'
                    )}
                </ContextMenuItem>
            </ContextMenuGroup>
            <ContextMenuSeparator />
            <ContextMenuGroup>
                <ContextMenuItem onClick={onCopyImage}>
                    <CopyIcon />
                    {t('dialog.screenshot_metadata.copy_image')}
                </ContextMenuItem>
                <ContextMenuItem onClick={onSaveImage}>
                    <DownloadIcon />
                    {t('dialog.screenshot_metadata.save_image_as')}
                </ContextMenuItem>
                <ScreenshotExportSubmenu
                    longEdge={longEdge}
                    onExport={onExportImage}
                />
                <ContextMenuItem onClick={onOpenPrint}>
                    <ImageIcon />
                    {t('view.tools.screenshot_print.menu')}
                </ContextMenuItem>
            </ContextMenuGroup>
            <ContextMenuSeparator />
            <ContextMenuGroup>
                <ScreenshotShareSubmenu
                    onShare={onShare}
                    onManageTargets={onManageShareTargets}
                />
                <ContextMenuItem disabled={!canUpload} onClick={onUpload}>
                    <UploadIcon />
                    {t('dialog.screenshot_metadata.upload')}
                </ContextMenuItem>
            </ContextMenuGroup>
            <ContextMenuSeparator />
            <ContextMenuGroup>
                <ContextMenuItem onClick={onOpenFolder}>
                    <FolderOpenIcon />
                    {t('dialog.screenshot_metadata.open_folder')}
                </ContextMenuItem>
                <ContextMenuItem onClick={onCopyPath}>
                    <LinkIcon />
                    {t('dialog.screenshot_metadata.copy_path')}
                </ContextMenuItem>
            </ContextMenuGroup>
            {readOnly ? null : (
                <>
                    <ContextMenuSeparator />
                    <ContextMenuGroup>
                        {onDeleteMetadata ? (
                            <ContextMenuItem
                                variant="destructive"
                                disabled={isDeleting}
                                onClick={onDeleteMetadata}
                            >
                                <Trash2Icon />
                                {t(
                                    'dialog.screenshot_metadata.delete_metadata'
                                )}
                            </ContextMenuItem>
                        ) : null}
                        <ContextMenuItem
                            variant="destructive"
                            disabled={isDeleting}
                            onClick={onDeleteFile}
                        >
                            <Trash2Icon />
                            {t('dialog.screenshot_metadata.delete_file')}
                        </ContextMenuItem>
                    </ContextMenuGroup>
                </>
            )}
        </ContextMenuContent>
    );
}
