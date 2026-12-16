import { FolderOpenIcon } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { WizardProgress, WizardStep } from '@/components/WizardSteps';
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
    DialogDescription,
    DialogHeader,
    DialogTitle
} from '@/ui/shadcn/dialog';
import {
    Field,
    FieldContent,
    FieldDescription,
    FieldLabel
} from '@/ui/shadcn/field';
import { Progress, ProgressLabel, ProgressValue } from '@/ui/shadcn/progress';
import {
    Select,
    SelectContent,
    SelectGroup,
    SelectItem,
    SelectTrigger,
    SelectValue
} from '@/ui/shadcn/select';
import { Switch } from '@/ui/shadcn/switch';

import { screenshotExternalDirectoryForPath } from '../screenshotExternalDirectories';

const steps = ['setup', 'review', 'writing', 'done'] as const;
type Step = (typeof steps)[number];
const reasons = [
    'noHistory',
    'missingTime',
    'hasPlayers',
    'unknownAuthor',
    'unsupported',
    'damaged'
] as const;
const outcomes = ['failed', 'remaining'] as const;
type CountKey = (typeof reasons)[number] | (typeof outcomes)[number];

function folderName(path: string) {
    return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}

function CountList({
    rows
}: {
    rows: { key: string; label: string; count: number }[];
}) {
    return (
        <ul className="divide-y rounded-lg border text-sm">
            {rows.map((row) => (
                <li
                    key={row.key}
                    className="flex items-center justify-between gap-4 px-3 py-2"
                >
                    <span>{row.label}</span>
                    <span className="text-muted-foreground tabular-nums">
                        {row.count}
                    </span>
                </li>
            ))}
        </ul>
    );
}

export function ScreenshotBackfillDialog({
    tree: galleryTree,
    externalDirectories = []
}: {
    tree?: ScreenshotFolderTree | null;
    externalDirectories?: readonly ScreenshotExternalDirectory[];
}) {
    const { t } = useTranslation();
    const text = (key: string, options?: Record<string, unknown>) =>
        t('dialog.screenshot_metadata.backfill.' + key, options);
    const [open, setOpen] = useState(false);
    const [step, setStep] = useState<Step>('setup');
    const [tree, setTree] = useState(galleryTree);
    const [accounts, setAccounts] = useState<[string, string][]>([]);
    const [account, setAccount] = useState('');
    const [folder, setFolder] = useState('');
    const [picked, setPicked] = useState('');
    const [includeSubfolders, setIncludeSubfolders] = useState(true);
    const [report, setReport] = useState<ScreenshotBackfillReport | null>(null);
    const [progress, setProgress] = useState<ScreenshotBackfillProgress | null>(
        null
    );
    const [busy, setBusy] = useState(false);
    const [checking, setChecking] = useState(false);
    const [stopping, setStopping] = useState(false);
    const [error, setError] = useState('');
    const reportId = report?.id;

    useEffect(() => {
        if (!checking && step !== 'writing') return;
        return subscribeScreenshotBackfillProgress((value) => {
            if (checking || value.id === reportId) setProgress(value);
        });
    }, [checking, step, reportId]);

    async function run(task: () => Promise<void>) {
        setBusy(true);
        setError('');
        try {
            await task();
        } catch (e) {
            setError(String(e));
        } finally {
            setBusy(false);
        }
    }

    function begin() {
        setOpen(true);
        setStep('setup');
        setAccount('');
        setAccounts([]);
        setPicked('');
        setReport(null);
        void run(async () => {
            const currentTree =
                galleryTree ?? (await commands.appGetScreenshotFolderTree());
            setTree(currentTree);
            setFolder(currentTree.rootPath);
            const values = Object.entries(
                await commands.appScreenshotBackfillAccounts()
            ).map(([id, name]): [string, string] => [id, name || id]);
            setAccounts(values);
            if (values.length === 1) setAccount(values[0][0]);
        });
    }

    function browse() {
        void run(async () => {
            const path = await commands.appPickScreenshotBackfillFolder();
            if (!path) return;
            setPicked(path);
            setFolder(path);
        });
    }

    function check() {
        setProgress(null);
        setChecking(true);
        void run(async () => {
            try {
                setReport(
                    await commands.appPreviewScreenshotBackfill(
                        folder,
                        includeSubfolders,
                        account
                    )
                );
                setStep('review');
            } finally {
                setChecking(false);
            }
        });
    }

    async function discardPreview() {
        if (report && step === 'review') {
            await commands.appCancelScreenshotBackfill(report.id);
        }
    }

    function back() {
        void run(async () => {
            await discardPreview();
            setReport(null);
            setStep('setup');
        });
    }

    function write() {
        if (!report) return;
        setProgress(null);
        setStopping(false);
        setStep('writing');
        void run(async () => {
            try {
                setReport(await commands.appRunScreenshotBackfill(report.id));
                setStep('done');
            } catch (e) {
                setReport(null);
                setStep('setup');
                throw e;
            }
        });
    }

    function stop() {
        if (!report) return;
        setStopping(true);
        commands.appCancelScreenshotBackfill(report.id).catch((e) => {
            setStopping(false);
            setError(String(e));
        });
    }

    function close() {
        if (step === 'writing') return;
        void discardPreview().catch(() => undefined);
        setOpen(false);
    }

    const folderItems = [
        ...(tree?.rootPath
            ? [{ value: tree.rootPath, label: text('main') }]
            : []),
        ...externalDirectories.map((directory) => ({
            value: directory.path,
            label: folderName(directory.path) + ' · ' + text('external')
        })),
        ...(picked &&
        picked !== tree?.rootPath &&
        !externalDirectories.some((directory) => directory.path === picked)
            ? [{ value: picked, label: folderName(picked) }]
            : [])
    ];
    const accountItems = accounts.map(([id, name]) => ({
        value: id,
        label: name === id ? id : name + ' · ' + id
    }));
    const outsideLibrary =
        folder === picked ||
        Boolean(
            screenshotExternalDirectoryForPath(folder, externalDirectories)
        );
    const checked = report ? report.eligible + report.skipped : 0;
    const countRows = (keys: readonly CountKey[]) =>
        report
            ? keys
                  .map((key) => ({
                      key,
                      label: text(key),
                      count: report[key]
                  }))
                  .filter((row) => row.count > 0)
            : [];
    const skippedRows = countRows(reasons);
    const outcomeRows = countRows(outcomes);

    return (
        <>
            <Button variant="outline" size="sm" onClick={begin}>
                {text('title')}
            </Button>
            <Dialog
                open={open}
                onOpenChange={(value) => {
                    if (!value) close();
                }}
            >
                <DialogContent
                    showCloseButton={step !== 'writing'}
                    className="flex max-h-[85vh] min-h-0 flex-col gap-0 overflow-hidden p-0 sm:max-w-xl"
                >
                    <DialogHeader className="border-b px-6 py-5">
                        <DialogTitle>{text('title')}</DialogTitle>
                        <DialogDescription>
                            {text('description')}
                        </DialogDescription>
                    </DialogHeader>
                    <div className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-6 py-5">
                        <WizardProgress
                            step={steps.indexOf(step) + 1}
                            total={steps.length}
                            label={text('progress', {
                                current: steps.indexOf(step) + 1,
                                total: steps.length
                            })}
                        />
                        {step === 'setup' && (
                            <WizardStep
                                title={text('setup_title')}
                                description={text('setup_description')}
                                actions={
                                    <>
                                        <Button
                                            variant="outline"
                                            onClick={close}
                                        >
                                            {text('cancel')}
                                        </Button>
                                        <Button
                                            disabled={
                                                busy || !account || !folder
                                            }
                                            onClick={check}
                                        >
                                            {checking
                                                ? text('checking')
                                                : text('check')}
                                        </Button>
                                    </>
                                }
                            >
                                <Field>
                                    <FieldLabel>{text('folder')}</FieldLabel>
                                    <div className="flex min-w-0 gap-2">
                                        <Select<string>
                                            value={folder || null}
                                            items={folderItems}
                                            disabled={busy}
                                            onValueChange={(value) => {
                                                if (value) setFolder(value);
                                            }}
                                        >
                                            <SelectTrigger
                                                className="min-w-0 flex-1"
                                                aria-label={text('folder')}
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
                                        <Button
                                            variant="outline"
                                            disabled={busy}
                                            onClick={browse}
                                        >
                                            <FolderOpenIcon />
                                            {text('browse')}
                                        </Button>
                                    </div>
                                    <FieldDescription className="break-all">
                                        {folder}
                                    </FieldDescription>
                                    {outsideLibrary && (
                                        <FieldDescription className="text-amber-600 dark:text-amber-400">
                                            {text('cloud')}
                                        </FieldDescription>
                                    )}
                                </Field>
                                <Field orientation="horizontal">
                                    <Switch
                                        id="screenshot-backfill-subfolders"
                                        checked={includeSubfolders}
                                        disabled={busy}
                                        onCheckedChange={setIncludeSubfolders}
                                    />
                                    <FieldContent>
                                        <FieldLabel htmlFor="screenshot-backfill-subfolders">
                                            {text('subfolders')}
                                        </FieldLabel>
                                        <FieldDescription>
                                            {text('subfolders_hint')}
                                        </FieldDescription>
                                    </FieldContent>
                                </Field>
                                {accounts.length > 1 ? (
                                    <Field>
                                        <FieldLabel>
                                            {text('account')}
                                        </FieldLabel>
                                        <Select<string>
                                            value={account || null}
                                            items={accountItems}
                                            disabled={busy}
                                            onValueChange={(value) => {
                                                if (value) setAccount(value);
                                            }}
                                        >
                                            <SelectTrigger
                                                className="w-full"
                                                aria-label={text('account')}
                                            >
                                                <SelectValue placeholder="—" />
                                            </SelectTrigger>
                                            <SelectContent>
                                                <SelectGroup>
                                                    {accountItems.map(
                                                        (item) => (
                                                            <SelectItem
                                                                key={item.value}
                                                                value={
                                                                    item.value
                                                                }
                                                            >
                                                                {item.label}
                                                            </SelectItem>
                                                        )
                                                    )}
                                                </SelectGroup>
                                            </SelectContent>
                                        </Select>
                                        <FieldDescription>
                                            {text('author')}
                                        </FieldDescription>
                                    </Field>
                                ) : accounts.length === 1 ? (
                                    <p className="text-muted-foreground text-sm">
                                        {text('author_single', {
                                            name: accounts[0][1]
                                        })}
                                    </p>
                                ) : (
                                    !busy &&
                                    !error && (
                                        <p className="text-muted-foreground text-sm">
                                            {text('none')}
                                        </p>
                                    )
                                )}
                                {checking && (
                                    <Progress
                                        value={
                                            progress
                                                ? (progress.processed /
                                                      Math.max(
                                                          progress.total,
                                                          1
                                                      )) *
                                                  100
                                                : null
                                        }
                                    >
                                        <ProgressLabel className="text-muted-foreground text-sm font-normal">
                                            {text('checking_label')}
                                        </ProgressLabel>
                                        <ProgressValue>
                                            {() =>
                                                progress
                                                    ? `${progress.processed} / ${progress.total}`
                                                    : ''
                                            }
                                        </ProgressValue>
                                    </Progress>
                                )}
                            </WizardStep>
                        )}
                        {step === 'review' && report && (
                            <WizardStep
                                title={
                                    report.eligible > 0
                                        ? text('review_ready', {
                                              count: report.eligible
                                          })
                                        : text('review_none')
                                }
                                description={text('review_checked', {
                                    count: checked
                                })}
                                actions={
                                    <>
                                        <Button
                                            variant="outline"
                                            disabled={busy}
                                            onClick={back}
                                        >
                                            {text('back')}
                                        </Button>
                                        {report.eligible > 0 ? (
                                            <Button
                                                disabled={busy}
                                                onClick={write}
                                            >
                                                {text('write', {
                                                    count: report.eligible
                                                })}
                                            </Button>
                                        ) : (
                                            <Button onClick={close}>
                                                {text('close')}
                                            </Button>
                                        )}
                                    </>
                                }
                            >
                                <p className="text-muted-foreground text-xs break-all">
                                    {report.directory}
                                </p>
                                {skippedRows.length > 0 && (
                                    <div className="flex flex-col gap-2">
                                        <span className="text-sm font-medium">
                                            {text('skipped')}
                                        </span>
                                        <CountList rows={skippedRows} />
                                        {report.noHistory > 0 && (
                                            <p className="text-muted-foreground text-xs leading-relaxed">
                                                {text('historyHint')}
                                            </p>
                                        )}
                                    </div>
                                )}
                                {report.eligible > 0 && (
                                    <p className="bg-muted/50 text-muted-foreground rounded-lg p-3 text-xs leading-relaxed">
                                        {text('privacy')}
                                    </p>
                                )}
                            </WizardStep>
                        )}
                        {step === 'writing' && report && (
                            <WizardStep
                                title={text('writing_title')}
                                description={text('writing_description')}
                                actions={
                                    <Button
                                        variant="outline"
                                        disabled={stopping}
                                        onClick={stop}
                                    >
                                        {stopping
                                            ? text('cancelling')
                                            : text('stop')}
                                    </Button>
                                }
                            >
                                <Progress
                                    value={
                                        progress
                                            ? (progress.processed /
                                                  Math.max(progress.total, 1)) *
                                              100
                                            : 0
                                    }
                                >
                                    <ProgressLabel className="text-muted-foreground text-sm font-normal">
                                        {text('writing_label')}
                                    </ProgressLabel>
                                    <ProgressValue>
                                        {() =>
                                            `${progress?.processed ?? 0} / ${progress?.total ?? report.eligible}`
                                        }
                                    </ProgressValue>
                                </Progress>
                            </WizardStep>
                        )}
                        {step === 'done' && report && (
                            <WizardStep
                                title={
                                    report.written > 0
                                        ? text('done_title', {
                                              count: report.written
                                          })
                                        : text('done_none')
                                }
                                description={text('done_description')}
                                actions={
                                    <Button onClick={close}>
                                        {text('close')}
                                    </Button>
                                }
                            >
                                {outcomeRows.length > 0 && (
                                    <CountList rows={outcomeRows} />
                                )}
                            </WizardStep>
                        )}
                        {error && (
                            <p
                                role="alert"
                                className="text-destructive text-xs break-all"
                            >
                                {error}
                            </p>
                        )}
                    </div>
                </DialogContent>
            </Dialog>
        </>
    );
}
