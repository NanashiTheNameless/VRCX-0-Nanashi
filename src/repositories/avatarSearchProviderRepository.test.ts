import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@/shared/events/preferenceEvents', () => ({
    publishPreferenceChanged: vi.fn()
}));

vi.mock('./configRepository', () => ({
    default: {
        getBool: vi.fn(),
        getString: vi.fn(),
        setString: vi.fn(),
        setBool: vi.fn(),
        setMany: vi.fn(),
        has: vi.fn()
    }
}));

vi.mock('@/platform/tauri/bindings', () => ({
    commands: {
        appExternalApiAvatarSearchGet: vi.fn(),
        appExternalApiAvatarSearchCancel: vi.fn()
    }
}));

vi.mock('./avatarProfileRepository', () => ({
    default: {
        normalize: vi.fn()
    }
}));

import { CATALOG_AVATAR_PROVIDERS } from '@/domain/avatars/avatarProviders';
import { commands } from '@/platform/tauri/bindings';
import { publishPreferenceChanged } from '@/shared/events/preferenceEvents';

import avatarProfileRepository from './avatarProfileRepository';
import avatarSearchProviderRepository, {
    isDefaultAvatarProvider,
    mergeAvatarResults
} from './avatarSearchProviderRepository';
import configRepository from './configRepository';

const AVTRDB_PROVIDER = 'https://api.avtrdb.com/v3/avatar/search/vrcx';
const VRCDB_PROVIDER = 'https://vrcx.vrcdb.com/avatars/Avatar/VRCX';
const VRCNDB_PROVIDER = 'https://db.vrcnext.com/api/vrcx';
const CATALOG_PROVIDER_URLS = CATALOG_AVATAR_PROVIDERS.map(
    (provider) => provider.url
);
const ALL_DEFAULT_PROVIDERS = [
    VRCDB_PROVIDER,
    AVTRDB_PROVIDER,
    VRCNDB_PROVIDER,
    ...CATALOG_PROVIDER_URLS
];
const DISABLED_PROVIDERS_KEY = 'VRCX_0_Nanashi_avatarSearchDisabledProviders';
type ConfigFallback = string | number | boolean | null;
type NormalizedAvatar = { id: string };

describe('AvatarSearchProviderRepository', () => {
    beforeEach(() => {
        vi.resetAllMocks();
        vi.mocked(commands.appExternalApiAvatarSearchCancel).mockResolvedValue(
            null
        );
        vi.mocked(configRepository.getBool).mockResolvedValue(true);
        vi.mocked(configRepository.getString).mockImplementation(
            (_key: string, fallback: ConfigFallback = '') =>
                Promise.resolve(String(fallback ?? ''))
        );
        vi.mocked(configRepository.setString).mockResolvedValue(null);
        vi.mocked(configRepository.setBool).mockResolvedValue(null);
        vi.mocked(configRepository.setMany).mockResolvedValue(undefined);
        vi.mocked(configRepository.has).mockResolvedValue(true);
        vi.mocked(commands.appExternalApiAvatarSearchGet).mockResolvedValue({
            status: 200,
            avatars: [],
            serverBlocked: false
        });
        vi.mocked(avatarProfileRepository.normalize).mockImplementation(
            (avatarInput: unknown) => {
                const avatar = (avatarInput ?? {}) as Record<string, unknown>;
                return {
                    ...avatar,
                    id: String(avatar.id ?? ''),
                    name: String(avatar.name ?? ''),
                    description: '',
                    authorId: String(avatar.authorId ?? ''),
                    authorName: String(avatar.authorName ?? ''),
                    releaseStatus: String(avatar.releaseStatus ?? 'public'),
                    thumbnailImageUrl: String(avatar.thumbnailImageUrl ?? ''),
                    imageUrl: String(avatar.imageUrl ?? ''),
                    created_at:
                        typeof avatar.created_at === 'string'
                            ? avatar.created_at
                            : '',
                    updated_at:
                        typeof avatar.updated_at === 'string'
                            ? avatar.updated_at
                            : '',
                    version: 0,
                    tags: [],
                    unityPackages: [],
                    $tags: [],
                    $timeSpent: 0,
                    $memo: '',
                    $isCached: false,
                    normalized: true
                };
            }
        );
    });

    it('normalizes legacy provider lists and preserves a selected custom provider', async () => {
        const customProvider = 'https://avatars.example.test/search';
        const selectedProvider = 'https://selected.example.test/search';
        // The user's entries keep their order; missing built-in providers are
        // appended, then the selected provider.
        const legacyExpected = [
            AVTRDB_PROVIDER,
            customProvider,
            VRCDB_PROVIDER,
            VRCNDB_PROVIDER,
            ...CATALOG_PROVIDER_URLS,
            selectedProvider
        ];
        vi.mocked(configRepository.getString).mockImplementation(
            (key: string, fallback: ConfigFallback = '') => {
                if (key === 'VRCX_avatarRemoteDatabaseProviderList') {
                    return Promise.resolve(
                        JSON.stringify([
                            'https://api.avtrdb.com/v1/avatar/search/vrcx',
                            customProvider,
                            'https://avtr.just-h.party/vrcx_search.php',
                            customProvider
                        ])
                    );
                }
                if (key === 'VRCX_avatarRemoteDatabaseProvider') {
                    return Promise.resolve(selectedProvider);
                }
                return Promise.resolve(String(fallback ?? ''));
            }
        );

        await expect(
            avatarSearchProviderRepository.getConfig()
        ).resolves.toEqual({
            enabled: true,
            providerList: legacyExpected,
            selectedProvider,
            disabledProviders: [],
            activeProviders: legacyExpected
        });

        expect(configRepository.setString).toHaveBeenCalledWith(
            'VRCX_avatarRemoteDatabaseProviderList',
            JSON.stringify(legacyExpected)
        );
    });

    it('builds provider search requests and deduplicates normalized avatar ids', async () => {
        vi.mocked(commands.appExternalApiAvatarSearchGet).mockResolvedValue({
            status: 200,
            avatars: [
                {
                    Id: 'avtr_alpha',
                    Name: 'Alpha',
                    AuthorName: 'Creator A',
                    image_url: 'https://cdn.example.test/alpha.png'
                },
                {
                    _id: 'avtr_alpha',
                    Name: 'Duplicate Alpha'
                },
                {
                    avatarId: 'avtr_beta',
                    author_id: 'usr_beta',
                    CreatedAt: '2024-01-01T00:00:00Z',
                    updatedAt: '2024-01-02T00:00:00Z'
                }
            ],
            serverBlocked: false
        });

        const result = await avatarSearchProviderRepository.search({
            provider: ' https://avatars.example.test/search ',
            query: ' alpha '
        });

        const request = vi.mocked(commands.appExternalApiAvatarSearchGet).mock
            .calls[0][0];
        const url = new URL(request.url ?? '');
        expect(`${url.origin}${url.pathname}`).toBe(
            'https://avatars.example.test/search'
        );
        expect(url.searchParams.get('search')).toBe('alpha');
        expect(url.searchParams.get('n')).toBe('5000');
        expect(Object.keys(request)).toEqual(['url', 'requestId']);
        expect(request.requestId).toBeTruthy();
        expect(configRepository.setString).not.toHaveBeenCalled();
        expect(avatarProfileRepository.normalize).toHaveBeenNthCalledWith(
            1,
            expect.objectContaining({
                id: 'avtr_alpha',
                name: 'Alpha',
                authorName: 'Creator A',
                imageUrl: 'https://cdn.example.test/alpha.png',
                releaseStatus: 'public'
            })
        );
        expect(result).toMatchObject({
            provider: 'https://avatars.example.test/search',
            query: 'alpha',
            status: 200
        });
        expect(
            (result.avatars as NormalizedAvatar[]).map((avatar) => avatar.id)
        ).toEqual(['avtr_alpha', 'avtr_beta']);
    });

    it.each([
        { status: 403, serverBlocked: true },
        { status: 451, serverBlocked: false }
    ])(
        'rejects with status $status and blocked=$serverBlocked when the provider fails',
        async ({ status, serverBlocked }) => {
            vi.mocked(commands.appExternalApiAvatarSearchGet).mockResolvedValue(
                { status, avatars: null, serverBlocked }
            );

            await expect(
                avatarSearchProviderRepository.search({
                    provider: 'https://avatars.example.test/search',
                    query: 'alpha'
                })
            ).rejects.toMatchObject({ status, blocked: serverBlocked });
        }
    );

    it('rejects a successful response without an avatar array', async () => {
        vi.mocked(commands.appExternalApiAvatarSearchGet).mockResolvedValue({
            status: 200,
            avatars: null,
            serverBlocked: false
        });

        await expect(
            avatarSearchProviderRepository.search({
                provider: VRCDB_PROVIDER,
                query: 'alpha'
            })
        ).rejects.toThrow('unsupported response');
    });

    it('persists the default provider list when no provider list is configured', async () => {
        vi.mocked(configRepository.has).mockResolvedValue(false);

        await expect(
            avatarSearchProviderRepository.getConfig()
        ).resolves.toMatchObject({
            enabled: true,
            providerList: ALL_DEFAULT_PROVIDERS,
            selectedProvider: VRCDB_PROVIDER,
            activeProviders: ALL_DEFAULT_PROVIDERS
        });

        expect(configRepository.setString).toHaveBeenCalledWith(
            'VRCX_avatarRemoteDatabaseProviderList',
            JSON.stringify(ALL_DEFAULT_PROVIDERS)
        );
    });

    it.each([true, false])(
        'adds missing providers to existing settings and preserves explicit opt-outs (enabled=%s)',
        async (enabled) => {
            const selected = 'https://custom.example.test/search';
            const initial = [
                AVTRDB_PROVIDER,
                selected,
                VRCDB_PROVIDER,
                VRCNDB_PROVIDER
            ];
            const disabled = [AVTRDB_PROVIDER, CATALOG_PROVIDER_URLS[2]];
            const stored: Record<string, string> = {
                VRCX_avatarRemoteDatabaseProviderList: JSON.stringify(initial),
                VRCX_avatarRemoteDatabaseProvider: selected,
                [DISABLED_PROVIDERS_KEY]: JSON.stringify(disabled)
            };
            vi.mocked(configRepository.getBool).mockResolvedValue(enabled);
            vi.mocked(configRepository.getString).mockImplementation(
                (key, fallback = '') =>
                    Promise.resolve(stored[key] ?? String(fallback))
            );
            vi.mocked(configRepository.setString).mockImplementation(
                async (key, value) => {
                    stored[key] = value;
                    return null;
                }
            );
            const config = await avatarSearchProviderRepository.getConfig();
            expect(config.providerList).toEqual([
                ...initial,
                ...CATALOG_PROVIDER_URLS
            ]);
            expect(config.selectedProvider).toBe(selected);
            expect(config.enabled).toBe(enabled);
            expect(config.disabledProviders).toEqual(disabled);
            expect(config.activeProviders).toEqual([
                selected,
                VRCDB_PROVIDER,
                VRCNDB_PROVIDER,
                ...CATALOG_PROVIDER_URLS.slice(0, 2)
            ]);
            expect(
                JSON.parse(stored.VRCX_avatarRemoteDatabaseProviderList)
            ).toEqual(config.providerList);
            vi.mocked(configRepository.setString).mockClear();
            expect(
                (await avatarSearchProviderRepository.getConfig())
                    .activeProviders
            ).toEqual(config.activeProviders);
            expect(configRepository.setString).not.toHaveBeenCalled();
        }
    );

    it('validates provider and English-equivalent query length', async () => {
        await expect(
            avatarSearchProviderRepository.search({
                provider: '',
                query: 'avatar'
            })
        ).rejects.toThrow('Avatar provider is not configured');
        await expect(
            avatarSearchProviderRepository.search({
                provider: AVTRDB_PROVIDER,
                query: 'ab'
            })
        ).rejects.toThrow('3 English characters');
        await expect(
            avatarSearchProviderRepository.search({
                provider: AVTRDB_PROVIDER,
                query: '你好'
            })
        ).resolves.toMatchObject({
            query: '你好',
            status: 200
        });

        expect(commands.appExternalApiAvatarSearchGet).toHaveBeenCalledTimes(1);
    });

    it('publishes normalized config after saving provider preferences', async () => {
        await expect(
            avatarSearchProviderRepository.saveConfig({
                enabled: true,
                providerList: [
                    'https://api.avtrdb.com/v2/avatar/search/vrcx',
                    'https://custom.example.test/search',
                    'https://custom.example.test/search'
                ],
                selectedProvider: ''
            })
        ).resolves.toEqual({
            enabled: true,
            providerList: [
                AVTRDB_PROVIDER,
                'https://custom.example.test/search',
                VRCDB_PROVIDER,
                VRCNDB_PROVIDER,
                ...CATALOG_PROVIDER_URLS
            ],
            selectedProvider: AVTRDB_PROVIDER,
            disabledProviders: [],
            activeProviders: [
                AVTRDB_PROVIDER,
                'https://custom.example.test/search',
                VRCDB_PROVIDER,
                VRCNDB_PROVIDER,
                ...CATALOG_PROVIDER_URLS
            ]
        });

        expect(configRepository.setMany).toHaveBeenCalledWith([
            [
                'VRCX_avatarRemoteDatabaseProviderList',
                JSON.stringify([
                    AVTRDB_PROVIDER,
                    'https://custom.example.test/search',
                    VRCDB_PROVIDER,
                    VRCNDB_PROVIDER,
                    ...CATALOG_PROVIDER_URLS
                ])
            ],
            ['VRCX_avatarRemoteDatabase', 'true'],
            ['VRCX_avatarRemoteDatabaseProvider', AVTRDB_PROVIDER],
            [DISABLED_PROVIDERS_KEY, '[]']
        ]);
        expect(publishPreferenceChanged).toHaveBeenCalledWith(
            'VRCX_avatarRemoteDatabaseProviderList',
            {
                enabled: true,
                providerList: [
                    AVTRDB_PROVIDER,
                    'https://custom.example.test/search',
                    VRCDB_PROVIDER,
                    VRCNDB_PROVIDER,
                    ...CATALOG_PROVIDER_URLS
                ],
                selectedProvider: AVTRDB_PROVIDER,
                disabledProviders: [],
                activeProviders: [
                    AVTRDB_PROVIDER,
                    'https://custom.example.test/search',
                    VRCDB_PROVIDER,
                    VRCNDB_PROVIDER,
                    ...CATALOG_PROVIDER_URLS
                ]
            }
        );
    });

    it('forgets a removed provider was switched off, so re-adding it starts enabled', async () => {
        const removed = 'https://removed.example.test/search';
        const stored: Record<string, string> = {
            [DISABLED_PROVIDERS_KEY]: JSON.stringify([AVTRDB_PROVIDER, removed])
        };
        vi.mocked(configRepository.getString).mockImplementation(
            (key: string, fallback: ConfigFallback = '') =>
                Promise.resolve(stored[key] ?? String(fallback ?? ''))
        );
        vi.mocked(configRepository.setMany).mockImplementation(
            async (entries) => {
                for (const [key, value] of entries) {
                    stored[key] = String(value);
                }
            }
        );

        // Remove `removed`; AVTRDB stays and stays switched off.
        const saved = await avatarSearchProviderRepository.saveConfig({
            enabled: true,
            providerList: [AVTRDB_PROVIDER],
            selectedProvider: ''
        });
        expect(saved.disabledProviders).toEqual([AVTRDB_PROVIDER]);
        expect(JSON.parse(stored[DISABLED_PROVIDERS_KEY])).toEqual([
            AVTRDB_PROVIDER
        ]);

        // Add it back: it is active again.
        const readded = await avatarSearchProviderRepository.saveConfig({
            enabled: true,
            providerList: [AVTRDB_PROVIDER, removed],
            selectedProvider: ''
        });
        expect(readded.disabledProviders).toEqual([AVTRDB_PROVIDER]);
        expect(readded.activeProviders).toEqual([
            removed,
            VRCDB_PROVIDER,
            VRCNDB_PROVIDER,
            ...CATALOG_PROVIDER_URLS
        ]);
    });

    it('preserves the selected catalog provider and its disabled state when normalizing a trailing slash', async () => {
        const provider = CATALOG_AVATAR_PROVIDERS[0].url;
        vi.mocked(configRepository.getString).mockImplementation(
            (key, fallback = '') =>
                Promise.resolve(
                    key === 'VRCX_avatarRemoteDatabaseProviderList'
                        ? JSON.stringify([provider + '/', provider])
                        : key === 'VRCX_avatarRemoteDatabaseProvider'
                          ? provider + '/'
                          : key === DISABLED_PROVIDERS_KEY
                            ? JSON.stringify([provider + '/'])
                            : String(fallback)
                )
        );
        const config = await avatarSearchProviderRepository.getConfig();
        expect(config.selectedProvider).toBe(provider);
        expect(
            config.providerList.filter((entry) => entry === provider)
        ).toHaveLength(1);
        expect(config.disabledProviders).toEqual([provider]);
        expect(config.activeProviders).not.toContain(provider);
    });

    it('adds defaults without duplicating a native endpoint configured with a query, preserving its selection and off switch', async () => {
        const canonical = CATALOG_PROVIDER_URLS[0];
        const custom = canonical + '/?source=user-configured';
        vi.mocked(configRepository.getString).mockImplementation(
            (key, fallback = '') =>
                Promise.resolve(
                    key === 'VRCX_avatarRemoteDatabaseProviderList'
                        ? JSON.stringify([VRCDB_PROVIDER, custom])
                        : key === 'VRCX_avatarRemoteDatabaseProvider'
                          ? canonical
                          : key === DISABLED_PROVIDERS_KEY
                            ? JSON.stringify([canonical])
                            : String(fallback)
                )
        );
        const config = await avatarSearchProviderRepository.getConfig();
        expect(config.providerList).toHaveLength(6);
        expect(config.providerList).toContain(custom);
        expect(config.providerList).not.toContain(canonical);
        expect(config.selectedProvider).toBe(custom);
        expect(config.disabledProviders).toEqual([custom]);
        expect(config.activeProviders).not.toContain(custom);
    });

    it('contacts each native endpoint once even when equivalent URLs are supplied', async () => {
        await avatarSearchProviderRepository.search({
            providers: [
                CATALOG_PROVIDER_URLS[0] + '/?n=1',
                CATALOG_PROVIDER_URLS[0]
            ],
            query: 'cat'
        });
        expect(commands.appExternalApiAvatarSearchGet).toHaveBeenCalledTimes(1);
    });

    it('reads VRCDB avatarName without losing existing name formats', async () => {
        vi.mocked(commands.appExternalApiAvatarSearchGet).mockResolvedValue({
            status: 200,
            serverBlocked: false,
            avatars: [{ id: 'avtr_vrcdb', avatarName: 'VRCDB cat' }]
        });
        const result = await avatarSearchProviderRepository.search({
            provider: VRCDB_PROVIDER,
            query: 'cat'
        });
        expect(result.avatars[0].name).toBe('VRCDB cat');
    });

    it('uses a thumbnail when a provider omits the full image URL', async () => {
        vi.mocked(commands.appExternalApiAvatarSearchGet).mockResolvedValue({
            status: 200,
            serverBlocked: false,
            avatars: [
                {
                    id: 'avtr_thumbnail',
                    thumbnailImageUrl: 'https://example.test/thumbnail.png'
                }
            ]
        });
        const result = await avatarSearchProviderRepository.search({
            provider: CATALOG_AVATAR_PROVIDERS[1].url,
            query: 'cat'
        });
        expect(result.avatars[0].imageUrl).toBe(
            'https://example.test/thumbnail.png'
        );
    });

    it('never lets built-in providers be removed, only switched off', async () => {
        const saved = await avatarSearchProviderRepository.saveConfig({
            enabled: true,
            providerList: ['https://custom.example.test/search'],
            selectedProvider: ''
        });
        expect(saved.providerList).toEqual([
            'https://custom.example.test/search',
            VRCDB_PROVIDER,
            AVTRDB_PROVIDER,
            VRCNDB_PROVIDER,
            ...CATALOG_PROVIDER_URLS
        ]);
        for (const provider of [
            VRCDB_PROVIDER,
            AVTRDB_PROVIDER,
            VRCNDB_PROVIDER,
            ...CATALOG_PROVIDER_URLS
        ]) {
            expect(isDefaultAvatarProvider(provider)).toBe(true);
        }
        expect(
            isDefaultAvatarProvider('https://custom.example.test/search')
        ).toBe(false);
    });

    it('merges complementary nested metadata and lists without duplicating avatars or mutating inputs', () => {
        const first = {
            ...avatarProfileRepository.normalize({
                id: 'avtr_shared',
                name: 'Preferred',
                authorName: ''
            }),
            tags: ['cat'],
            platforms: ['pc'],
            performance: { standalonewindows: 'Good' },
            styles: { primary: 'Furry', secondary: '' }
        };
        const second = {
            ...avatarProfileRepository.normalize({
                id: 'avtr_shared',
                name: 'Later',
                authorName: 'Creator'
            }),
            tags: ['cat', 'quest'],
            platforms: ['quest'],
            performance: { standalonewindows: 'Poor', android: 'Excellent' },
            styles: { primary: 'Other', secondary: 'Animal' }
        };
        const original = structuredClone(first);
        const merged = mergeAvatarResults([[first], [second]]);
        expect(merged).toHaveLength(1);
        expect(merged[0]).toMatchObject({
            id: 'avtr_shared',
            name: 'Preferred',
            authorName: 'Creator',
            tags: ['cat', 'quest'],
            platforms: ['pc', 'quest'],
            performance: { standalonewindows: 'Good', android: 'Excellent' },
            styles: { primary: 'Furry', secondary: 'Animal' }
        });
        expect(first).toEqual(original);
    });

    it('publishes deduplicated results before a slow provider finishes, then enriches them in provider order', async () => {
        const slow = Promise.withResolvers<{
            status: number;
            avatars: { id: string; name?: string; authorName?: string }[];
            serverBlocked: boolean;
        }>();
        vi.mocked(commands.appExternalApiAvatarSearchGet).mockImplementation(
            ({ url }) =>
                url?.startsWith('https://slow.example')
                    ? slow.promise
                    : Promise.resolve({
                          status: 200,
                          avatars: [
                              {
                                  id: 'avtr_shared',
                                  name: 'Fast name',
                                  authorName: 'Creator'
                              },
                              { id: 'avtr_fast', name: 'Fast only' }
                          ],
                          serverBlocked: false
                      })
        );
        const onResults = vi.fn();
        let finished = false;
        const pending = avatarSearchProviderRepository
            .search({
                providers: [
                    'https://slow.example/search',
                    'https://fast.example/search'
                ],
                query: 'cat',
                onResults
            })
            .then((result) => {
                finished = true;
                return result;
            });
        await vi.waitFor(() => expect(onResults).toHaveBeenCalledTimes(1));
        expect(finished).toBe(false);
        expect(
            onResults.mock.calls[0][0].map(
                (avatar: { id: string }) => avatar.id
            )
        ).toEqual(['avtr_shared', 'avtr_fast']);
        slow.resolve({
            status: 200,
            avatars: [
                { id: 'avtr_shared', name: 'Preferred name' },
                { id: 'avtr_slow', name: 'Slow only' }
            ],
            serverBlocked: false
        });
        const result = await pending;
        expect(result.avatars.map((avatar) => avatar.id)).toEqual([
            'avtr_shared',
            'avtr_slow',
            'avtr_fast'
        ]);
        expect(result.avatars[0]).toMatchObject({
            name: 'Preferred name',
            authorName: 'Creator'
        });
        expect(onResults.mock.lastCall![0]).toEqual(result.avatars);
    });

    it('stops a stalled provider after 15 seconds while retaining completed results', async () => {
        vi.useFakeTimers();
        try {
            vi.mocked(
                commands.appExternalApiAvatarSearchGet
            ).mockImplementation(({ url }) =>
                url?.startsWith('https://stalled.example')
                    ? new Promise(() => {})
                    : Promise.resolve({
                          status: 200,
                          avatars: [{ id: 'avtr_fast', name: 'Fast' }],
                          serverBlocked: false
                      })
            );
            const onResults = vi.fn();
            let finished = false;
            const pending = avatarSearchProviderRepository
                .search({
                    providers: [
                        'https://stalled.example/search',
                        'https://fast.example/search'
                    ],
                    query: 'cat',
                    onResults
                })
                .then((result) => {
                    finished = true;
                    return result;
                });
            await vi.advanceTimersByTimeAsync(0);
            expect(onResults).toHaveBeenCalledTimes(1);
            await vi.advanceTimersByTimeAsync(14_999);
            expect(finished).toBe(false);
            await vi.advanceTimersByTimeAsync(1);
            expect((await pending).avatars.map((avatar) => avatar.id)).toEqual([
                'avtr_fast'
            ]);
            expect(
                commands.appExternalApiAvatarSearchCancel
            ).toHaveBeenCalledExactlyOnceWith(
                vi.mocked(commands.appExternalApiAvatarSearchGet).mock
                    .calls[0][0].requestId
            );
            expect(vi.getTimerCount()).toBe(0);
        } finally {
            vi.useRealTimers();
        }
    });

    it('cancels immediately even when the native request never settles', async () => {
        vi.mocked(commands.appExternalApiAvatarSearchGet).mockReturnValue(
            new Promise(() => {})
        );
        const controller = new AbortController();
        const onResults = vi.fn();
        const pending = avatarSearchProviderRepository.search({
            provider: VRCDB_PROVIDER,
            query: 'cat',
            signal: controller.signal,
            onResults
        });
        controller.abort();
        await expect(pending).rejects.toMatchObject({ name: 'AbortError' });
        expect(onResults).not.toHaveBeenCalled();
        expect(commands.appExternalApiAvatarSearchCancel).toHaveBeenCalledTimes(
            1
        );
    });

    it('searches every provider in parallel and merges duplicate avatars', async () => {
        vi.mocked(commands.appExternalApiAvatarSearchGet).mockImplementation(
            async ({ url }) => {
                const avatars = url?.startsWith('https://a.example.test')
                    ? [
                          { id: 'avtr_shared', name: 'Shared', authorName: '' },
                          { id: 'avtr_only_a', name: 'Only A' }
                      ]
                    : [
                          {
                              id: 'avtr_shared',
                              name: 'Other Name',
                              authorName: 'Author From B'
                          },
                          { id: 'avtr_only_b', name: 'Only B' }
                      ];
                return {
                    status: 200,
                    avatars,
                    serverBlocked: false
                };
            }
        );

        const result = await avatarSearchProviderRepository.search({
            providers: [
                'https://a.example.test/search',
                'https://b.example.test/search'
            ],
            query: 'avatar'
        });

        expect(
            (result.avatars as NormalizedAvatar[]).map((avatar) => avatar.id)
        ).toEqual(['avtr_shared', 'avtr_only_a', 'avtr_only_b']);
        const shared = result.avatars[0] as NormalizedAvatar & {
            authorName?: string;
            name?: string;
        };
        expect(shared.name).toBe('Shared');
        expect(shared.authorName).toBe('Author From B');
    });

    it('keeps results from working providers when another provider fails', async () => {
        vi.mocked(commands.appExternalApiAvatarSearchGet).mockImplementation(
            async ({ url }) =>
                url?.startsWith('https://down.example.test')
                    ? {
                          status: 500,
                          avatars: null,
                          serverBlocked: false
                      }
                    : {
                          status: 200,
                          avatars: [{ id: 'avtr_ok', name: 'Ok' }],
                          serverBlocked: false
                      }
        );

        const result = await avatarSearchProviderRepository.search({
            providers: [
                'https://down.example.test/search',
                'https://up.example.test/search'
            ],
            query: 'avatar'
        });

        expect(
            (result.avatars as NormalizedAvatar[]).map((avatar) => avatar.id)
        ).toEqual(['avtr_ok']);
    });
});

describe('catalog avatar providers', () => {
    beforeEach(() => {
        vi.clearAllMocks();
        vi.mocked(commands.appExternalApiAvatarSearchGet).mockResolvedValue({
            status: 200,
            avatars: [],
            serverBlocked: false
        });
        vi.mocked(commands.appExternalApiAvatarSearchCancel).mockResolvedValue(
            null
        );
    });

    it.each(CATALOG_AVATAR_PROVIDERS)(
        'uses $name native parameters and result caps',
        async (provider) => {
            await avatarSearchProviderRepository.search({
                provider: provider.url,
                query: 'cat & fox'
            });
            const textUrl = new URL(
                vi.mocked(commands.appExternalApiAvatarSearchGet).mock
                    .lastCall![0].url!
            );
            expect(textUrl.searchParams.get('search')).toBe('cat & fox');
            expect(textUrl.searchParams.get(provider.limitParameter)).toBe(
                String(provider.maxResults)
            );
            const author = 'usr_00000000-1111-2222-3333-444444444444';
            await avatarSearchProviderRepository.search({
                provider:
                    provider.url +
                    '?search=old&authorId=old&fileId=old&n=1&limit=1',
                query: author
            });
            const authorUrl = new URL(
                vi.mocked(commands.appExternalApiAvatarSearchGet).mock
                    .lastCall![0].url!
            );
            expect([...authorUrl.searchParams]).toEqual([
                ['authorId', author],
                [provider.limitParameter, String(provider.maxResults)]
            ]);
            expect(
                vi.mocked(commands.appExternalApiAvatarSearchGet).mock
                    .lastCall![0]
            ).toEqual({
                url: authorUrl.toString(),
                requestId: expect.any(String)
            });
        }
    );

    it('preserves custom URL parameters and the legacy search contract', async () => {
        await avatarSearchProviderRepository.search({
            provider:
                'https://custom.example/search?token=user-configured&authorId=fixed&limit=10',
            query: 'usr_target'
        });
        const url = new URL(
            vi.mocked(commands.appExternalApiAvatarSearchGet).mock.lastCall![0]
                .url!
        );
        expect(Object.fromEntries(url.searchParams)).toEqual({
            token: 'user-configured',
            authorId: 'fixed',
            limit: '10',
            search: 'usr_target',
            n: '5000'
        });
    });

    it('cancels all pending native requests using IPC-only identifiers', async () => {
        const pending = Promise.withResolvers<{
            status: number;
            avatars: [];
            serverBlocked: boolean;
        }>();
        vi.mocked(commands.appExternalApiAvatarSearchGet).mockReturnValue(
            pending.promise
        );
        const controller = new AbortController();
        const search = avatarSearchProviderRepository.search({
            providers: CATALOG_AVATAR_PROVIDERS.map(
                (provider) => provider.url!
            ),
            query: 'cat',
            signal: controller.signal
        });
        controller.abort();
        expect(commands.appExternalApiAvatarSearchCancel).toHaveBeenCalledTimes(
            3
        );
        for (const [input] of vi.mocked(commands.appExternalApiAvatarSearchGet)
            .mock.calls) {
            expect(input.requestId).toBeTruthy();
            expect(input.url).not.toContain(input.requestId!);
            expect(input).not.toHaveProperty('headers');
        }
        pending.resolve({ status: 200, avatars: [], serverBlocked: false });
        await expect(search).rejects.toMatchObject({ name: 'AbortError' });
    });

    it('never starts a request for an already canceled search', async () => {
        const controller = new AbortController();
        controller.abort();
        await expect(
            avatarSearchProviderRepository.search({
                provider: CATALOG_AVATAR_PROVIDERS[0].url,
                query: 'cat',
                signal: controller.signal
            })
        ).rejects.toMatchObject({ name: 'AbortError' });
        expect(commands.appExternalApiAvatarSearchGet).not.toHaveBeenCalled();
    });
});
