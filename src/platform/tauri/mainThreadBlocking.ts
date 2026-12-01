const RETAINED_FRAMES = 256;

const frames: { start: number; end: number }[] = [];

export function noteLongAnimationFrame(start: number, duration: number): void {
    frames.push({ start, end: start + duration });
    if (frames.length > RETAINED_FRAMES) {
        frames.shift();
    }
}

export function blockedMsBetween(start: number, end: number): number {
    let blocked = 0;
    for (const frame of frames) {
        blocked += Math.max(
            0,
            Math.min(end, frame.end) - Math.max(start, frame.start)
        );
    }
    return blocked;
}
