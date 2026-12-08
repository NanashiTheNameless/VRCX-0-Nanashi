import { utcOffsetMinutes } from '@/features/activity/activityPageModel';
import { commands, type AnnualRecapView } from '@/platform/tauri/bindings';

export function buildAnnualRecap(
    ownerUserId: string,
    nowMs: number,
    regenerate = false,
    year: number | null = null
): Promise<AnnualRecapView | null> {
    return commands.appAnnualRecapView({
        ownerUserId,
        utcOffsetMinutes: utcOffsetMinutes(),
        nowMs,
        year,
        regenerate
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
        year: null,
        regenerate: false
    });
}
