import { describe, expect, it } from 'vitest';

import {
    entityHref,
    parseEntityHref,
    parseSettingHref,
    settingHref
} from './entityLinks';

describe('entity links', () => {
    it('builds links with the fork scheme and reads them back', () => {
        const href = entityHref('user', 'usr_a');
        expect(href).toBe('vrcx-0-nanashi://user/open?id=usr_a');
        expect(parseEntityHref(href)).toEqual({ kind: 'user', id: 'usr_a' });
    });

    it('builds settings links and rejects anything else', () => {
        const href = settingHref('system.window.linux-rendering');
        expect(href).toBe(
            'vrcx-0-nanashi://settings/open?id=system.window.linux-rendering'
        );
        expect(parseSettingHref(href)).toBe('system.window.linux-rendering');
        expect(parseSettingHref(entityHref('user', 'usr_a'))).toBeNull();
        expect(
            parseSettingHref('https://example.com/settings/open?id=x')
        ).toBeNull();
        expect(
            parseSettingHref('vrcx-0-nanashi://settings/open?id=a&b=c')
        ).toBeNull();
    });

    it('still reads links saved with the older vrcx-0:// scheme', () => {
        expect(parseEntityHref('vrcx-0://world/open?id=wrld_p')).toEqual({
            kind: 'world',
            id: 'wrld_p'
        });
        expect(
            parseEntityHref('https://example.com/user/open?id=x')
        ).toBeNull();
    });
});
