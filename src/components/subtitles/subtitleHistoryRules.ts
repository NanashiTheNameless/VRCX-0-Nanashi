import type {
    SubtitleHistoryRule,
    SubtitleHistoryRuleKind
} from '@/platform/tauri/bindings';

export const KEEP_UNITS = ['never', 'hours', 'days', 'forever'] as const;
export type KeepUnit = (typeof KEEP_UNITS)[number];

/** Hours as saved (0 never saves, null keeps forever) in the largest unit that fits. */
export function splitKeep(hours: number | null): {
    unit: KeepUnit;
    amount: number;
} {
    if (hours === null) return { unit: 'forever', amount: 1 };
    if (hours === 0) return { unit: 'never', amount: 1 };
    return hours % 24 === 0
        ? { unit: 'days', amount: hours / 24 }
        : { unit: 'hours', amount: hours };
}

export function joinKeep(unit: KeepUnit, amount: number): number | null {
    const whole = Math.max(1, Math.round(amount));
    switch (unit) {
        case 'never':
            return 0;
        case 'forever':
            return null;
        case 'days':
            return whole * 24;
        case 'hours':
            return whole;
    }
}

const ID_PATTERNS: Partial<Record<SubtitleHistoryRuleKind, RegExp>> = {
    user: /usr_[0-9a-f-]{36}/i,
    group: /grp_[0-9a-f-]{36}/i,
    world: /wrld_[0-9a-f-]{36}/i
};

/** The ID in a pasted ID or VRChat link, or null when there is none. */
export function parseRuleTarget(
    kind: SubtitleHistoryRuleKind,
    text: string
): string | null {
    return ID_PATTERNS[kind]?.exec(text)?.[0].toLowerCase() ?? null;
}

export function withoutRule(
    rules: SubtitleHistoryRule[],
    kind: SubtitleHistoryRuleKind,
    value: string
): SubtitleHistoryRule[] {
    return rules.filter((rule) => rule.kind !== kind || rule.value !== value);
}

/** Replaces the rule for the same thing, if there is one. */
export function withRule(
    rules: SubtitleHistoryRule[],
    rule: SubtitleHistoryRule
): SubtitleHistoryRule[] {
    const others = withoutRule(rules, rule.kind ?? 'user', rule.value ?? '');
    return [...others, rule];
}
