export const STAGE_WIDTH = 1280;
const STAGE_HEIGHT = 720;
const STAGE_MARGIN_Y = 72;
const STAGE_MARGIN_X = 200;
const MAX_STAGE_SCALE = 1.4;
const SMALL_STAGE_SCALE = 0.55;
const TITLE_BAR_HEIGHT = 32;

export function stageScaleFor(width: number, height: number): number {
    return Math.min(
        (width - STAGE_MARGIN_X) / STAGE_WIDTH,
        (height - STAGE_MARGIN_Y) / STAGE_HEIGHT,
        MAX_STAGE_SCALE
    );
}

export function isWindowSmallForRecap(): boolean {
    return (
        stageScaleFor(
            window.innerWidth,
            window.innerHeight - TITLE_BAR_HEIGHT
        ) < SMALL_STAGE_SCALE
    );
}
