import type { AnnualRecapView } from '@/platform/tauri/bindings';

import { peopleClosingKey, type RecapPageKey } from './annualRecapModel';

export const RECAP_HOLD_MS = 5500;
const BRIDGE_MS = 3800;
const REVEAL_MS = 700;
const REMARK_EXTRA_MS = 1000;

export const PILE_START_MS = 900;
const PILE_SPAN_MS = 4600;
const PILE_MAX_STEP_MS = 320;
const PILE_SPREAD_PAUSE_MS = 700;
const PILE_SPREAD_MS = 900;

export const ROOMS_BAR_MS = 900;
export const ROOMS_LEGEND_MS = 1700;
export const ROOMS_CLOSING_MS = 2500;

export const COMPANION_FIRST_MS = 700;
export const COMPANION_SECOND_MS = 1500;
export const COMPANION_OTHERS_MS = 2600;
export const COMPANION_OTHER_STEP_MS = 140;
export const COMPANION_OTHERS_LIMIT = 4;

export const INTRO_LEAVE_MS = 1200;

export const NEW_YEAR_LAST_MS = 2000;
export const DISCOVERY_LAST_MS = 1100;
export const STAY_LAST_MS = 4600;
export const COMEBACK_LAST_MS = 2600;
export const WORLD_RETURN_REMARK_MS = 3400;
export const PEOPLE_CROWDED_MS = 4600;
export const PEOPLE_REMARK_MS = 5400;
export const COMPANION_DAY_REMARK_MS = 3000;
export const REUNION_REMARK_MS = 2400;
export const FRIENDS_REMARK_MS = 4200;

export const HOURS_TILE_LIMIT = 64;
export const HOURS_TILES_SPAN_MS = 2000;
export const HOURS_SCRIM_MS = 2500;
export const HOURS_TITLE_MS = 2900;
export const HOURS_CONTENT_MS = 3300;
export const HOURS_COUNT_MS = 3500;
export const HOURS_COUNT_SPAN_MS = 3800;
export const HOURS_UNTIL_MS = 7500;
export const HOURS_DAYS_MS = 8100;
export const HOURS_FOOT_MS = 8700;

export const CAL_DOT_START_MS = 500;
export const CAL_ROW_STEP_MS = 110;
export const CAL_COL_STEP_MS = 8;
export const CAL_STREAK_MS = 2700;
export const CAL_STREAK_SPAN_MS = 1200;
export const CAL_PEAK_MS = 3300;
export const CAL_RING_MS = 4300;
export const CAL_RAY_STEP_MS = 8;
export const CAL_CLOCK_TEXT_MS = 4700;
export const CAL_REMARK_MS = 5600;

export const TRACK_START_MS = 2800;
export const TRACK_STEP_MS = 700;

export const BAR_START_MS = 1400;
export const BAR_STEP_MS = 260;
const BAR_GROW_MS = 900;
export const PHOTO_MONTH_STEP_MS = 90;
export const PHOTO_STAMP_START_MS = 3800;
export const PHOTO_STAMP_STEP_MS = 1400;

export const GATHERING_CARD_START_MS = 2000;
export const GATHERING_CARD_STEP_MS = 350;

export const FRIEND_DAY_AVATAR_START_MS = 1600;
export const FRIEND_DAY_AVATAR_STEP_MS = 120;

const REEL_START_MS = 700;
const REEL_FIRST_HOLD_MS = 1800;
const REEL_LAST_HOLD_MS = 1200;
const REEL_SLOW_MS = 800;
const REEL_FAST_MS = 140;
const REEL_SPEEDUP = 0.78;

export function pileStepMs(count: number): number {
    return Math.min(PILE_MAX_STEP_MS, PILE_SPAN_MS / Math.max(1, count));
}

export function pileSpreadAtMs(count: number): number {
    return (
        PILE_START_MS +
        pileStepMs(count) * Math.max(0, count - 1) +
        PILE_SPREAD_PAUSE_MS
    );
}

export function reelMarks(count: number, firstHold: boolean): number[] {
    const marks: number[] = [];
    let at = REEL_START_MS + (firstHold ? REEL_FIRST_HOLD_MS : 0);
    for (let photo = 0; photo < count; photo += 1) {
        if (photo > 0) {
            marks.push(Math.round(at));
        }
        at +=
            REEL_FAST_MS +
            (REEL_SLOW_MS - REEL_FAST_MS) * REEL_SPEEDUP ** photo;
    }
    marks.push(Math.round(at + REEL_LAST_HOLD_MS));
    return marks;
}

function settleMs(page: RecapPageKey, data: AnnualRecapView): number {
    const moments = data.moments;
    switch (page) {
        case 'hours':
            return HOURS_FOOT_MS + REVEAL_MS;
        case 'calendar':
            return data.clock
                ? CAL_REMARK_MS + REVEAL_MS + REMARK_EXTRA_MS
                : CAL_PEAK_MS + REVEAL_MS;
        case 'quarters':
            return (
                BAR_START_MS +
                BAR_STEP_MS *
                    Math.max(0, (data.quarters?.quarters.length ?? 1) - 1) +
                BAR_GROW_MS
            );
        case 'newYear':
            return NEW_YEAR_LAST_MS + REVEAL_MS;
        case 'worlds':
            return 4400 + REVEAL_MS;
        case 'discovery':
            return DISCOVERY_LAST_MS + REVEAL_MS;
        case 'worldDay':
            return (
                pileSpreadAtMs(moments.worldDay?.worlds.length ?? 0) +
                PILE_SPREAD_MS +
                400
            );
        case 'stay':
            return STAY_LAST_MS + REVEAL_MS;
        case 'comeback':
            return COMEBACK_LAST_MS + REVEAL_MS;
        case 'worldReturn':
            return WORLD_RETURN_REMARK_MS + REVEAL_MS + REMARK_EXTRA_MS;
        case 'videos':
            return (
                TRACK_START_MS +
                TRACK_STEP_MS *
                    Math.max(0, (data.videos?.top.length ?? 1) - 1) +
                REVEAL_MS
            );
        case 'people':
            return peopleClosingKey(data.people.encountered)
                ? PEOPLE_REMARK_MS + REVEAL_MS + REMARK_EXTRA_MS
                : PEOPLE_CROWDED_MS + REVEAL_MS;
        case 'rooms':
            return ROOMS_CLOSING_MS + REVEAL_MS + REMARK_EXTRA_MS;
        case 'friendDay':
            return (
                FRIEND_DAY_AVATAR_START_MS +
                FRIEND_DAY_AVATAR_STEP_MS *
                    (moments.friendBurst?.people.length ?? 0) +
                REVEAL_MS
            );
        case 'companions':
            return (
                COMPANION_OTHERS_MS +
                200 +
                COMPANION_OTHER_STEP_MS * 3 +
                REVEAL_MS
            );
        case 'companionDay':
            return COMPANION_DAY_REMARK_MS + REVEAL_MS + REMARK_EXTRA_MS;
        case 'reunion':
            return REUNION_REMARK_MS + REVEAL_MS + REMARK_EXTRA_MS;
        case 'gathering':
            return (
                GATHERING_CARD_START_MS +
                GATHERING_CARD_STEP_MS *
                    Math.max(0, moments.gatherings.length - 1) +
                REVEAL_MS +
                600
            );
        case 'friends':
            return FRIENDS_REMARK_MS + REVEAL_MS + REMARK_EXTRA_MS;
        case 'photoStats': {
            const stamps = data.photoMonths?.photos.length ?? 0;
            return stamps > 0
                ? PHOTO_STAMP_START_MS + PHOTO_STAMP_STEP_MS * stamps + 400
                : BAR_START_MS +
                      PHOTO_MONTH_STEP_MS *
                          Math.max(
                              0,
                              (data.photoMonths?.counts.length ?? 1) - 1
                          ) +
                      BAR_GROW_MS;
        }
        case 'reel':
            return (
                (reelMarks(
                    data.photoReel.length,
                    !!data.firstPhoto &&
                        data.photoReel[0]?.path === data.firstPhoto.path
                ).at(-1) ?? REEL_START_MS) +
                500 +
                REVEAL_MS
            );
        case 'intro':
        case 'summary':
        case 'bridgeTravel':
        case 'bridgePeople':
        case 'bridgePhotos':
            return 0;
        default: {
            const unhandled: never = page;
            return unhandled;
        }
    }
}

export function recapPageDurationMs(
    page: RecapPageKey,
    data: AnnualRecapView
): number | null {
    if (page === 'intro' || page === 'summary') {
        return null;
    }
    if (
        page === 'bridgeTravel' ||
        page === 'bridgePeople' ||
        page === 'bridgePhotos'
    ) {
        return BRIDGE_MS;
    }
    return settleMs(page, data) + RECAP_HOLD_MS;
}
