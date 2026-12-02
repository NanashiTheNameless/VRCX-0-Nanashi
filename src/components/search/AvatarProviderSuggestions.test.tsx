// @vitest-environment jsdom
import { fireEvent, render, screen, cleanup } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { OPTIONAL_AVATAR_PROVIDERS } from '@/domain/avatars/avatarProviders';

import { AvatarProviderSuggestions } from './AvatarProviderSuggestions';

vi.mock('react-i18next', () => ({
    useTranslation: () => ({
        t: (key: string, values?: { name: string }) =>
            values ? `Add ${values.name}` : key
    })
}));
afterEach(cleanup);

describe('AvatarProviderSuggestions', () => {
    it('makes no selection or request until the user adds a provider', () => {
        const add = vi.fn();
        render(<AvatarProviderSuggestions providerList={[]} onAdd={add} />);
        expect(add).not.toHaveBeenCalled();
        expect(screen.getAllByRole('button')).toHaveLength(3);
        fireEvent.click(
            screen.getByRole('button', { name: 'Add AviSeek (VRChat Legends)' })
        );
        expect(add).toHaveBeenCalledExactlyOnceWith(
            OPTIONAL_AVATAR_PROVIDERS[0].url
        );
    });

    it('does not suggest a configured endpoint again, including aliases with a trailing slash or query', () => {
        render(
            <AvatarProviderSuggestions
                providerList={OPTIONAL_AVATAR_PROVIDERS.map(
                    (provider) => provider.url + '/?n=5'
                )}
                onAdd={vi.fn()}
            />
        );
        expect(screen.queryByRole('button')).toBeNull();
    });
});
