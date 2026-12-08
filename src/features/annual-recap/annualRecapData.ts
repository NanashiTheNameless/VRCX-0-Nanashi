import { utcOffsetMinutes } from '@/features/activity/activityPageModel';
import { commands, type AnnualRecapView } from '@/platform/tauri/bindings';

export function buildAnnualRecap(
    ownerUserId: string,
    nowMs: number,
    year: number | null = null
): Promise<AnnualRecapView | null> {
    return commands.appAnnualRecapView({
        ownerUserId,
        utcOffsetMinutes: utcOffsetMinutes(),
        nowMs,
        year
    });
}

export function listAnnualRecapYears(
    ownerUserId: string,
    nowMs: number
): Promise<number[]> {
    return commands.appAnnualRecapYears({
        ownerUserId,
        utcOffsetMinutes: utcOffsetMinutes(),
        nowMs,
        year: null
    });
}
