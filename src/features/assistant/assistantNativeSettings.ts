import type { TFunction } from 'i18next';
import { create } from 'zustand';

import {
    clampSwitchCooldownMs,
    clampTimeoutSeconds,
    parseWristPages,
    serializeWristPages
} from '@/features/settings/components/settings-tabs/SettingsWristPagesFields';
import {
    getFontFamilyLabel,
    westernFontDropdownOptions
} from '@/features/settings/fontFamilyLabels';
import {
    PROFILE_HISTORY_FIELDS,
    profileHistorySettingId
} from '@/lib/profileHistoryFields';
import { commands, type ProfileHistoryField } from '@/platform/tauri/bindings';
import configRepository from '@/repositories/configRepository';
import {
    setDateFormatPreference,
    setDiscordListeningTextPreference,
    setStringConfigPreference,
    setZoomLevelPreference
} from '@/services/preferencesService';
import {
    applyAppFontPreferences,
    normalizeAppCjkFontPack,
    normalizeAppFontFamily,
    normalizeZoomLevel
} from '@/services/themeService';
import { MAX_ZOOM_LEVEL, MIN_ZOOM_LEVEL } from '@/shared/constants/themes';
import { DATE_FORMAT_PRESETS } from '@/shared/utils/dateTime';
import { isValidDisplayTimeZone } from '@/shared/utils/displayTimeZone';
import { usePreferencesStore } from '@/state/preferencesStore';
import { markRestartPending } from '@/state/restartPendingStore';
import { useShellStore } from '@/state/shellStore';

import type { SettingValueSpec } from './assistantSettingSpecs';

type NativeSettingValue = boolean | number | string;

type NativeSettingAction = {
    spec?: SettingValueSpec;
    read: () => Promise<NativeSettingValue>;
    save: (value: NativeSettingValue) => Promise<void>;
};

function profileField(
    field: ProfileHistoryField,
    property: 'recording' | 'sync'
): NativeSettingAction {
    return {
        read: async () => {
            const value = (await commands.appProfileHistorySettingsGet())[
                field
            ]?.[property];
            if (value === undefined) return property === 'sync';
            if (typeof value !== 'boolean')
                throw new Error(
                    'The app returned an incomplete profile history setting.'
                );
            return value;
        },
        save: async (value) => {
            const settings = await commands.appProfileHistorySettingsGet();
            await commands.appProfileHistorySettingsSet({
                ...settings,
                [field]: {
                    recording: false,
                    sync: true,
                    ...settings[field],
                    [property]: value
                }
            });
        }
    };
}

function safetyWarning(
    property: 'urlWarnings' | 'warnShorteners'
): NativeSettingAction {
    return {
        read: async () =>
            (await commands.appSafetySettingsGet())[property] ?? true,
        save: async (value) => {
            // Preserve sources, account actions, lists, and the master switch.
            const settings = await commands.appSafetySettingsGet();
            await commands.appSafetySettingsSave({
                ...settings,
                [property]: value
            });
        }
    };
}

function syncPreference(
    property:
        | 'syncIntervalMinutes'
        | 'pauseWhileGameRunning'
        | 'syncSettingsEnabled',
    spec?: SettingValueSpec
): NativeSettingAction {
    return {
        spec,
        read: async () => (await commands.appRemoteSyncSettingsGet())[property],
        save: async (value) => {
            // Read again at approval time. Never switch backend, server, or pairing.
            const settings = await commands.appRemoteSyncSettingsGet();
            const next = { ...settings, [property]: value };
            await commands.appRemoteSyncSettingsSet(
                settings.backend,
                settings.apiOrigin,
                settings.websiteOrigin,
                next.syncIntervalMinutes,
                next.syncSettingsEnabled,
                next.pauseWhileGameRunning
            );
        }
    };
}

// VRCX IPC and Persistent World Info save through their own commands, which
// restart the pipe or server. Read the full settings again at approval time so
// a change to one field keeps the others, and report a pipe or port that
// could not be opened as a failed change.
function vrcxIpcSetting(
    property: 'enabled' | 'pipeName' | 'socketPath',
    spec?: SettingValueSpec
): NativeSettingAction {
    return {
        spec,
        read: async () => (await commands.appVrcxIpcStatus())[property],
        save: async (value) => {
            const status = await commands.appVrcxIpcStatus();
            const next = await commands.appVrcxIpcSetSettings({
                enabled: status.enabled,
                pipeName: status.pipeName,
                socketPath: status.socketPath,
                [property]: value
            });
            if (next.error) throw new Error(next.error);
        }
    };
}

function vrcxWorldDataSetting(
    property: 'enabled' | 'port',
    spec?: SettingValueSpec
): NativeSettingAction {
    return {
        spec,
        read: async () => (await commands.appVrcxWorldDataStatus())[property],
        save: async (value) => {
            const status = await commands.appVrcxWorldDataStatus();
            const next = await commands.appVrcxWorldDataSetSettings({
                enabled: status.enabled,
                port: status.port,
                [property]: value
            });
            if (next.error) throw new Error(next.error);
        }
    };
}

// Same command as the Settings switch: turning it on starts the confirmed
// trial after restart, so a broken renderer still falls back on its own.
const linuxRendering: NativeSettingAction = {
    read: async () => (await commands.appGetLinuxRendering())?.enabled === true,
    save: async (value) => {
        await commands.appSetLinuxRendering(value === true);
        markRestartPending();
    }
};

const keepSystemAwake: NativeSettingAction = {
    read: async () => (await commands.appKeepSystemAwakeGet()) === true,
    save: async (value) => {
        await commands.appKeepSystemAwakeSet(value === true);
    }
};

const zoomLevel: NativeSettingAction = {
    spec: {
        kind: 'number',
        min: MIN_ZOOM_LEVEL,
        max: MAX_ZOOM_LEVEL,
        unit: 'percent'
    },
    read: async () => normalizeZoomLevel(useShellStore.getState().zoomLevel),
    save: async (value) => {
        await setZoomLevelPreference(Number(value));
    }
};

const identity = ((key: string) => key) as unknown as TFunction;

// Same save as the Settings font menu: keep the CJK pack and custom font text.
const fontFamily: NativeSettingAction = {
    spec: {
        kind: 'choice',
        options: westernFontDropdownOptions.map((value) => ({
            value,
            labelKey: getFontFamilyLabel(identity, value)
        }))
    },
    read: async () => usePreferencesStore.getState().appFontFamily,
    save: async (value) => {
        const prefs = usePreferencesStore.getState();
        const nextFontFamily = normalizeAppFontFamily(String(value));
        const nextCjkFontPack = normalizeAppCjkFontPack(prefs.appCjkFontPack);
        await configRepository.setMany([
            ['VRCX_fontFamily', nextFontFamily],
            ['VRCX_cjkFontPack', nextCjkFontPack]
        ]);
        prefs.patchPreferences({
            appFontFamily: nextFontFamily,
            appCjkFontPack: nextCjkFontPack
        });
        applyAppFontPreferences({
            fontFamily: nextFontFamily,
            customFontFamily: prefs.customFontFamily,
            cjkFontPack: nextCjkFontPack
        });
    }
};

const DATE_FORMAT_LABELS: Record<string, string> = {
    'time-mdy': 'Time, then month/day/year',
    'time-dmy': 'Time, then day/month/year',
    'time-ymd': 'Time, then year/month/day',
    'mdy-time': 'Month/day/year, then time',
    'dmy-time': 'Day/month/year, then time',
    'ymd-time': 'Year/month/day, then time',
    locale: 'view.settings.appearance.timedate.date_format_locale'
};

const dateFormat: NativeSettingAction = {
    spec: {
        kind: 'choice',
        options: DATE_FORMAT_PRESETS.map((value) => ({
            value,
            labelKey: DATE_FORMAT_LABELS[value] ?? value
        }))
    },
    read: async () => usePreferencesStore.getState().dtDateFormat,
    save: async (value) => {
        await setDateFormatPreference(value);
    }
};

const timeZone: NativeSettingAction = {
    spec: {
        kind: 'text',
        maxLength: 64,
        defaultLabel: 'the system timezone',
        validate: (value) =>
            isValidDisplayTimeZone(value)
                ? null
                : 'Use an IANA timezone, such as America/Chicago, or a UTC offset, such as UTC+05:30.'
    },
    read: async () => usePreferencesStore.getState().dtTimeZone,
    save: async (value) => {
        await setStringConfigPreference('dtTimeZone', String(value));
    }
};

const discordListeningText: NativeSettingAction = {
    spec: {
        kind: 'text',
        maxLength: 128,
        defaultLabel: 'no custom text'
    },
    read: async () => usePreferencesStore.getState().discordListeningText,
    save: async (value) => {
        await setDiscordListeningTextPreference(String(value));
    }
};

// The wrist pages card keeps these in config only; the overlay reads them there.
const WRIST_PAGE_IDS = ['feed', 'players', 'notes', 'subtitles'];
const DEFAULT_WRIST_PAGES = 'feed,players,notes';

function wristPagesError(value: string): string | null {
    const ids = value.split(',').map((part) => part.trim());
    if (ids.some((id) => !WRIST_PAGE_IDS.includes(id))) {
        return 'List pages from feed, players, notes and subtitles, separated by commas, in the order to show them.';
    }
    if (new Set(ids).size !== ids.length) {
        return 'List each page at most once.';
    }
    return null;
}

const wristPages: NativeSettingAction = {
    spec: {
        kind: 'text',
        maxLength: 64,
        defaultLabel: 'the default pages: feed, players, notes',
        validate: wristPagesError
    },
    read: async () =>
        serializeWristPages(
            parseWristPages(
                await configRepository.getString(
                    'wristOverlayPages',
                    DEFAULT_WRIST_PAGES
                )
            )
        ),
    save: async (value) => {
        const text = String(value).trim() || DEFAULT_WRIST_PAGES;
        await configRepository.setString(
            'wristOverlayPages',
            serializeWristPages(parseWristPages(text))
        );
    }
};

function wristChoice(
    key: 'wristOverlayFeedOrder' | 'wristOverlayPlayersSort',
    values: readonly string[],
    labelPrefix: string
): NativeSettingAction {
    return {
        spec: {
            kind: 'choice',
            options: values.map((value) => ({
                value,
                labelKey: `${labelPrefix}.${value}`
            }))
        },
        read: async () => {
            const stored = await configRepository.getString(key, values[0]);
            return values.includes(stored ?? '') ? String(stored) : values[0];
        },
        save: async (value) => {
            await configRepository.setString(key, String(value));
        }
    };
}

const WRIST_PAGES_I18N = 'view.settings.vr.wrist_overlay.pages';

const wristTimeout: NativeSettingAction = {
    spec: { kind: 'number', min: 5, max: 255, unit: 'seconds' },
    read: async () =>
        clampTimeoutSeconds(
            await configRepository.getInt('wristOverlayTimeoutSeconds', 15)
        ),
    save: async (value) => {
        await configRepository.setInt(
            'wristOverlayTimeoutSeconds',
            clampTimeoutSeconds(Number(value))
        );
    }
};

const wristSwitchCooldown: NativeSettingAction = {
    spec: { kind: 'number', min: 0, max: 5000, unit: 'milliseconds' },
    read: async () =>
        clampSwitchCooldownMs(
            await configRepository.getInt('wristOverlaySwitchCooldownMs', 1000)
        ),
    save: async (value) => {
        await configRepository.setInt(
            'wristOverlaySwitchCooldownMs',
            clampSwitchCooldownMs(Number(value))
        );
    }
};

function isPipeName(value: string): boolean {
    return [...value].every(
        (character) =>
            character !== '/' &&
            character !== '\\' &&
            (character.codePointAt(0) ?? 0) >= 32
    );
}

const PROFILE_HISTORY_ACTIONS = Object.fromEntries(
    PROFILE_HISTORY_FIELDS.flatMap((info) =>
        (['recording', 'sync'] as const).map((property) => [
            profileHistorySettingId(info, property),
            profileField(info.field, property)
        ])
    )
);

const NATIVE_SETTING_ACTIONS: Readonly<Record<string, NativeSettingAction>> = {
    ...PROFILE_HISTORY_ACTIONS,
    'system.window.linux-rendering': linuxRendering,
    'system.window.keep-system-awake': keepSystemAwake,
    'interface.appearance.zoom': zoomLevel,
    'interface.appearance.font-family': fontFamily,
    'interface.time-date.date-format': dateFormat,
    'interface.time-date.time-zone': timeZone,
    'integrations.discord.listening-text': discordListeningText,
    'vr.wrist.pages': wristPages,
    'vr.wrist.feed-order': wristChoice(
        'wristOverlayFeedOrder',
        ['newestTop', 'newestBottom'],
        `${WRIST_PAGES_I18N}.feed_orders`
    ),
    'vr.wrist.players-sort': wristChoice(
        'wristOverlayPlayersSort',
        ['name', 'joined'],
        `${WRIST_PAGES_I18N}.sort`
    ),
    'vr.wrist.timeout': wristTimeout,
    'vr.wrist.switch-cooldown': wristSwitchCooldown,
    'advanced.safety.url-warnings': safetyWarning('urlWarnings'),
    'advanced.safety.shorteners': safetyWarning('warnShorteners'),
    'history-sync.remotesync.sync-interval': syncPreference(
        'syncIntervalMinutes',
        {
            kind: 'number',
            min: 1,
            max: 60,
            unit: 'minutes',
            choices: [1, 5, 10, 15, 30, 60]
        }
    ),
    'history-sync.remotesync.pause-in-game': syncPreference(
        'pauseWhileGameRunning'
    ),
    'history-sync.remotesync.sync-settings': syncPreference(
        'syncSettingsEnabled'
    ),
    'integrations.vrcx-ipc.enabled': vrcxIpcSetting('enabled'),
    'integrations.vrcx-ipc.pipe-name': vrcxIpcSetting('pipeName', {
        kind: 'text',
        maxLength: 200,
        defaultLabel: "VRCX's pipe name on this PC",
        validate: (value) =>
            isPipeName(value)
                ? null
                : 'The pipe name cannot contain slashes or control characters.'
    }),
    'integrations.vrcx-ipc.socket-path': vrcxIpcSetting('socketPath', {
        kind: 'text',
        maxLength: 1024,
        defaultLabel: 'the socket .NET programs use for the pipe name',
        validate: (value) =>
            value.startsWith('/') ? null : 'Use a full path that starts with /.'
    }),
    'integrations.world-data.enabled': vrcxWorldDataSetting('enabled'),
    'integrations.world-data.port': vrcxWorldDataSetting('port', {
        kind: 'number',
        min: 1024,
        max: 65535,
        unit: 'port'
    })
};

export function nativeSettingAction(
    id: string
): NativeSettingAction | undefined {
    return Object.hasOwn(NATIVE_SETTING_ACTIONS, id)
        ? NATIVE_SETTING_ACTIONS[id]
        : undefined;
}

let nativeSaveQueue = Promise.resolve();

/** Serialize approved native edits so two cards cannot overwrite each other's fields. */
export async function saveAssistantNativeSetting(
    id: string,
    value: NativeSettingValue
): Promise<void> {
    const action = nativeSettingAction(id);
    if (!action)
        throw new Error('This setting has no supported native save action.');
    const saved = nativeSaveQueue.then(() => action.save(value));
    nativeSaveQueue = saved.catch(() => undefined);
    await saved;
}

// Native preferences are not part of the config preference store. Read them before
// a lookup/card and again before approval; never invent a default current value.
export const useAssistantNativeSettings = create<{
    values: Record<string, NativeSettingValue>;
}>(() => ({ values: {} }));

export async function loadAssistantNativeSettings(
    ids: readonly string[]
): Promise<void> {
    const values: Record<string, NativeSettingValue> = {};
    for (const id of new Set(ids)) {
        const action = nativeSettingAction(id);
        if (action) values[id] = await action.read();
    }
    if (Object.keys(values).length) {
        useAssistantNativeSettings.setState((state) => ({
            values: { ...state.values, ...values }
        }));
    }
}
