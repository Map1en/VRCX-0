import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import {
    commands,
    type ScreenshotExternalDirectory,
    type ScreenshotExternalDirectoryChange
} from '@/platform/tauri/bindings';
import { Badge } from '@/ui/shadcn/badge';
import { Button } from '@/ui/shadcn/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
    DialogTrigger
} from '@/ui/shadcn/dialog';

const strings = 'dialog.screenshot_metadata.external_directories';

export function ScreenshotExternalDirectoriesDialog({
    directories,
    scanRunning,
    onChange
}: {
    directories: readonly ScreenshotExternalDirectory[];
    scanRunning: boolean;
    onChange: () => Promise<void>;
}) {
    const { t } = useTranslation();
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState('');

    async function update(
        operation: () => Promise<ScreenshotExternalDirectoryChange | null>
    ) {
        setBusy(true);
        setError('');
        try {
            const result = await operation();
            if (result === 'updated') {
                await onChange();
            } else if (result) {
                const message = {
                    overlaps: 'overlaps',
                    unavailable: 'unavailable',
                    scanRunning: 'scan_running'
                }[result];
                setError(t(strings + '.' + message));
            }
        } catch {
            setError(t(strings + '.failed'));
        } finally {
            setBusy(false);
        }
    }

    return (
        <Dialog
            onOpenChange={(open) => {
                if (open) setError('');
            }}
        >
            <DialogTrigger
                render={<Button type="button" size="sm" variant="outline" />}
            >
                {t(strings + '.title')}
            </DialogTrigger>
            <DialogContent className="sm:max-w-lg">
                <DialogHeader>
                    <DialogTitle>{t(strings + '.title')}</DialogTitle>
                    <DialogDescription>
                        {t(strings + '.on_demand_hint')}
                    </DialogDescription>
                </DialogHeader>
                {directories.length ? (
                    <ul className="grid max-h-[45vh] gap-2 overflow-y-auto">
                        {directories.map((directory) => (
                            <li
                                key={directory.path}
                                className="flex items-center gap-2 rounded-md border p-2"
                            >
                                <span className="min-w-0 flex-1 text-sm wrap-anywhere">
                                    {directory.path}
                                </span>
                                {directory.overlapsPrimary ? (
                                    <Badge variant="outline">
                                        {t(strings + '.overlaps_primary')}
                                    </Badge>
                                ) : directory.online ? null : (
                                    <Badge variant="outline">
                                        {t(strings + '.offline')}
                                    </Badge>
                                )}
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="sm"
                                    disabled={busy}
                                    aria-label={t(
                                        strings + '.remove_directory',
                                        { path: directory.path }
                                    )}
                                    onClick={() =>
                                        void update(() =>
                                            commands.appRemoveScreenshotExternalDirectory(
                                                directory.path
                                            )
                                        )
                                    }
                                >
                                    {t(strings + '.remove')}
                                </Button>
                            </li>
                        ))}
                    </ul>
                ) : null}
                {error ? (
                    <p role="alert" className="text-destructive text-sm">
                        {error}
                    </p>
                ) : null}
                <DialogFooter>
                    {scanRunning ? (
                        <p
                            role="status"
                            className="text-muted-foreground text-sm"
                        >
                            {t(strings + '.scan_running')}
                        </p>
                    ) : null}
                    <Button
                        type="button"
                        disabled={busy || scanRunning}
                        onClick={() =>
                            void update(() =>
                                commands.appAddScreenshotExternalDirectory()
                            )
                        }
                    >
                        {t(strings + '.add')}
                    </Button>
                </DialogFooter>
            </DialogContent>
        </Dialog>
    );
}
