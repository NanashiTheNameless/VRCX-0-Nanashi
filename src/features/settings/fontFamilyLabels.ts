import type { TFunction } from 'i18next';

import { isAppFontAvailableLocally } from '@/services/themeService';
import { APP_FONT_FAMILIES } from '@/shared/constants/fonts';

// Fork: fonts marked "(online)" are downloaded from a font CDN when selected.
const fontFamilyNames: Record<string, string> = {
    oxproto: '0xProto (Default)',
    inter: 'Inter (online)',
    noto_sans: 'Noto Sans (online)',
    nunito_sans: 'Nunito Sans (online)',
    ibm_plex_sans: 'IBM Plex Sans (online)',
    jetbrains_mono: 'JetBrains Mono (online)',
    fantasque_sans_mono: 'Fantasque Sans Mono (online)'
};

/** The fonts the Settings dropdown lists; custom fonts open their own dialog. */
export const westernFontDropdownOptions = APP_FONT_FAMILIES.filter(
    (value) => value !== 'custom' && value !== 'system_ui'
);

export function getFontFamilyLabel(t: TFunction, value: string) {
    const fixedName = fontFamilyNames[value];
    if (fixedName) {
        // Fork: an installed copy is used instead of the CDN.
        return fixedName.endsWith(' (online)') &&
            isAppFontAvailableLocally(value)
            ? fixedName.replace(/ \(online\)$/, ' (installed)')
            : fixedName;
    }
    if (value === 'system_ui') {
        return t('view.settings.appearance.appearance.font_family_system_ui');
    }
    if (value === 'custom') {
        return t('view.settings.appearance.appearance.font_family_custom');
    }
    return t('view.settings.appearance.appearance.font_family_geist');
}
