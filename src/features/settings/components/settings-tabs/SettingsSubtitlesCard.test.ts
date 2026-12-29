import { describe, expect, it } from 'vitest';

import { parseLanguageList } from './SettingsSubtitlesCard';

describe('subtitle languages to leave untranslated', () => {
    it('trims, lowercases, dedupes and drops empty entries', () => {
        expect(parseLanguageList(' EN, ja,,en , pt-BR')).toEqual([
            'en',
            'ja',
            'pt-br'
        ]);
        expect(parseLanguageList(' , ')).toEqual([]);
    });
});
