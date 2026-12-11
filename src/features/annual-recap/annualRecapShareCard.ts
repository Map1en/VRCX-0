import { fetchImageBlob } from '@/components/media/fullscreenImageDownload';
import {
    commands,
    type AnnualRecapClock,
    type AnnualRecapDay
} from '@/platform/tauri/bindings';

import markUrl from '../../../images/brand/VRCX-0.svg?url';
import { calendarDots, clockRays } from './annualRecapModel';

export type ShareCardImage = ImageBitmap | HTMLImageElement;

export type ShareCardTemplate = 'avatar' | 'photo' | 'days';

export type ShareCardStat = { label: string; value: string };

export type ShareCardHero = { value: string; unit: string; note: string };

type ShareCardCalendar = {
    days: AnnualRecapDay[];
    clock: AnnualRecapClock | null;
    peakStartMs: number | null;
};

type ShareCardContent = {
    year: number;
    kicker: string;
    name: string;
    hero: ShareCardHero;
    stats: ShareCardStat[];
    dayStats: ShareCardStat[];
    calendar: ShareCardCalendar;
    worldsLabel: string;
    worlds: string[];
    avatar: ShareCardImage | null;
    photo: ShareCardImage | null;
    mark: CanvasImageSource | null;
};

type ShareCardOptions = {
    template: ShareCardTemplate;
    showName: boolean;
};

const SHARE_CARD_WIDTH = 1920;
const SHARE_CARD_HEIGHT = 1080;
const PADDING = 96;
const BASE = '#121215';
const INK = '#f4f3f7';
const MUTED = 'rgba(244, 243, 247, 0.62)';
const FAINT = 'rgba(244, 243, 247, 0.42)';
const TINT = '#e4f6aa';
const ACCENT = 'rgba(181, 227, 74, 0.2)';
const VIOLET = 'rgba(124, 108, 255, 0.3)';
const WORLD_LIMIT = 3;
const STAT_VALUE_SIZE = 72;

type Context = CanvasRenderingContext2D;
type Font = (weight: number, size: number) => string;

function fitText(context: Context, text: string, maxWidth: number): string {
    if (context.measureText(text).width <= maxWidth) {
        return text;
    }
    let end = text.length;
    while (
        end > 0 &&
        context.measureText(`${text.slice(0, end)}…`).width > maxWidth
    ) {
        end -= 1;
    }
    return `${text.slice(0, end)}…`;
}

function drawCover(
    context: Context,
    image: ShareCardImage,
    x: number,
    y: number,
    width: number,
    height: number
) {
    const scale = Math.max(width / image.width, height / image.height);
    const drawWidth = image.width * scale;
    const drawHeight = image.height * scale;
    context.drawImage(
        image,
        x + (width - drawWidth) / 2,
        y + (height - drawHeight) / 2,
        drawWidth,
        drawHeight
    );
}

function drawCircleImage(
    context: Context,
    image: ShareCardImage | null,
    cx: number,
    cy: number,
    radius: number,
    ring: number,
    ringColor: string
) {
    context.fillStyle = ringColor;
    context.beginPath();
    context.arc(cx, cy, radius + ring, 0, Math.PI * 2);
    context.fill();
    context.save();
    context.beginPath();
    context.arc(cx, cy, radius, 0, Math.PI * 2);
    context.clip();
    context.fillStyle = '#26262e';
    context.fillRect(cx - radius, cy - radius, radius * 2, radius * 2);
    if (image) {
        drawCover(
            context,
            image,
            cx - radius,
            cy - radius,
            radius * 2,
            radius * 2
        );
    }
    context.restore();
}

function drawBackground(context: Context, strength: number) {
    context.fillStyle = BASE;
    context.fillRect(0, 0, SHARE_CARD_WIDTH, SHARE_CARD_HEIGHT);
    context.globalAlpha = strength;
    const wash = context.createLinearGradient(
        0,
        0,
        SHARE_CARD_WIDTH,
        SHARE_CARD_HEIGHT
    );
    wash.addColorStop(0, VIOLET);
    wash.addColorStop(0.55, 'rgba(18, 18, 21, 0)');
    wash.addColorStop(1, ACCENT);
    context.fillStyle = wash;
    context.fillRect(0, 0, SHARE_CARD_WIDTH, SHARE_CARD_HEIGHT);
    context.globalAlpha = 1;
}

function drawText(
    context: Context,
    text: string,
    x: number,
    y: number,
    font: string,
    color: string,
    maxWidth: number
) {
    context.font = font;
    context.fillStyle = color;
    context.fillText(fitText(context, text, maxWidth), x, y);
}

function drawHero(
    context: Context,
    font: Font,
    hero: ShareCardHero,
    x: number,
    y: number,
    size: number,
    maxWidth: number
) {
    context.font = font(900, size);
    context.fillStyle = TINT;
    const value = fitText(context, hero.value, maxWidth);
    context.fillText(value, x, y);
    const valueWidth = context.measureText(value).width;
    drawText(
        context,
        hero.unit,
        x + valueWidth + size * 0.12,
        y,
        font(800, Math.round(size * 0.3)),
        INK,
        maxWidth - valueWidth
    );
    if (hero.note) {
        drawText(
            context,
            hero.note,
            x,
            y + Math.round(size * 0.42),
            font(700, Math.round(size * 0.26)),
            MUTED,
            maxWidth
        );
    }
}

function drawStatRow(
    context: Context,
    font: Font,
    stats: ShareCardStat[],
    x: number,
    y: number,
    width: number
) {
    const column = width / Math.max(1, stats.length);
    const maxWidth = column - 24;
    context.font = font(900, STAT_VALUE_SIZE);
    const widest = Math.max(
        0,
        ...stats.map((stat) => context.measureText(stat.value).width)
    );
    const valueSize =
        widest > maxWidth
            ? Math.floor((STAT_VALUE_SIZE * maxWidth) / widest)
            : STAT_VALUE_SIZE;
    stats.forEach((stat, index) => {
        const left = x + index * column;
        drawText(
            context,
            stat.value,
            left,
            y,
            font(900, valueSize),
            TINT,
            maxWidth
        );
        drawText(
            context,
            stat.label,
            left,
            y + 46,
            font(700, 28),
            MUTED,
            column - 24
        );
    });
}

function drawWorlds(
    context: Context,
    font: Font,
    content: ShareCardContent,
    x: number,
    y: number,
    width: number
) {
    const worlds = content.worlds.slice(0, WORLD_LIMIT);
    if (worlds.length === 0) {
        return;
    }
    context.font = font(700, 28);
    const label = `${content.worldsLabel}  `;
    const labelWidth = context.measureText(label).width;
    drawText(context, label, x, y, font(700, 28), FAINT, width);
    drawText(
        context,
        worlds.join(' · '),
        x + labelWidth,
        y,
        font(700, 30),
        INK,
        width - labelWidth
    );
}

function drawMark(context: Context, font: Font, content: ShareCardContent) {
    const size = 36;
    const y = SHARE_CARD_HEIGHT - 60;
    const label = 'VRCX-0';
    const labelFont = font(800, 23);
    let x = PADDING;
    if (content.mark) {
        context.font = labelFont;
        const ascent = context.measureText(label).actualBoundingBoxAscent;
        context.globalAlpha = 0.75;
        context.drawImage(
            content.mark,
            x,
            y - ascent / 2 - size / 2,
            size,
            size
        );
        context.globalAlpha = 1;
        x += size + 11;
    }
    drawText(context, label, x, y, labelFont, FAINT, 400);
}

function drawAvatarTemplate(
    context: Context,
    font: Font,
    content: ShareCardContent,
    options: ShareCardOptions
) {
    drawBackground(context, 1);
    const glow = context.createRadialGradient(440, 500, 0, 440, 500, 520);
    glow.addColorStop(0, 'rgba(124, 108, 255, 0.35)');
    glow.addColorStop(1, 'rgba(124, 108, 255, 0)');
    context.fillStyle = glow;
    context.fillRect(0, 0, 960, SHARE_CARD_HEIGHT);
    drawCircleImage(
        context,
        content.avatar,
        440,
        500,
        290,
        12,
        'rgba(228, 246, 170, 0.55)'
    );

    const x = 900;
    const width = SHARE_CARD_WIDTH - x - PADDING;
    drawText(context, content.kicker, x, 180, font(700, 34), MUTED, width);
    drawText(context, String(content.year), x, 330, font(900, 150), INK, width);
    if (options.showName && content.name) {
        drawText(context, content.name, x, 410, font(800, 54), INK, width);
    }
    drawHero(context, font, content.hero, x, 610, 150, width);
    drawStatRow(context, font, content.stats, x, 820, width);
    drawWorlds(context, font, content, x, 960, width);
}

function drawPhotoTemplate(
    context: Context,
    font: Font,
    content: ShareCardContent,
    options: ShareCardOptions
) {
    drawBackground(context, 1);
    const photoHeight = 600;
    if (content.photo) {
        context.save();
        context.beginPath();
        context.rect(0, 0, SHARE_CARD_WIDTH, photoHeight);
        context.clip();
        drawCover(context, content.photo, 0, 0, SHARE_CARD_WIDTH, photoHeight);
        context.restore();
    }
    const top = context.createLinearGradient(0, 0, 0, 300);
    top.addColorStop(0, 'rgba(18, 18, 21, 0.7)');
    top.addColorStop(1, 'rgba(18, 18, 21, 0)');
    context.fillStyle = top;
    context.fillRect(0, 0, SHARE_CARD_WIDTH, 300);
    const fade = context.createLinearGradient(
        0,
        photoHeight - 220,
        0,
        photoHeight
    );
    fade.addColorStop(0, 'rgba(18, 18, 21, 0)');
    fade.addColorStop(1, BASE);
    context.fillStyle = fade;
    context.fillRect(0, photoHeight - 220, SHARE_CARD_WIDTH, 220);

    const width = SHARE_CARD_WIDTH - PADDING * 2;
    drawText(context, content.kicker, PADDING, 120, font(700, 34), INK, width);
    drawText(
        context,
        String(content.year),
        PADDING,
        250,
        font(900, 130),
        INK,
        width
    );

    const radius = 120;
    drawCircleImage(
        context,
        content.avatar,
        PADDING + radius,
        photoHeight,
        radius,
        8,
        'rgba(255, 255, 255, 0.92)'
    );
    if (options.showName && content.name) {
        drawText(
            context,
            content.name,
            PADDING + radius * 2 + 40,
            photoHeight + 72,
            font(800, 52),
            INK,
            760
        );
    }
    drawHero(context, font, content.hero, PADDING, 880, 120, 760);
    drawStatRow(
        context,
        font,
        content.stats,
        980,
        840,
        SHARE_CARD_WIDTH - 980 - PADDING
    );
    drawWorlds(
        context,
        font,
        content,
        980,
        960,
        SHARE_CARD_WIDTH - 980 - PADDING
    );
}

function drawCalendar(context: Context, calendar: ShareCardCalendar) {
    const left = 180;
    const top = 340;
    const colGap = 52;
    const rowGap = 33;
    for (const { day, month, col, weight, color } of calendarDots(
        calendar.days
    )) {
        const x = left + col * colGap;
        const y = top + month * rowGap;
        if (weight === null) {
            context.globalAlpha = 0.16;
            context.fillStyle = INK;
            context.beginPath();
            context.arc(x, y, 3, 0, Math.PI * 2);
            context.fill();
            continue;
        }
        const radius = 4 + 14 * weight;
        context.globalAlpha = 1;
        context.fillStyle = color;
        if (day.startMs === calendar.peakStartMs) {
            context.globalAlpha = 0.3;
            context.beginPath();
            context.arc(x, y, radius + 9, 0, Math.PI * 2);
            context.fill();
            context.globalAlpha = 1;
        }
        context.beginPath();
        context.arc(x, y, radius, 0, Math.PI * 2);
        context.fill();
    }
    context.globalAlpha = 1;
}

function drawClock(context: Context, font: Font, calendar: ShareCardCalendar) {
    const clock = calendar.clock;
    if (!clock) {
        return;
    }
    const cx = 400;
    const cy = 868;
    const inner = 44;
    const reach = 100;
    context.lineCap = 'round';
    context.lineWidth = 3.5;
    for (const { angle, reach: share, peak, color } of clockRays(clock)) {
        const length = inner + 4 + reach * share;
        context.globalAlpha = peak ? 1 : 0.55;
        context.strokeStyle = color;
        context.beginPath();
        context.moveTo(
            cx + Math.cos(angle) * inner,
            cy + Math.sin(angle) * inner
        );
        context.lineTo(
            cx + Math.cos(angle) * length,
            cy + Math.sin(angle) * length
        );
        context.stroke();
    }
    context.globalAlpha = 1;
    context.textAlign = 'center';
    drawText(context, '24', cx, cy - inner + 30, font(700, 22), FAINT, 60);
    context.textAlign = 'left';
}

function drawDaysTemplate(
    context: Context,
    font: Font,
    content: ShareCardContent,
    options: ShareCardOptions
) {
    drawBackground(context, 1.2);
    const width = SHARE_CARD_WIDTH - PADDING * 2;
    drawText(
        context,
        content.kicker,
        PADDING,
        140,
        font(700, 34),
        MUTED,
        width
    );
    drawText(
        context,
        String(content.year),
        PADDING,
        250,
        font(900, 96),
        INK,
        width / 2
    );
    const avatarX = SHARE_CARD_WIDTH - PADDING - 66;
    drawCircleImage(
        context,
        content.avatar,
        avatarX,
        190,
        66,
        6,
        'rgba(255, 255, 255, 0.92)'
    );
    if (options.showName && content.name) {
        context.textAlign = 'right';
        drawText(
            context,
            content.name,
            avatarX - 100,
            208,
            font(800, 52),
            INK,
            width / 2 - 200
        );
        context.textAlign = 'left';
    }
    drawCalendar(context, content.calendar);
    drawClock(context, font, content.calendar);
    const x = content.calendar.clock ? 620 : PADDING;
    drawStatRow(
        context,
        font,
        content.dayStats,
        x,
        870,
        SHARE_CARD_WIDTH - x - PADDING
    );
    drawWorlds(context, font, content, x, 990, SHARE_CARD_WIDTH - x - PADDING);
}

export function drawShareCard(
    canvas: HTMLCanvasElement,
    content: ShareCardContent,
    options: ShareCardOptions
) {
    canvas.width = SHARE_CARD_WIDTH;
    canvas.height = SHARE_CARD_HEIGHT;
    const context = canvas.getContext('2d');
    if (!context) {
        return;
    }
    const family = getComputedStyle(document.body).fontFamily || 'sans-serif';
    const font: Font = (weight, size) => `${weight} ${size}px ${family}`;
    context.textBaseline = 'alphabetic';
    if (options.template === 'photo') {
        drawPhotoTemplate(context, font, content, options);
    } else if (options.template === 'days') {
        drawDaysTemplate(context, font, content, options);
    } else {
        drawAvatarTemplate(context, font, content, options);
    }
    drawMark(context, font, content);
}

function base64ToBlob(base64: string): Blob {
    const binary = atob(base64.slice(base64.indexOf(',') + 1));
    const bytes = new Uint8Array(binary.length);
    for (let index = 0; index < binary.length; index += 1) {
        bytes[index] = binary.charCodeAt(index);
    }
    return new Blob([bytes]);
}

export async function loadShareCardImage(source: {
    path?: string;
    url?: string;
}): Promise<ImageBitmap | null> {
    if (source.path) {
        return createImageBitmap(
            base64ToBlob(await commands.appGetFileBase64(source.path))
        );
    }
    if (source.url) {
        return createImageBitmap(await fetchImageBlob(source.url));
    }
    return null;
}

export async function loadShareCardMark(): Promise<HTMLImageElement> {
    const image = new Image();
    image.src = markUrl;
    await image.decode();
    return image;
}

export function shareCardBlob(canvas: HTMLCanvasElement): Promise<Blob> {
    return new Promise((resolve, reject) => {
        canvas.toBlob((blob) => {
            if (blob) {
                resolve(blob);
            } else {
                reject(new Error('Failed to encode the share card'));
            }
        }, 'image/png');
    });
}
