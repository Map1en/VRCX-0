import { utcOffsetMinutes } from '@/features/activity/activityPageModel';
import { commands, type AnnualRecapView } from '@/platform/tauri/bindings';

export function buildAnnualRecap(
    ownerUserId: string,
    nowMs: number,
    regenerate: boolean
): Promise<AnnualRecapView | null> {
    return commands.appAnnualRecapView({
        ownerUserId,
        utcOffsetMinutes: utcOffsetMinutes(),
        nowMs,
        regenerate
    });
}
