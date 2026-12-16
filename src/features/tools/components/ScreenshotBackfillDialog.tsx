import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import {
    commands,
    type ScreenshotBackfillProgress,
    type ScreenshotBackfillReport,
    type ScreenshotExternalDirectory,
    type ScreenshotFolderTree
} from '@/platform/tauri/bindings';
import { subscribeScreenshotBackfillProgress } from '@/services/screenshotBackfillService';
import { Button } from '@/ui/shadcn/button';
import {
    Dialog,
    DialogContent,
    DialogFooter,
    DialogHeader,
    DialogTitle
} from '@/ui/shadcn/dialog';
import {
    Select,
    SelectContent,
    SelectGroup,
    SelectItem,
    SelectTrigger,
    SelectValue
} from '@/ui/shadcn/select';

import { screenshotExternalDirectoryForPath } from '../screenshotExternalDirectories';

const reasons = [
    'missingTime',
    'noHistory',
    'hasPlayers',
    'unknownAuthor',
    'unsupported',
    'damaged'
] as const;
const totals = ['written', 'skipped', 'failed', 'remaining'] as const;
const CUSTOM_FOLDER = ':custom';

export function ScreenshotBackfillDialog({
    tree: galleryTree,
    externalDirectories = []
}: {
    tree?: ScreenshotFolderTree | null;
    externalDirectories?: readonly ScreenshotExternalDirectory[];
}) {
    const { t } = useTranslation();
    const label = (key: string) =>
        t('dialog.screenshot_metadata.backfill.' + key);
    const [tree, setTree] = useState(galleryTree);
    const [open, setOpen] = useState(false);
    const [accounts, setAccounts] = useState<[string, string][]>([]);
    const [account, setAccount] = useState('');
    const [folder, setFolder] = useState('');
    const [report, setReport] = useState<ScreenshotBackfillReport | null>(null);
    const [done, setDone] = useState(false);
    const [busy, setBusy] = useState<
        'checking' | 'writing' | 'cancelling' | null
    >(null);
    const [error, setError] = useState('');
    const [progress, setProgress] = useState<ScreenshotBackfillProgress | null>(
        null
    );
    const reportId = report?.id;

    useEffect(() => {
        if (reportId === undefined) return;
        return subscribeScreenshotBackfillProgress((value) => {
            if (value.id === reportId) setProgress(value);
        });
    }, [reportId]);

    const folderItems = [
        ...(tree?.rootPath
            ? [
                  {
                      value: tree.rootPath,
                      label: label('main') + ' · ' + tree.rootPath
                  }
              ]
            : []),
        ...(tree?.folders ?? [])
            .filter((f) => f.path !== tree?.rootPath)
            .map((f) => ({
                value: f.path,
                label: screenshotExternalDirectoryForPath(
                    f.path,
                    externalDirectories
                )
                    ? label('external') + ' · ' + f.path
                    : f.path
            })),
        { value: CUSTOM_FOLDER, label: label('custom') }
    ];
    const accountItems = accounts.map(([id, name]) => ({
        value: id,
        label: name === id ? id : name + ' · ' + id
    }));

    async function begin() {
        setOpen(true);
        setAccount('');
        setAccounts([]);
        setReport(null);
        setDone(false);
        setError('');
        setBusy('checking');
        try {
            const currentTree =
                galleryTree ?? (await commands.appGetScreenshotFolderTree());
            setTree(currentTree);
            setFolder(currentTree.rootPath || CUSTOM_FOLDER);
            const values = Object.entries(
                await commands.appScreenshotBackfillAccounts()
            ).map(([id, name]): [string, string] => [id, name || id]);
            setAccounts(values);
            if (values.length === 1) setAccount(values[0][0]);
        } catch (e) {
            setError(String(e));
        } finally {
            setBusy(null);
        }
    }

    async function preview() {
        setBusy('checking');
        setError('');
        try {
            setReport(
                await commands.appPreviewScreenshotBackfill(
                    folder === CUSTOM_FOLDER ? null : folder,
                    account
                )
            );
        } catch (e) {
            setError(String(e));
        } finally {
            setBusy(null);
        }
    }

    async function write() {
        if (!report) return;
        setBusy('writing');
        setProgress(null);
        setError('');
        try {
            setReport(await commands.appRunScreenshotBackfill(report.id));
            setDone(true);
        } catch (e) {
            setError(String(e));
            setReport(null);
        } finally {
            setBusy(null);
        }
    }

    async function cancel(close: boolean) {
        if (busy && busy !== 'writing') return;
        if (report && !done) {
            if (busy) setBusy('cancelling');
            try {
                await commands.appCancelScreenshotBackfill(report.id);
            } catch (e) {
                setError(String(e));
                if (busy) setBusy('writing');
                return;
            }
        }
        if (!busy) {
            setReport(null);
            if (close) setOpen(false);
        }
    }

    return (
        <>
            <Button variant="outline" size="sm" onClick={begin}>
                {label('title')}
            </Button>
            <Dialog
                open={open}
                onOpenChange={(value) => {
                    if (!value && !busy) void cancel(true);
                }}
            >
                <DialogContent
                    showCloseButton={!busy}
                    className="max-h-[85vh] overflow-y-auto text-sm"
                >
                    <DialogHeader>
                        <DialogTitle>{label('title')}</DialogTitle>
                    </DialogHeader>
                    {error && (
                        <p role="alert" className="text-destructive break-all">
                            {error}
                        </p>
                    )}
                    {!report ? (
                        <>
                            <div className="grid min-w-0 gap-2">
                                {label('folder')}
                                <Select<string>
                                    value={folder}
                                    items={folderItems}
                                    disabled={!!busy}
                                    onValueChange={(value) => {
                                        if (value) setFolder(value);
                                    }}
                                >
                                    <SelectTrigger
                                        className="w-full min-w-0"
                                        aria-label={label('folder')}
                                    >
                                        <SelectValue />
                                    </SelectTrigger>
                                    <SelectContent>
                                        <SelectGroup>
                                            {folderItems.map((item) => (
                                                <SelectItem
                                                    key={item.value}
                                                    value={item.value}
                                                >
                                                    {item.label}
                                                </SelectItem>
                                            ))}
                                        </SelectGroup>
                                    </SelectContent>
                                </Select>
                            </div>
                            {folder !== tree?.rootPath && (
                                <p className="text-amber-600 dark:text-amber-400">
                                    {label('cloud')}
                                </p>
                            )}
                            {accounts.length > 1 ? (
                                <div className="grid gap-2">
                                    {label('account')}
                                    <Select<string>
                                        value={account || null}
                                        items={accountItems}
                                        disabled={!!busy}
                                        onValueChange={(value) => {
                                            if (value) setAccount(value);
                                        }}
                                    >
                                        <SelectTrigger
                                            className="w-full"
                                            aria-label={label('account')}
                                        >
                                            <SelectValue placeholder="—" />
                                        </SelectTrigger>
                                        <SelectContent>
                                            <SelectGroup>
                                                {accountItems.map((item) => (
                                                    <SelectItem
                                                        key={item.value}
                                                        value={item.value}
                                                    >
                                                        {item.label}
                                                    </SelectItem>
                                                ))}
                                            </SelectGroup>
                                        </SelectContent>
                                    </Select>
                                </div>
                            ) : accounts.length === 1 ? (
                                <strong>{accounts[0][1]}</strong>
                            ) : (
                                !busy && !error && <p>{label('none')}</p>
                            )}
                            {accounts.length > 0 && (
                                <p className="text-muted-foreground">
                                    {label('author')}
                                </p>
                            )}
                        </>
                    ) : (
                        <>
                            <p className="text-muted-foreground break-all">
                                {report.directory}
                            </p>
                            <dl className="grid grid-cols-[1fr_auto] gap-2 tabular-nums">
                                {(done
                                    ? totals
                                    : ([
                                          'eligible',
                                          'skipped',
                                          ...reasons
                                      ] as const)
                                ).map((key) => (
                                    <div key={key} className="contents">
                                        <dt>{label(key)}</dt>
                                        <dd>{report[key]}</dd>
                                    </div>
                                ))}
                            </dl>
                            {!done && report.noHistory > 0 && (
                                <p className="text-muted-foreground text-xs">
                                    {label('historyHint')}
                                </p>
                            )}
                            {!done && report.eligible > 0 && (
                                <p className="rounded-md bg-amber-500/10 p-3">
                                    {label('privacy')}
                                </p>
                            )}
                        </>
                    )}
                    {busy && (
                        <p role="status">
                            {label(busy)}
                            {busy !== 'checking' &&
                                progress &&
                                ` ${progress.processed} / ${progress.total}`}
                        </p>
                    )}
                    <DialogFooter>
                        {report && !done && !busy && (
                            <Button
                                variant="outline"
                                onClick={() => cancel(false)}
                            >
                                {label('back')}
                            </Button>
                        )}
                        <Button
                            variant="outline"
                            disabled={
                                busy === 'checking' || busy === 'cancelling'
                            }
                            onClick={() => cancel(true)}
                        >
                            {label(done ? 'close' : 'cancel')}
                        </Button>
                        {!report && (
                            <Button
                                disabled={!account || !!busy}
                                onClick={preview}
                            >
                                {label('preview')}
                            </Button>
                        )}
                        {report && !done && !busy && (
                            <Button disabled={!report.eligible} onClick={write}>
                                {label('write')}
                            </Button>
                        )}
                    </DialogFooter>
                </DialogContent>
            </Dialog>
        </>
    );
}
