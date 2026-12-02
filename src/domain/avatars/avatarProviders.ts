import providerCatalog from '../../../data/avatar-providers.json';

export const CATALOG_AVATAR_PROVIDERS = providerCatalog;

export function catalogAvatarProvider(value: string) {
    try {
        const url = new URL(value);
        if (url.username || url.password) return undefined;
        return CATALOG_AVATAR_PROVIDERS.find((provider) => {
            const base = new URL(provider.url);
            return (
                url.origin === base.origin &&
                url.pathname.replace(/\/$/, '') === base.pathname
            );
        });
    } catch {
        return undefined;
    }
}

export function normalizeCatalogAvatarProvider(value: string): string {
    const provider = catalogAvatarProvider(value);
    if (!provider) return value;
    const url = new URL(value);
    return url.search || url.hash ? value : provider.url;
}
