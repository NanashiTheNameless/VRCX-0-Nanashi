import { describe, expect, it } from 'vitest';

import { joinKeep, parseRuleTarget, splitKeep } from './subtitleHistoryRules';

describe('how long subtitles are kept', () => {
    it('shows saved hours in the largest unit that fits and saves them back', () => {
        expect(splitKeep(168)).toEqual({ unit: 'days', amount: 7 });
        expect(splitKeep(25)).toEqual({ unit: 'hours', amount: 25 });
        for (const hours of [null, 0, 1, 25, 168]) {
            const { unit, amount } = splitKeep(hours);
            expect(joinKeep(unit, amount)).toBe(hours);
        }
    });

    it('never turns a length of time into "do not save"', () => {
        expect(joinKeep('days', 0)).toBe(24);
        expect(joinKeep('hours', 0.2)).toBe(1);
    });
});

describe('what a rule is about', () => {
    const id = '01234567-89ab-cdef-0123-456789abcdef';

    it('finds the ID in links and rejects the wrong kind', () => {
        expect(
            parseRuleTarget('user', `https://vrchat.com/home/user/usr_${id}`)
        ).toBe(`usr_${id}`);
        expect(parseRuleTarget('world', ` WRLD_${id.toUpperCase()} `)).toBe(
            `wrld_${id}`
        );
        expect(parseRuleTarget('group', `usr_${id}`)).toBeNull();
        expect(parseRuleTarget('user', 'Some Name')).toBeNull();
    });
});
