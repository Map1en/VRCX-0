import type {
    AnnualRecapClock,
    AnnualRecapDay,
    AnnualRecapPage,
    AnnualRecapRooms
} from '@/platform/tauri/bindings';

export type RecapPageKey = AnnualRecapPage;

export type RecapShape = 'square' | 'circle' | 'pill' | 'none';

type RecapTheme = {
    shape: RecapShape;
    colors: [string, string, string];
    ink: string;
};

export const RECAP_THEMES: Record<RecapPageKey, RecapTheme> = {
    intro: {
        shape: 'circle',
        colors: ['#7c6cff', '#ff6fb5', '#4fd8c8'],
        ink: '#d6d0ff'
    },
    hours: {
        shape: 'pill',
        colors: ['#35d6c4', '#4d7cff', '#b5e34a'],
        ink: '#a6f2e8'
    },
    calendar: {
        shape: 'none',
        colors: ['#4fd8c8', '#ffd23f', '#ff6461'],
        ink: '#ffe9a8'
    },
    quarters: {
        shape: 'none',
        colors: ['#4fd8c8', '#7c6cff', '#ffd23f'],
        ink: '#b4f0e8'
    },
    bridgeTravel: {
        shape: 'none',
        colors: ['#4d7cff', '#36d6ff', '#7c6cff'],
        ink: '#b8ccff'
    },
    newYear: {
        shape: 'none',
        colors: ['#ffb547', '#ee4f9f', '#7c6cff'],
        ink: '#ffd89e'
    },
    worlds: {
        shape: 'none',
        colors: ['#4d7cff', '#36d6ff', '#b45bff'],
        ink: '#b8ccff'
    },
    discovery: {
        shape: 'none',
        colors: ['#b5e34a', '#36d6ff', '#7c6cff'],
        ink: '#e4f6aa'
    },
    worldDay: {
        shape: 'none',
        colors: ['#36d6ff', '#4d7cff', '#b5e34a'],
        ink: '#b3ecff'
    },
    stay: {
        shape: 'none',
        colors: ['#8a7bff', '#36d6ff', '#ee4f9f'],
        ink: '#d2ccff'
    },
    comeback: {
        shape: 'none',
        colors: ['#36d6ff', '#ffb547', '#8a7bff'],
        ink: '#b3ecff'
    },
    worldReturn: {
        shape: 'none',
        colors: ['#4fd8c8', '#ffb547', '#7c6cff'],
        ink: '#b4f0e8'
    },
    videos: {
        shape: 'none',
        colors: ['#ff6461', '#ffb547', '#7c6cff'],
        ink: '#ffc9c4'
    },
    bridgePeople: {
        shape: 'none',
        colors: ['#ff6fb5', '#ffb547', '#8a7bff'],
        ink: '#ffc6e3'
    },
    people: {
        shape: 'none',
        colors: ['#ff6fb5', '#8a5bff', '#35d6c4'],
        ink: '#ffc6e3'
    },
    rooms: {
        shape: 'square',
        colors: ['#4fd8c8', '#ff9a5c', '#8a5bff'],
        ink: '#b4f0e8'
    },
    friendDay: {
        shape: 'none',
        colors: ['#ff6fb5', '#36d6ff', '#ffd23f'],
        ink: '#ffc6e3'
    },
    companions: {
        shape: 'none',
        colors: ['#ff6fb5', '#ffb547', '#8a7bff'],
        ink: '#ffc6e3'
    },
    companionDay: {
        shape: 'none',
        colors: ['#ffb547', '#ff6fb5', '#ffd23f'],
        ink: '#ffe0a8'
    },
    reunion: {
        shape: 'none',
        colors: ['#ffb547', '#ff6fb5', '#4fd8c8'],
        ink: '#ffe0a8'
    },
    gathering: {
        shape: 'none',
        colors: ['#b45bff', '#35d6c4', '#ff6fb5'],
        ink: '#e2c4ff'
    },
    friends: {
        shape: 'none',
        colors: ['#b5e34a', '#35d6c4', '#ffd23f'],
        ink: '#e4f6aa'
    },
    bridgePhotos: {
        shape: 'none',
        colors: ['#ffd23f', '#ff6461', '#35d6c4'],
        ink: '#fff0a8'
    },
    reel: {
        shape: 'none',
        colors: ['#ffd23f', '#35d6c4', '#ff6461'],
        ink: '#fff0a8'
    },
    photoStats: {
        shape: 'none',
        colors: ['#ffd23f', '#35d6c4', '#ff6461'],
        ink: '#fff0a8'
    },
    summary: {
        shape: 'pill',
        colors: ['#b5e34a', '#7c6cff', '#ff6461'],
        ink: '#e4f6aa'
    }
};

type RecapShapeSpot = {
    x: number;
    y: number;
    size: number;
    turn: number;
};

export const RECAP_SHAPE_SPOTS: RecapShapeSpot[] = [
    { x: -8, y: -14, size: 26, turn: -10 },
    { x: 80, y: 6, size: 16, turn: 12 },
    { x: 68, y: 64, size: 30, turn: -6 },
    { x: 4, y: 74, size: 13, turn: 8 }
];

export function easeOutQuart(t: number): number {
    const clamped = Math.min(1, Math.max(0, t));
    return 1 - (1 - clamped) ** 4;
}

type RoomKind = 'public' | 'friends' | 'invite' | 'group';
export type RoomSegment = { kind: RoomKind; minutes: number; percent: number };

export function roomSegments(rooms: AnnualRecapRooms): RoomSegment[] {
    const entries: [RoomKind, number][] = [
        ['public', rooms.publicMinutes],
        ['friends', rooms.friendsMinutes],
        ['invite', rooms.inviteMinutes],
        ['group', rooms.groupMinutes]
    ];
    const total = entries.reduce((sum, [, minutes]) => sum + minutes, 0);
    return entries
        .filter(([, minutes]) => minutes > 0)
        .map(([kind, minutes]) => ({
            kind,
            minutes,
            percent: Math.round((minutes / Math.max(1, total)) * 100)
        }));
}

export function leadingRoom(segments: RoomSegment[]): RoomSegment | undefined {
    return segments
        .filter((segment) => segment.kind !== 'group')
        .reduce<RoomSegment | undefined>(
            (best, segment) =>
                !best || segment.minutes > best.minutes ? segment : best,
            undefined
        );
}

type ClockMood = 'night' | 'evening' | 'afternoon' | 'morning';

export function clockMood(startHour: number, hours: number): ClockMood {
    const center = (startHour + hours / 2) % 24;
    if (center >= 22 || center < 7) {
        return 'night';
    }
    if (center >= 17) {
        return 'evening';
    }
    return center >= 11 ? 'afternoon' : 'morning';
}

function ringJitter(slot: number): number {
    const noise = Math.sin(slot * 12.9898 + 4.1414) * 43758.5453;
    return 0.45 + 0.75 * (noise - Math.floor(noise));
}

function ringColor(t: number): string {
    return `hsl(${Math.round(330 - t * 170)}, 85%, ${Math.round(55 + t * 10)}%)`;
}

function monthColor(month: number): string {
    const [first, middle, last] = RECAP_THEMES.calendar.colors;
    const t = month / 11;
    const late = t >= 0.5;
    const start = Number.parseInt((late ? middle : first).slice(1), 16);
    const end = Number.parseInt((late ? last : middle).slice(1), 16);
    const mix = late ? t * 2 - 1 : t * 2;
    const channel = (shift: number) =>
        Math.round(
            ((start >> shift) & 255) * (1 - mix) + ((end >> shift) & 255) * mix
        );
    return `rgb(${channel(16)}, ${channel(8)}, ${channel(0)})`;
}

export type CalendarDot = {
    day: AnnualRecapDay;
    month: number;
    col: number;
    weight: number | null;
    color: string;
};

const HALF_DAY_MS = 12 * 60 * 60 * 1000;

export function recapDayDate(dayStartMs: number): Date {
    return new Date(dayStartMs + HALF_DAY_MS);
}

export function calendarDots(days: AnnualRecapDay[]): CalendarDot[] {
    const most = Math.max(1, ...days.map((day) => day.minutes));
    return days.map((day) => {
        const date = recapDayDate(day.startMs);
        const month = date.getMonth();
        return {
            day,
            month,
            col: date.getDate() - 1,
            weight: day.minutes > 0 ? Math.sqrt(day.minutes / most) : null,
            color: monthColor(month)
        };
    });
}

export type ClockRay = {
    angle: number;
    reach: number;
    peak: boolean;
    color: string;
};

export function clockRays(clock: AnnualRecapClock): ClockRay[] {
    const slots = clock.slotMinutes;
    const busiest = Math.max(1, ...slots);
    const perHour = slots.length / 24;
    return slots.map((minutes, slot) => ({
        angle: (slot / slots.length) * Math.PI * 2 - Math.PI / 2,
        reach: Math.min(1, (minutes / busiest) ** 0.8 * ringJitter(slot)),
        peak:
            (Math.floor(slot / perHour) - clock.peakStartHour + 24) % 24 <
            clock.peakHours,
        color: ringColor(slot / slots.length)
    }));
}

export const EXPLORER_WORLD_COUNT = 500;

export function peopleClosingKey(encountered: number): string | null {
    if (encountered >= 20000) {
        return 'people.social';
    }
    return encountered >= 10000 ? 'people.outgoing' : null;
}
