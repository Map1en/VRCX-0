import {
    CheckIcon,
    CopyIcon,
    DownloadIcon,
    FolderOpenIcon,
    ImagesIcon,
    RotateCcwIcon,
    Share2Icon
} from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useNavigate } from 'react-router';

import { commands } from '@/platform/tauri/bindings';
import {
    convertFileUrlToImageUrl,
    openExternalLink,
    userImage
} from '@/services/entityMediaService';
import { openFileSelectorDialog } from '@/services/shellIntegrationService';
import { readFileAsBase64 } from '@/shared/utils/imageUpload';
import { useRuntimeStore } from '@/state/runtimeStore';

import {
    formatRecapCount,
    formatRecapHours,
    formatRecapNumber,
    formatRecapTenths
} from './annualRecapFormat';
import { ANNUAL_RECAP_NS } from './annualRecapI18n';
import { delay } from './AnnualRecapPageKit';
import type { RecapPageProps } from './AnnualRecapPages';
import { useRecapPhotoUrls } from './annualRecapPhotos';
import {
    drawShareCard,
    loadShareCardImage,
    loadShareCardMark,
    shareCardBlob,
    type ShareCardHero,
    type ShareCardImage,
    type ShareCardStat,
    type ShareCardTemplate
} from './annualRecapShareCard';

type Notice = 'saved' | 'failed' | null;
type Flash = { template: ShareCardTemplate; hint: boolean; at: number };

const SCREENSHOT_PAGE = '/tools/screenshot-metadata';
const X_POST_URL = 'https://x.com/intent/post';
const TEMPLATES: ShareCardTemplate[] = ['avatar', 'photo', 'days'];
const CANDIDATE_LIMIT = 60;
const AVATAR_RESOLUTION = 1024;
const FLASH_MS = 4000;
const POST_OPEN_DELAY_MS = 1600;
const PASTE_KEY = navigator.userAgent.includes('Mac') ? '⌘V' : 'Ctrl+V';

function Toggle({
    selected,
    onSelect,
    children
}: {
    selected: boolean;
    onSelect: () => void;
    children: ReactNode;
}) {
    return (
        <button
            type="button"
            className="ar-toggle"
            aria-pressed={selected}
            onClick={onSelect}
        >
            <span className="ar-toggle-box">
                {selected ? <CheckIcon className="size-3" /> : null}
            </span>
            {children}
        </button>
    );
}

async function copyCard(canvas: HTMLCanvasElement) {
    if (!navigator.clipboard?.write || !window.ClipboardItem) {
        throw new Error('Clipboard image write is not available');
    }
    const blob = await shareCardBlob(canvas);
    await navigator.clipboard.write([
        new window.ClipboardItem({ 'image/png': blob })
    ]);
}

function photoCandidates(data: RecapPageProps['data']): string[] {
    const paths = [
        ...data.favoritePhotos.map((photo) => photo.path),
        ...(data.highlightDay?.photos ?? []).map((photo) => photo.path),
        ...data.photoReel.map((photo) => photo.path)
    ];
    return [...new Set(paths)].slice(0, CANDIDATE_LIMIT);
}

function useBitmap(source: {
    path?: string;
    url?: string;
}): ImageBitmap | null {
    const [bitmap, setBitmap] = useState<ImageBitmap | null>(null);
    const { path, url } = source;
    useEffect(() => {
        let active = true;
        setBitmap(null);
        loadShareCardImage({ path, url })
            .then((loaded) => {
                if (active) {
                    setBitmap(loaded);
                }
            })
            .catch((error: unknown) => {
                console.warn('Failed to load a share card image:', error);
            });
        return () => {
            active = false;
        };
    }, [path, url]);
    return bitmap;
}

function usePreviewImage(url: string): HTMLImageElement | null {
    const [image, setImage] = useState<HTMLImageElement | null>(null);
    useEffect(() => {
        setImage(null);
        if (!url) {
            return undefined;
        }
        let active = true;
        const next = new Image();
        next.src = url;
        next.decode()
            .then(() => {
                if (active) {
                    setImage(next);
                }
            })
            .catch((error: unknown) => {
                console.warn('Failed to load a share card preview:', error);
            });
        return () => {
            active = false;
        };
    }, [url]);
    return image;
}

function useMark(): HTMLImageElement | null {
    const [mark, setMark] = useState<HTMLImageElement | null>(null);
    useEffect(() => {
        let active = true;
        loadShareCardMark()
            .then((image) => {
                if (active) {
                    setMark(image);
                }
            })
            .catch((error: unknown) => {
                console.warn('Failed to load the share card mark:', error);
            });
        return () => {
            active = false;
        };
    }, []);
    return mark;
}

function yearMinutes(year: number): number {
    return (
        (new Date(year + 1, 0, 1).getTime() - new Date(year, 0, 1).getTime()) /
        60000
    );
}

export function RecapSummaryPage({
    data,
    worlds,
    photoUrls,
    displayName,
    onReplay,
    onClose
}: RecapPageProps) {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const navigate = useNavigate();
    const canvasRefs = useRef<
        Partial<Record<ShareCardTemplate, HTMLCanvasElement>>
    >({});
    const snapshot = useRuntimeStore((state) => state.auth.currentUserSnapshot);
    const screenshotsReadable = useRuntimeStore(
        (state) => state.hostCapabilities.screenshotCache?.available === true
    );
    const avatarUrl =
        userImage(snapshot, AVATAR_RESOLUTION) ||
        convertFileUrlToImageUrl(
            snapshot?.userIcon || snapshot?.currentAvatarThumbnailImageUrl,
            AVATAR_RESOLUTION
        );
    const candidates = useMemo(() => photoCandidates(data), [data]);
    const [template, setTemplate] = useState<ShareCardTemplate>('avatar');
    const [selectedPath, setSelectedPath] = useState(candidates[0] ?? '');
    const [filePath, setFilePath] = useState('');
    const [showName, setShowName] = useState(true);
    const [showHours, setShowHours] = useState(true);
    const [showWorlds, setShowWorlds] = useState(true);
    const [busy, setBusy] = useState(false);
    const [notice, setNotice] = useState<Notice>(null);
    const [flash, setFlash] = useState<Flash | null>(null);
    const thumbnails = useRecapPhotoUrls(candidates, photoUrls);
    const avatar = useBitmap({ url: avatarUrl });
    const pickedPhoto = useBitmap({ path: filePath });
    const picked = !!filePath && selectedPath === filePath;
    const previewPhoto = usePreviewImage(
        picked ? '' : (thumbnails.get(selectedPath) ?? '')
    );
    const photo = picked ? pickedPhoto : previewPhoto;
    const fullPhotos = useRef(new Map<string, Promise<ImageBitmap | null>>());
    const mark = useMark();

    const hero: ShareCardHero = showHours
        ? {
              value: formatRecapHours(data.totalMinutes),
              unit: t('summary.stat.hours'),
              note: t('hours.share', {
                  percent: formatRecapTenths(
                      (data.totalMinutes / yearMinutes(data.year)) * 100
                  )
              })
          }
        : {
              value: formatRecapNumber(data.worlds.distinctCount),
              unit: t('summary.stat.worlds'),
              note: ''
          };
    const worldsStat = {
        label: t('summary.stat.worlds'),
        value: formatRecapCount(data.worlds.distinctCount)
    };
    const streakStat = {
        label: t('summary.stat.streak'),
        value: formatRecapCount(data.longestStreak?.days ?? 0)
    };
    const peopleStat = {
        label: t('summary.stat.people'),
        value: formatRecapCount(data.people.encountered)
    };
    const daysStat = {
        label: t('summary.stat.days'),
        value: formatRecapCount(data.activeDays)
    };
    const stats: ShareCardStat[] = showHours
        ? [worldsStat, streakStat, peopleStat]
        : [streakStat, daysStat, peopleStat];
    const dayStats: ShareCardStat[] = [
        ...(showHours
            ? [
                  {
                      label: t('summary.stat.hours'),
                      value: formatRecapHours(data.totalMinutes)
                  }
              ]
            : []),
        daysStat,
        streakStat
    ];
    const contentKey = JSON.stringify({
        hero,
        stats,
        dayStats,
        worlds: showWorlds
            ? data.worlds.top
                  .slice(0, 3)
                  .map(
                      (world) =>
                          worlds.get(world.worldId)?.name || world.worldName
                  )
            : []
    });
    const kicker = t('summary.card_kicker');
    const worldsLabel = t('summary.top_worlds');

    const calendar = useMemo(
        () => ({
            days: data.days,
            clock: data.clock,
            peakStartMs: data.highlightDay?.startMs ?? null
        }),
        [data.clock, data.days, data.highlightDay]
    );

    const content = useMemo(
        () => ({
            year: data.year,
            kicker,
            name: displayName,
            worldsLabel,
            avatar,
            mark,
            calendar,
            ...(JSON.parse(contentKey) as {
                hero: ShareCardHero;
                stats: ShareCardStat[];
                dayStats: ShareCardStat[];
                worlds: string[];
            })
        }),
        [
            avatar,
            calendar,
            contentKey,
            data.year,
            displayName,
            kicker,
            mark,
            worldsLabel
        ]
    );

    useEffect(() => {
        for (const key of TEMPLATES) {
            const canvas = canvasRefs.current[key];
            if (canvas) {
                drawShareCard(
                    canvas,
                    { ...content, photo },
                    { template: key, showName }
                );
            }
        }
    }, [content, photo, showName]);

    const exportPhoto = async (): Promise<ShareCardImage | null> => {
        if (template !== 'photo' || !selectedPath) {
            return null;
        }
        let pending = fullPhotos.current.get(selectedPath);
        if (!pending) {
            pending = loadShareCardImage({ path: selectedPath });
            fullPhotos.current.set(selectedPath, pending);
            pending.catch(() => {
                fullPhotos.current.delete(selectedPath);
            });
        }
        return pending;
    };

    useEffect(() => {
        if (!flash) {
            return undefined;
        }
        const timer = globalThis.setTimeout(() => {
            setFlash(null);
        }, FLASH_MS);
        return () => {
            globalThis.clearTimeout(timer);
        };
    }, [flash]);

    const run = async (
        action: (canvas: HTMLCanvasElement) => Promise<Notice>
    ) => {
        if (busy) {
            return;
        }
        setBusy(true);
        setNotice(null);
        try {
            const canvas = document.createElement('canvas');
            drawShareCard(
                canvas,
                { ...content, photo: await exportPhoto() },
                { template, showName }
            );
            setNotice(await action(canvas));
        } catch (error) {
            console.error('Failed to export the share card:', error);
            setNotice('failed');
        } finally {
            setBusy(false);
        }
    };
    const copy = () =>
        run(async (canvas) => {
            await copyCard(canvas);
            setFlash({ template, hint: false, at: Date.now() });
            return null;
        });
    const save = () =>
        run(async (canvas) => {
            const savedPath = await commands.appSaveImageFile(
                `VRCX-0-${data.year}.png`,
                await readFileAsBase64(await shareCardBlob(canvas))
            );
            return savedPath ? 'saved' : null;
        });
    const post = () =>
        run(async (canvas) => {
            await copyCard(canvas);
            setFlash({ template, hint: true, at: Date.now() });
            await new Promise((resolve) => {
                globalThis.setTimeout(resolve, POST_OPEN_DELAY_MS);
            });
            const params = new URLSearchParams({
                text: t('summary.post_text', { year: data.year })
            });
            await openExternalLink(`${X_POST_URL}?${params.toString()}`);
            return null;
        });
    const pickFile = async () => {
        try {
            const path = await openFileSelectorDialog(
                filePath || candidates[0] || '',
                '.png',
                `${t('summary.image_files')}|*.png;*.jpg;*.jpeg;*.webp`
            );
            if (path) {
                setFilePath(path);
                setSelectedPath(path);
            }
        } catch (error) {
            console.error('Failed to pick a share card photo:', error);
        }
    };
    const openScreenshots = () => {
        const firstPhotoPath = data.firstPhoto?.path ?? data.photoReel[0]?.path;
        const params = new URLSearchParams();
        if (firstPhotoPath) {
            params.set('path', firstPhotoPath);
        }
        const query = params.toString();
        navigate(query ? `${SCREENSHOT_PAGE}?${query}` : SCREENSHOT_PAGE);
        onClose();
    };
    const toggles: [
        string,
        boolean,
        (update: (value: boolean) => boolean) => void
    ][] = [
        ['summary.show.name', showName, setShowName],
        ['summary.show.hours', showHours, setShowHours],
        ['summary.show.worlds', showWorlds, setShowWorlds]
    ];

    return (
        <div className="ar-summary">
            {TEMPLATES.map((key, index) => (
                <button
                    key={key}
                    type="button"
                    className="ar-card ar-pop"
                    style={delay(index * 120)}
                    aria-pressed={template === key}
                    aria-label={t(`summary.template.${key}`)}
                    onClick={() => {
                        setTemplate(key);
                    }}
                >
                    <canvas
                        ref={(canvas) => {
                            canvasRefs.current[key] = canvas ?? undefined;
                        }}
                        className="ar-card-canvas"
                    />
                    {flash?.template === key ? (
                        <span
                            className="ar-card-flash"
                            key={flash.at}
                            role="status"
                        >
                            <CheckIcon className="size-8" />
                            <span className="ar-card-flash-title">
                                {t('summary.flash.copied')}
                            </span>
                            {flash.hint ? (
                                <span className="ar-card-flash-hint">
                                    {t('summary.flash.paste_hint', {
                                        key: PASTE_KEY
                                    })}
                                </span>
                            ) : null}
                        </span>
                    ) : null}
                </button>
            ))}
            <div className="ar-summary-panel ar-rise" style={delay(300)}>
                <h2 className="ar-summary-title">{t('summary.title')}</h2>
                <div className="ar-panel-group">
                    <span className="ar-panel-label">
                        {t('summary.option.photo')}
                    </span>
                    <div className="ar-photo-strip">
                        <button
                            type="button"
                            className="ar-photo-thumb"
                            aria-pressed={picked}
                            title={t('summary.pick_file')}
                            aria-label={t('summary.pick_file')}
                            onClick={() => {
                                void pickFile();
                            }}
                        >
                            <FolderOpenIcon className="size-5" />
                        </button>
                        {candidates.map((path) => (
                            <button
                                key={path}
                                type="button"
                                className="ar-photo-thumb"
                                aria-pressed={selectedPath === path}
                                onClick={() => {
                                    setSelectedPath(path);
                                    setTemplate('photo');
                                }}
                            >
                                {thumbnails.get(path) ? (
                                    <img
                                        src={thumbnails.get(path)}
                                        alt=""
                                        draggable={false}
                                    />
                                ) : null}
                            </button>
                        ))}
                    </div>
                </div>
                <div className="ar-panel-group" data-inline>
                    <span className="ar-panel-label">
                        {t('summary.option.show')}
                    </span>
                    {toggles.map(([key, selected, set]) => (
                        <Toggle
                            key={key}
                            selected={selected}
                            onSelect={() => {
                                set((value) => !value);
                            }}
                        >
                            {t(key)}
                        </Toggle>
                    ))}
                </div>
                <div className="ar-actions">
                    <button
                        type="button"
                        className="ar-action"
                        data-primary
                        disabled={busy}
                        onClick={() => {
                            void copy();
                        }}
                    >
                        <CopyIcon className="size-4" />
                        {t('summary.copy')}
                    </button>
                    <button
                        type="button"
                        className="ar-action"
                        disabled={busy}
                        onClick={() => {
                            void save();
                        }}
                    >
                        <DownloadIcon className="size-4" />
                        {t('summary.save')}
                    </button>
                    <button
                        type="button"
                        className="ar-action"
                        disabled={busy}
                        onClick={() => {
                            void post();
                        }}
                    >
                        <Share2Icon className="size-4" />
                        {t('summary.post_x')}
                    </button>
                </div>
                <p className="ar-panel-notice" aria-live="polite">
                    {notice ? t(`summary.notice.${notice}`) : ' '}
                </p>
                <div className="ar-summary-links">
                    <button
                        type="button"
                        className="ar-link"
                        onClick={onReplay}
                    >
                        <RotateCcwIcon className="size-3.5" />
                        {t('summary.replay')}
                    </button>
                    {screenshotsReadable && data.totalScreenshots > 0 ? (
                        <button
                            type="button"
                            className="ar-link"
                            onClick={openScreenshots}
                        >
                            <ImagesIcon className="size-3.5" />
                            {t('summary.screenshots', {
                                count: data.totalScreenshots
                            })}
                        </button>
                    ) : null}
                </div>
            </div>
        </div>
    );
}
