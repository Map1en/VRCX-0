import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import {
    commands,
    type ScreenshotBackfillReport,
    type ScreenshotFolderTree
} from '@/platform/tauri/bindings';
import { Button } from '@/ui/shadcn/button';
import {
    Dialog,
    DialogContent,
    DialogFooter,
    DialogHeader,
    DialogTitle
} from '@/ui/shadcn/dialog';

const reasons = [
    'missingTime',
    'noHistory',
    'hasPlayers',
    'unknownAuthor',
    'unsupported',
    'damaged'
] as const;
const totals = ['written', 'skipped', 'failed', 'remaining'] as const;

export function ScreenshotBackfillDialog({
    tree: galleryTree
}: {
    tree?: ScreenshotFolderTree | null;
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
            setFolder(currentTree.rootPath || '');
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
                    folder || null,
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
                            <label className="grid min-w-0 gap-2">
                                {label('folder')}
                                <select
                                    className="bg-background h-9 w-full rounded-md border px-2"
                                    value={folder}
                                    disabled={!!busy}
                                    onChange={(e) => setFolder(e.target.value)}
                                >
                                    {tree?.rootPath && (
                                        <option value={tree.rootPath}>
                                            {label('main')} · {tree.rootPath}
                                        </option>
                                    )}
                                    {tree?.folders
                                        .filter((f) => f.path !== tree.rootPath)
                                        .map((f) => (
                                            <option key={f.path} value={f.path}>
                                                {f.path}
                                            </option>
                                        ))}
                                    <option value="">{label('custom')}</option>
                                </select>
                            </label>
                            {(!folder || folder !== tree?.rootPath) && (
                                <p className="text-amber-600 dark:text-amber-400">
                                    {label('cloud')}
                                </p>
                            )}
                            {accounts.length > 1 ? (
                                <label className="grid gap-2">
                                    {label('account')}
                                    <select
                                        className="bg-background h-9 rounded-md border px-2"
                                        disabled={!!busy}
                                        value={account}
                                        onChange={(e) =>
                                            setAccount(e.target.value)
                                        }
                                    >
                                        <option value="" disabled>
                                            —
                                        </option>
                                        {accounts.map(([id, name]) => (
                                            <option key={id} value={id}>
                                                {name === id
                                                    ? id
                                                    : name + ' · ' + id}
                                            </option>
                                        ))}
                                    </select>
                                </label>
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
                    {busy && <p role="status">{label(busy)}</p>}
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
