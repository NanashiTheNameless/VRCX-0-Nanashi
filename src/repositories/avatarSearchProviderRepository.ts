import {
    CATALOG_AVATAR_PROVIDERS,
    normalizeCatalogAvatarProvider,
    catalogAvatarProvider
} from '@/domain/avatars/avatarProviders';
import { commands } from '@/platform/tauri/bindings';
import { recordErrorLog } from '@/services/errorLogService';
import { AVTRDB_AVATAR_SEARCH_URL } from '@/shared/constants/link';
import { isUserId } from '@/shared/constants/vrchatIds';
import { publishPreferenceChanged } from '@/shared/events/preferenceEvents';
import { isAvatarSearchQueryLongEnough } from '@/shared/utils/avatarSearchQuery';
import { safeJsonParse } from '@/shared/utils/json';
import { isRecord } from '@/shared/utils/record';

import avatarProfileRepository from './avatarProfileRepository';
import type { AvatarProfileRecord } from './avatarProfileRepository';
import configRepository from './configRepository';

export type AvatarSearchProviderConfig = {
    enabled: boolean;
    providerList: string[];
    selectedProvider: string;
    /** Providers the user switched off; every other provider is searched. */
    disabledProviders: string[];
    /** `providerList` minus `disabledProviders`, in list order. */
    activeProviders: string[];
};

type ProviderItem = Record<string, unknown>;

type AvatarSearchProviderResult = {
    avatars: AvatarProfileRecord[];
    provider: string;
    query: string;
    status: number;
};

interface SaveConfigInput {
    enabled: boolean;
    providerList: string[];
    selectedProvider?: string;
}

interface SearchInput {
    /** Search a single provider (legacy callers). */
    provider?: string;
    /** Search these providers in parallel and merge duplicate avatars. */
    providers?: readonly string[];
    query: string;
    signal?: AbortSignal;
    onResults?: (avatars: AvatarProfileRecord[]) => void;
}

export class AvatarProviderHttpError extends Error {
    constructor(
        readonly status: number,
        readonly blocked: boolean
    ) {
        super(`Avatar search failed (${status})`);
        this.name = 'AvatarProviderHttpError';
    }
}

const AVTRDB_PROVIDER = AVTRDB_AVATAR_SEARCH_URL;
const VRCDB_PROVIDER = 'https://vrcx.vrcdb.com/avatars/Avatar/VRCX';
const VRCNDB_PROVIDER = 'https://db.vrcnext.com/api/vrcx';
/**
 * Built-in providers: always in the list and cannot be removed or edited,
 * only switched off.
 */
const DEFAULT_PROVIDERS = [
    VRCDB_PROVIDER,
    AVTRDB_PROVIDER,
    VRCNDB_PROVIDER,
    ...CATALOG_AVATAR_PROVIDERS.map((provider) => provider.url)
];

export function isDefaultAvatarProvider(provider: string): boolean {
    return DEFAULT_PROVIDERS.includes(normalizeString(provider));
}

/**
 * `providers` with any missing built-in provider appended, so the user's order
 * and primary provider stay as they are.
 */
function withDefaultProviders(providers: readonly string[]): string[] {
    const configured = new Set(providers.map(providerKey));
    return [
        ...providers,
        ...DEFAULT_PROVIDERS.filter(
            (provider) => !configured.has(providerKey(provider))
        )
    ];
}
const DISABLED_PROVIDERS_KEY = 'VRCX_0_Nanashi_avatarSearchDisabledProviders';
const AVATAR_SEARCH_PROVIDER_PREFERENCE_KEYS = [
    'avatarRemoteDatabase',
    'VRCX_avatarRemoteDatabaseProviderList',
    'VRCX_avatarRemoteDatabaseProvider',
    DISABLED_PROVIDERS_KEY
];
const LEGACY_PROVIDER_URLS = new Map<string, string | null>([
    ['https://avtr.just-h.party/vrcx_search.php', null],
    ['https://api.avtrdb.com/v1/avatar/search/vrcx', AVTRDB_PROVIDER],
    ['https://api.avtrdb.com/v2/avatar/search/vrcx', AVTRDB_PROVIDER]
]);

function normalizeString(value: unknown): string {
    return typeof value === 'string' ? value.trim() : '';
}

function pick(value: unknown, ...keys: string[]): unknown {
    if (!isRecord(value)) {
        return undefined;
    }

    for (const key of keys) {
        if (value[key] !== undefined && value[key] !== null) {
            return value[key];
        }
    }

    return undefined;
}

function providerKey(provider: string): string {
    return catalogAvatarProvider(provider)?.url ?? provider;
}

function configuredDisabledProviders(
    providers: readonly string[],
    disabled: readonly string[]
): string[] {
    const keys = new Set(disabled.map(providerKey));
    return providers.filter((provider) => keys.has(providerKey(provider)));
}

function selectedProviderEntry(
    providers: readonly string[],
    selected: string
): string {
    return (
        providers.find(
            (provider) => providerKey(provider) === providerKey(selected)
        ) ??
        providers[0] ??
        ''
    );
}

function normalizeProviderList(values: unknown): string[] {
    if (!Array.isArray(values)) {
        return [...DEFAULT_PROVIDERS];
    }

    const providers: string[] = [];
    for (const rawValue of values) {
        const value = normalizeCatalogAvatarProvider(normalizeString(rawValue));
        if (!value) {
            continue;
        }

        if (LEGACY_PROVIDER_URLS.has(value)) {
            const replacement = LEGACY_PROVIDER_URLS.get(value);
            if (replacement) {
                providers.push(replacement);
            }
            continue;
        }

        providers.push(value);
    }

    const seen = new Set<string>();
    return providers.filter((provider) => {
        const key = providerKey(provider);
        if (seen.has(key)) return false;
        seen.add(key);
        return true;
    });
}

function buildProviderSearchUrl(providerUrl: string, query: string): string {
    const url = new URL(providerUrl);
    const provider = catalogAvatarProvider(providerUrl);
    const authorSearch = provider && isUserId(query);
    if (provider) {
        for (const key of ['search', 'authorId', 'fileId', 'n', 'limit']) {
            url.searchParams.delete(key);
        }
    }
    url.searchParams.set(authorSearch ? 'authorId' : 'search', query);
    url.searchParams.set(
        provider?.limitParameter ?? 'n',
        String(provider?.maxResults ?? 5000)
    );
    return url.toString();
}

function publishAvatarSearchProviderConfig(
    config: AvatarSearchProviderConfig
): void {
    publishPreferenceChanged('VRCX_avatarRemoteDatabaseProviderList', config);
}

function normalizeAvatarProviderItem(
    avatar: ProviderItem
): AvatarProfileRecord {
    const normalized = avatarProfileRepository.normalize({
        ...avatar,
        id: pick(avatar, 'id', 'Id', '_id', 'avatarId', 'AvatarId'),
        name: pick(avatar, 'name', 'Name', 'avatarName', 'AvatarName'),
        description: pick(avatar, 'description', 'Description'),
        authorId: pick(avatar, 'authorId', 'AuthorId', 'author_id'),
        authorName: pick(avatar, 'authorName', 'AuthorName', 'author_name'),
        imageUrl:
            pick(avatar, 'imageUrl', 'ImageUrl', 'image_url') ||
            pick(
                avatar,
                'thumbnailImageUrl',
                'ThumbnailImageUrl',
                'thumbnail_image_url'
            ),
        thumbnailImageUrl: pick(
            avatar,
            'thumbnailImageUrl',
            'ThumbnailImageUrl',
            'thumbnail_image_url'
        ),
        created_at: pick(avatar, 'created_at', 'createdAt', 'CreatedAt'),
        updated_at: pick(avatar, 'updated_at', 'updatedAt', 'UpdatedAt'),
        releaseStatus:
            pick(avatar, 'releaseStatus', 'ReleaseStatus', 'release_status') ||
            'public'
    });

    return {
        ...normalized,
        created_at: normalized.created_at || '0001-01-01T00:00:00.0000000Z',
        updated_at: normalized.updated_at || '0001-01-01T00:00:00.0000000Z',
        releaseStatus: normalized.releaseStatus || 'public'
    };
}

async function getConfig(): Promise<AvatarSearchProviderConfig> {
    const [
        enabled,
        providerListValue,
        rawSelectedProviderValue,
        hasProviderList,
        disabledProvidersValue
    ] = await Promise.all([
        configRepository.getBool('avatarRemoteDatabase', true),
        configRepository.getString(
            'VRCX_avatarRemoteDatabaseProviderList',
            JSON.stringify(DEFAULT_PROVIDERS)
        ),
        configRepository.getString('VRCX_avatarRemoteDatabaseProvider', ''),
        configRepository.has('VRCX_avatarRemoteDatabaseProviderList'),
        configRepository.getString(DISABLED_PROVIDERS_KEY, '[]')
    ]);
    const selectedProviderValue = normalizeCatalogAvatarProvider(
        normalizeString(rawSelectedProviderValue)
    );

    let parsedProviderList: unknown = safeJsonParse(
        String(providerListValue ?? '')
    );
    let parsedProviders = Array.isArray(parsedProviderList)
        ? parsedProviderList
        : [...DEFAULT_PROVIDERS];
    parsedProviders = withDefaultProviders(parsedProviders);

    if (
        selectedProviderValue &&
        !parsedProviders.includes(selectedProviderValue)
    ) {
        parsedProviders = [...parsedProviders, selectedProviderValue];
    }

    const providerList = normalizeProviderList(parsedProviders);
    if (
        !hasProviderList ||
        JSON.stringify(providerList) !== JSON.stringify(parsedProviderList)
    ) {
        await configRepository.setString(
            'VRCX_avatarRemoteDatabaseProviderList',
            JSON.stringify(providerList)
        );
    }

    const selectedProvider = selectedProviderEntry(
        providerList,
        selectedProviderValue
    );

    return withActiveProviders({
        enabled: Boolean(enabled) && providerList.length > 0,
        providerList,
        selectedProvider,
        disabledProviders: parseDisabledProviders(disabledProvidersValue)
    });
}

function parseDisabledProviders(value: unknown): string[] {
    const parsed: unknown = safeJsonParse(String(value ?? ''));
    return Array.isArray(parsed)
        ? Array.from(
              new Set(
                  parsed
                      .map((entry) =>
                          normalizeCatalogAvatarProvider(normalizeString(entry))
                      )
                      .filter(Boolean)
              )
          )
        : [];
}

function withActiveProviders(
    config: Omit<AvatarSearchProviderConfig, 'activeProviders'>
): AvatarSearchProviderConfig {
    const disabledProviders = configuredDisabledProviders(
        config.providerList,
        config.disabledProviders
    );
    return {
        ...config,
        disabledProviders,
        activeProviders: config.providerList.filter(
            (provider) => !disabledProviders.includes(provider)
        )
    };
}

async function setProviderEnabled(
    provider: string,
    enabled: boolean
): Promise<AvatarSearchProviderConfig> {
    const normalizedProvider = normalizeCatalogAvatarProvider(
        normalizeString(provider)
    );
    const current = parseDisabledProviders(
        await configRepository.getString(DISABLED_PROVIDERS_KEY, '[]')
    );
    const next = enabled
        ? current.filter(
              (entry) => providerKey(entry) !== providerKey(normalizedProvider)
          )
        : Array.from(new Set([...current, normalizedProvider]));
    await configRepository.setString(
        DISABLED_PROVIDERS_KEY,
        JSON.stringify(next.filter(Boolean))
    );
    publishPreferenceChanged(DISABLED_PROVIDERS_KEY, next);
    return getConfig();
}

async function saveConfig({
    enabled,
    providerList,
    selectedProvider = ''
}: SaveConfigInput): Promise<AvatarSearchProviderConfig> {
    const normalizedProviderList = normalizeProviderList(
        withDefaultProviders(normalizeProviderList(providerList))
    );
    const persistedSelectedProvider = normalizeCatalogAvatarProvider(
        normalizeString(selectedProvider) ||
            normalizeString(
                await configRepository.getString(
                    'VRCX_avatarRemoteDatabaseProvider',
                    ''
                )
            )
    );
    const resolvedSelectedProvider = selectedProviderEntry(
        normalizedProviderList,
        persistedSelectedProvider
    );
    // Removing a provider also forgets that it was switched off, so adding it
    // back later starts enabled.
    const disabledProviders = configuredDisabledProviders(
        normalizedProviderList,
        parseDisabledProviders(
            await configRepository.getString(DISABLED_PROVIDERS_KEY, '[]')
        )
    );
    await configRepository.setMany([
        [
            'VRCX_avatarRemoteDatabaseProviderList',
            JSON.stringify(normalizedProviderList)
        ],
        [
            'VRCX_avatarRemoteDatabase',
            Boolean(enabled) && normalizedProviderList.length > 0
                ? 'true'
                : 'false'
        ],
        ['VRCX_avatarRemoteDatabaseProvider', resolvedSelectedProvider],
        [DISABLED_PROVIDERS_KEY, JSON.stringify(disabledProviders)]
    ]);

    const savedConfig = withActiveProviders({
        enabled: Boolean(enabled) && normalizedProviderList.length > 0,
        providerList: normalizedProviderList,
        selectedProvider: resolvedSelectedProvider,
        disabledProviders
    });
    publishAvatarSearchProviderConfig(savedConfig);
    return savedConfig;
}

async function saveSelectedProvider(provider: string): Promise<string> {
    const normalizedProvider = normalizeCatalogAvatarProvider(
        normalizeString(provider)
    );
    if (!normalizedProvider) {
        return '';
    }
    await configRepository.setString(
        'VRCX_avatarRemoteDatabaseProvider',
        normalizedProvider
    );
    publishPreferenceChanged(
        'VRCX_avatarRemoteDatabaseProvider',
        normalizedProvider
    );
    return normalizedProvider;
}

async function requestAvatarProvider(url: string, signal?: AbortSignal) {
    signal?.throwIfAborted();
    // This ID stays inside the app's IPC; it is never sent to a provider.
    const requestId = crypto.randomUUID();
    let timeout: ReturnType<typeof setTimeout> | undefined;
    let abort: (() => void) | undefined;
    try {
        const canceled = new Promise<never>((_, reject) => {
            const cancel = (reason: unknown) => {
                void commands
                    .appExternalApiAvatarSearchCancel(requestId)
                    .catch(() => {});
                reject(reason);
            };
            abort = () => cancel(signal?.reason);
            signal?.addEventListener('abort', abort, { once: true });
            timeout = setTimeout(
                () =>
                    cancel(
                        new Error(
                            'Avatar provider request timed out after 15 seconds.'
                        )
                    ),
                15_000
            );
        });
        return await Promise.race([
            commands.appExternalApiAvatarSearchGet({ url, requestId }),
            canceled
        ]);
    } finally {
        clearTimeout(timeout);
        if (abort) signal?.removeEventListener('abort', abort);
    }
}

async function searchProvider(
    provider: string,
    query: string,
    signal?: AbortSignal
): Promise<AvatarSearchProviderResult> {
    const normalizedProvider = normalizeCatalogAvatarProvider(
        normalizeString(provider)
    );
    const normalizedQuery = normalizeString(query);
    if (!normalizedProvider) {
        throw new Error('Avatar provider is not configured.');
    }
    if (!isAvatarSearchQueryLongEnough(normalizedQuery)) {
        throw new Error(
            'Avatar search requires at least 3 English characters or equivalent.'
        );
    }

    const response = await requestAvatarProvider(
        buildProviderSearchUrl(normalizedProvider, normalizedQuery),
        signal
    );
    if (response.status !== 200) {
        throw new AvatarProviderHttpError(
            response.status,
            response.serverBlocked
        );
    }
    if (!response.avatars) {
        throw new Error('Avatar provider returned an unsupported response.');
    }

    const avatars = new Map<string, AvatarProfileRecord>();
    for (const item of response.avatars) {
        const avatar = normalizeAvatarProviderItem(isRecord(item) ? item : {});
        if (avatar.id) {
            const existing = avatars.get(avatar.id);
            avatars.set(
                avatar.id,
                existing
                    ? (mergeProviderMetadata(
                          existing,
                          avatar
                      ) as AvatarProfileRecord)
                    : avatar
            );
        }
    }

    return {
        avatars: Array.from(avatars.values()),
        provider: normalizedProvider,
        query: normalizedQuery,
        status: response.status
    };
}

function isBlank(value: unknown): boolean {
    return (
        value === undefined ||
        value === null ||
        (typeof value === 'string' && value.trim() === '') ||
        (Array.isArray(value) && value.length === 0) ||
        value === '0001-01-01T00:00:00.0000000Z'
    );
}

function mergeProviderMetadata(primary: unknown, secondary: unknown): unknown {
    if (isBlank(primary)) return secondary;
    if (Array.isArray(primary) && Array.isArray(secondary)) {
        const seen = new Set<string | undefined>();
        return [...primary, ...secondary].filter((entry) => {
            const key = JSON.stringify(entry);
            if (seen.has(key)) return false;
            seen.add(key);
            return true;
        });
    }
    if (isRecord(primary) && isRecord(secondary)) {
        const merged = new Map(Object.entries(primary));
        for (const [key, value] of Object.entries(secondary)) {
            merged.set(key, mergeProviderMetadata(merged.get(key), value));
        }
        return Object.fromEntries(merged);
    }
    return primary;
}

/**
 * Combine the same avatar reported by several providers: the first provider's
 * values win, blanks and nested fields are filled, and lists are combined.
 */
export function mergeAvatarResults(
    resultLists: readonly (readonly AvatarProfileRecord[])[]
): AvatarProfileRecord[] {
    const merged = new Map<string, AvatarProfileRecord>();
    for (const avatars of resultLists) {
        for (const avatar of avatars) {
            if (!avatar.id) {
                continue;
            }
            const existing = merged.get(avatar.id);
            if (!existing) {
                merged.set(avatar.id, { ...avatar });
                continue;
            }
            merged.set(
                avatar.id,
                mergeProviderMetadata(existing, avatar) as AvatarProfileRecord
            );
        }
    }
    return Array.from(merged.values());
}

async function search({
    provider,
    providers,
    query,
    signal,
    onResults
}: SearchInput): Promise<AvatarSearchProviderResult> {
    const targets = normalizeProviderList(
        providers ?? (provider ? [provider] : [])
    );
    if (targets.length === 0) {
        throw new Error('Avatar provider is not configured.');
    }
    const completed: (AvatarSearchProviderResult | undefined)[] = targets.map(
        () => undefined
    );
    const settled = await Promise.allSettled(
        targets.map(async (target, index) => {
            const result = await searchProvider(target, query, signal);
            signal?.throwIfAborted();
            completed[index] = result;
            onResults?.(
                mergeAvatarResults(
                    completed.flatMap((entry) => (entry ? [entry.avatars] : []))
                )
            );
            return result;
        })
    );
    signal?.throwIfAborted();
    const succeeded = settled.flatMap((result) =>
        result.status === 'fulfilled' ? [result.value] : []
    );
    if (succeeded.length === 0) {
        const failure = settled.find(
            (result): result is PromiseRejectedResult =>
                result.status === 'rejected'
        );
        throw failure?.reason instanceof Error
            ? failure.reason
            : new Error('Avatar search failed for every provider.');
    }
    settled.forEach((result, index) => {
        if (result.status === 'rejected') {
            void recordErrorLog('avatar:provider', [
                `Avatar provider search failed: ${targets[index]}`,
                result.reason
            ]);
        }
    });

    return {
        avatars: mergeAvatarResults(succeeded.map((result) => result.avatars)),
        provider: succeeded.map((result) => result.provider).join(', '),
        query: succeeded[0].query,
        status: 200
    };
}

const avatarSearchProviderRepository = Object.freeze({
    getConfig,
    saveConfig,
    saveSelectedProvider,
    setProviderEnabled,
    search
});

export { AVATAR_SEARCH_PROVIDER_PREFERENCE_KEYS };
export default avatarSearchProviderRepository;
