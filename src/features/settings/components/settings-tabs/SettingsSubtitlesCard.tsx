import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { SettingsCard } from '@/components/layout/SettingsCard';
import {
    commands,
    type LiveSubtitlesSettings,
    type LiveSubtitlesView,
    type SpeechModelView,
    type SubtitleContent,
    type SubtitleEngine,
    type SubtitlePosition,
    type SubtitleServerApi
} from '@/platform/tauri/bindings';
import { toast } from '@/services/toastService';
import { useModalStore } from '@/state/modalStore';
import { Button } from '@/ui/shadcn/button';
import { Input } from '@/ui/shadcn/input';
import {
    NumberField,
    NumberFieldDecrement,
    NumberFieldGroup,
    NumberFieldIncrement,
    NumberFieldInput
} from '@/ui/shadcn/number-field';
import { Progress } from '@/ui/shadcn/progress';
import {
    Select,
    SelectContent,
    SelectGroup,
    SelectItem,
    SelectTrigger,
    SelectValue
} from '@/ui/shadcn/select';
import { Switch } from '@/ui/shadcn/switch';

import { Field } from '../SettingsField';
import { SettingsSubtitleHistory } from './SettingsSubtitleHistory';

const P = 'view.settings.vr.subtitles';
const REFRESH_MS = 1000;
/** The select needs a value for "detect the language". */
const DETECT = 'detect';
const ENGINES: SubtitleEngine[] = ['download', 'ollama', 'server'];
const SERVER_APIS: SubtitleServerApi[] = [
    'openAi',
    'deepgram',
    'elevenLabs',
    'assemblyAi',
    'azure',
    'google'
];
/** Used when the fields are left empty; the app fills them in. */
const SERVER_DEFAULTS: Record<
    SubtitleServerApi,
    { address: string; model: string; optional: boolean }
> = {
    openAi: {
        address: 'https://api.openai.com/v1',
        model: 'gpt-4o-mini-transcribe',
        optional: false
    },
    deepgram: {
        address: 'https://api.deepgram.com/v1',
        model: 'nova-3',
        optional: true
    },
    elevenLabs: {
        address: 'https://api.elevenlabs.io/v1',
        model: 'scribe_v2',
        optional: true
    },
    assemblyAi: {
        address: 'https://sync.assemblyai.com/v1',
        model: 'universal-3-6-pro',
        optional: true
    },
    azure: {
        address: 'https://NAME.cognitiveservices.azure.com',
        model: '',
        optional: false
    },
    google: {
        address: 'https://speech.googleapis.com/v1',
        model: '',
        optional: true
    }
};
const POSITIONS: SubtitlePosition[] = ['top', 'center', 'bottom'];
const CONTENTS: SubtitleContent[] = ['original', 'translation', 'both'];
const LANGUAGES = [
    'ar',
    'cs',
    'da',
    'de',
    'el',
    'en',
    'es',
    'fi',
    'fr',
    'he',
    'hi',
    'hu',
    'id',
    'it',
    'ja',
    'ko',
    'nl',
    'no',
    'pl',
    'pt',
    'ro',
    'ru',
    'sv',
    'th',
    'tr',
    'uk',
    'vi',
    'zh'
];

// The bindings mark these fields optional because the backend accepts partial
// input, but it always returns every field.
type LoadedSubtitlesSettings = Required<LiveSubtitlesSettings>;

const languageNames = new Intl.DisplayNames(['en'], { type: 'language' });

function languageName(code: string): string {
    try {
        return languageNames.of(code) ?? code;
    } catch {
        return code;
    }
}

export function parseLanguageList(value: string): string[] {
    return [
        ...new Set(
            value
                .split(',')
                .map((part) => part.trim().toLowerCase())
                .filter(Boolean)
        )
    ];
}

function showError(error: unknown) {
    toast.add({
        type: 'error',
        title: error instanceof Error ? error.message : String(error)
    });
}

function Choice<T extends string>({
    id,
    value,
    items,
    onChange
}: {
    id: string;
    value: T;
    items: { value: T; label: string }[];
    onChange: (value: T) => void;
}) {
    return (
        <Select<T>
            value={value}
            items={items}
            onValueChange={(next) => {
                if (next) onChange(next);
            }}
        >
            <SelectTrigger id={id} className="w-64">
                <SelectValue />
            </SelectTrigger>
            <SelectContent>
                <SelectGroup>
                    {items.map((item) => (
                        <SelectItem key={item.value} value={item.value}>
                            {item.label}
                        </SelectItem>
                    ))}
                </SelectGroup>
            </SelectContent>
        </Select>
    );
}

function TextSetting({
    id,
    value,
    secret = false,
    placeholder,
    onSave
}: {
    id: string;
    value: string;
    secret?: boolean;
    placeholder?: string;
    onSave: (value: string) => void;
}) {
    const { t } = useTranslation();
    const [draft, setDraft] = useState(value);
    useEffect(() => setDraft(value), [value]);
    return (
        <div className="flex items-center gap-2">
            <Input
                id={id}
                type={secret ? 'password' : 'text'}
                value={draft}
                placeholder={placeholder}
                autoComplete="off"
                className="w-64 font-mono"
                onChange={(event) => setDraft(event.target.value)}
            />
            <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={draft.trim() === value}
                onClick={() => {
                    onSave(draft.trim());
                    if (secret) setDraft('');
                }}
            >
                {t('common.actions.save')}
            </Button>
        </div>
    );
}

function NumberSetting({
    id,
    value,
    min,
    max,
    step,
    onSave
}: {
    id: string;
    value: number;
    min: number;
    max: number;
    step: number;
    onSave: (value: number) => void;
}) {
    return (
        <NumberField
            id={id}
            value={value}
            min={min}
            max={max}
            step={step}
            className="w-32"
            onValueCommitted={(next) => {
                if (next !== null) onSave(Math.round(next));
            }}
        >
            <NumberFieldGroup>
                <NumberFieldDecrement />
                <NumberFieldInput />
                <NumberFieldIncrement />
            </NumberFieldGroup>
        </NumberField>
    );
}

function OllamaModelSetting({
    address,
    value,
    onSave
}: {
    address: string;
    value: string;
    onSave: (value: string) => void;
}) {
    const { t } = useTranslation();
    const [models, setModels] = useState<string[]>([]);
    const [loading, setLoading] = useState(false);

    async function refresh() {
        setLoading(true);
        try {
            setModels(await commands.appLiveSubtitlesOllamaModels(address));
        } catch (error) {
            showError(error);
        } finally {
            setLoading(false);
        }
    }

    const names =
        value && !models.includes(value) ? [value, ...models] : models;
    return (
        <div className="flex items-center gap-2">
            <Choice
                id="subtitles-ollama-model"
                value={value}
                items={[
                    ...(value
                        ? []
                        : [{ value: '', label: t(`${P}.ollama_none`) }]),
                    ...names.map((name) => ({ value: name, label: name }))
                ]}
                onChange={onSave}
            />
            <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={loading}
                onClick={() => void refresh()}
            >
                {t(`${P}.ollama_refresh`)}
            </Button>
        </div>
    );
}

/** Fork: live subtitles of VRChat's sound. Rendered on Windows only. */
export function SettingsSubtitlesCard() {
    const { t } = useTranslation();
    const [view, setView] = useState<LiveSubtitlesView | null>(null);

    // Status and download progress change on their own; this only asks the
    // app itself.
    useEffect(() => {
        let active = true;
        async function refresh() {
            try {
                const next = await commands.appLiveSubtitlesGet();
                if (active) setView(next);
            } catch {
                // The next refresh tries again.
            }
        }
        void refresh();
        const timer = window.setInterval(() => void refresh(), REFRESH_MS);
        return () => {
            active = false;
            window.clearInterval(timer);
        };
    }, []);

    if (!view) {
        return null;
    }
    const { status, download } = view;
    const settings = view.settings as LoadedSubtitlesSettings;
    const model = view.models.find(({ id }) => id === settings.downloadModel);
    const contents = CONTENTS.map((value) => ({
        value,
        label: t(`${P}.contents.${value}`)
    }));

    async function run(action: Promise<LiveSubtitlesView>) {
        try {
            setView(await action);
        } catch (error) {
            showError(error);
        }
    }

    function save(
        changes: Partial<LiveSubtitlesSettings>,
        serverKey: string | null = null
    ) {
        void run(
            commands.appLiveSubtitlesSet({ ...settings, ...changes }, serverKey)
        );
    }

    async function confirmDownload(picked: SpeechModelView) {
        const confirmed = await useModalStore.getState().confirm({
            title: t(`${P}.download_confirm_title`, { name: picked.name }),
            description: t(`${P}.download_confirm`, {
                size: picked.downloadMb,
                name: picked.name,
                license: picked.license,
                source: picked.source,
                runner: picked.runnerName,
                runnerLicense: picked.runnerLicense,
                runnerSource: picked.runnerSource
            }),
            confirmText: t(`${P}.download`, { size: picked.downloadMb }),
            cancelText: t('common.actions.cancel')
        });
        if (confirmed.ok) {
            await run(commands.appLiveSubtitlesDownload(picked.id));
        }
    }

    /** What is left to do before a model can be used. */
    function modelDownload(item: SpeechModelView) {
        if (download?.modelId === item.id) {
            return (
                <div className="space-y-1">
                    <Progress
                        value={
                            (download.receivedMb /
                                Math.max(1, download.totalMb)) *
                            100
                        }
                    />
                    <div className="flex items-center justify-between gap-2 text-sm">
                        <span>
                            {t(`${P}.download_progress`, {
                                received: download.receivedMb,
                                total: download.totalMb
                            })}
                        </span>
                        <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            onClick={() =>
                                void run(
                                    commands.appLiveSubtitlesDownloadCancel()
                                )
                            }
                        >
                            {t('common.actions.cancel')}
                        </Button>
                    </div>
                </div>
            );
        }
        if (item.downloadMb > 0) {
            return (
                <Button
                    type="button"
                    size="sm"
                    disabled={!settings.enabled || download !== null}
                    onClick={() => void confirmDownload(item)}
                >
                    {t(`${P}.download`, { size: item.downloadMb })}
                </Button>
            );
        }
        return (
            <span className="text-muted-foreground text-sm">
                {t(`${P}.installed`)}
            </span>
        );
    }

    function downloadError(item?: SpeechModelView) {
        return item && view?.downloadError?.modelId === item.id
            ? t(`${P}.download_failed`, {
                  message: view.downloadError.message
              })
            : undefined;
    }

    const service = SERVER_DEFAULTS[settings.serverApi];
    const files = [
        ...[...view.models, view.voiceModel]
            .filter(({ installed }) => installed)
            .map(({ id, name, sizeMb }) => ({ id, name, sizeMb })),
        ...view.runners
    ];

    return (
        <SettingsCard
            cardId="vr.subtitles"
            title={t(`${P}.header`)}
            description={t(`${P}.description`)}
        >
            <Field
                settingId="vr.subtitles.enabled"
                label={t(`${P}.enabled`)}
                description={t(`${P}.enabled_description`)}
            >
                <Switch
                    checked={settings.enabled}
                    onCheckedChange={(checked) =>
                        save({ enabled: checked === true })
                    }
                />
            </Field>
            <Field
                settingId="vr.subtitles.status"
                label={t(`${P}.status`)}
                error={status.message ?? undefined}
                description={
                    status.skippedPhrases
                        ? t(`${P}.skipped`, { count: status.skippedPhrases })
                        : undefined
                }
            >
                <span className="text-sm">
                    {t(`${P}.states.${status.state}`)}
                </span>
            </Field>
            <Field
                settingId="vr.subtitles.engine"
                label={t(`${P}.engine`)}
                description={t(`${P}.engine_description`)}
                controlId="subtitles-engine"
            >
                <Choice
                    id="subtitles-engine"
                    value={settings.engine}
                    items={ENGINES.map((value) => ({
                        value,
                        label: t(`${P}.engines.${value}`)
                    }))}
                    onChange={(engine) => save({ engine })}
                />
            </Field>

            {settings.engine === 'download' ? (
                <>
                    <Field
                        settingId="vr.subtitles.model"
                        label={t(`${P}.model`)}
                        description={
                            <>
                                {t(`${P}.model_description`)}{' '}
                                {model?.languages.length
                                    ? t(`${P}.model_languages`, {
                                          languages: model.languages
                                              .map(languageName)
                                              .join(', ')
                                      })
                                    : t(`${P}.model_many_languages`)}
                            </>
                        }
                        controlId="subtitles-model"
                        error={downloadError(model)}
                    >
                        <div className="space-y-2">
                            <Choice
                                id="subtitles-model"
                                value={settings.downloadModel}
                                items={view.models.map((item) => ({
                                    value: item.id,
                                    label: t(`${P}.model_size`, {
                                        name: item.name,
                                        size: item.sizeMb
                                    })
                                }))}
                                onChange={(downloadModel) =>
                                    save({ downloadModel })
                                }
                            />
                            {model ? modelDownload(model) : null}
                        </div>
                    </Field>
                    <Field
                        settingId="vr.subtitles.graphics-card"
                        label={t(`${P}.graphics_card`)}
                        description={t(`${P}.graphics_card_description`)}
                    >
                        <Switch
                            checked={settings.useGraphicsCard}
                            onCheckedChange={(checked) =>
                                save({ useGraphicsCard: checked === true })
                            }
                        />
                    </Field>
                </>
            ) : null}

            {settings.engine === 'ollama' ? (
                <>
                    <Field
                        settingId="vr.subtitles.ollama-address"
                        label={t(`${P}.ollama_address`)}
                        description={t(`${P}.ollama_address_description`)}
                        controlId="subtitles-ollama-address"
                    >
                        <TextSetting
                            id="subtitles-ollama-address"
                            value={settings.ollamaAddress}
                            onSave={(ollamaAddress) => save({ ollamaAddress })}
                        />
                    </Field>
                    <Field
                        settingId="vr.subtitles.ollama-model"
                        label={t(`${P}.ollama_model`)}
                        description={t(`${P}.ollama_model_description`)}
                        controlId="subtitles-ollama-model"
                    >
                        <OllamaModelSetting
                            address={settings.ollamaAddress}
                            value={settings.ollamaModel}
                            onSave={(ollamaModel) => save({ ollamaModel })}
                        />
                    </Field>
                </>
            ) : null}

            {settings.engine === 'server' ? (
                <>
                    <Field
                        settingId="vr.subtitles.server-api"
                        label={t(`${P}.server_api`)}
                        description={t(`${P}.server_api_description`)}
                        controlId="subtitles-server-api"
                    >
                        <Choice
                            id="subtitles-server-api"
                            value={settings.serverApi}
                            items={SERVER_APIS.map((value) => ({
                                value,
                                label: t(`${P}.server_apis.${value}`)
                            }))}
                            onChange={(serverApi) =>
                                save({
                                    serverApi,
                                    serverAddress: '',
                                    serverModel: ''
                                })
                            }
                        />
                    </Field>
                    <Field
                        settingId="vr.subtitles.server-address"
                        label={t(`${P}.server_address`)}
                        description={
                            service.optional
                                ? t(`${P}.server_address_optional`)
                                : settings.serverApi === 'azure'
                                  ? t(`${P}.server_address_azure`)
                                  : t(`${P}.server_address_description`)
                        }
                        controlId="subtitles-server-address"
                    >
                        <TextSetting
                            id="subtitles-server-address"
                            value={settings.serverAddress}
                            placeholder={service.address}
                            onSave={(serverAddress) => save({ serverAddress })}
                        />
                    </Field>
                    <Field
                        settingId="vr.subtitles.server-model"
                        label={t(`${P}.server_model`)}
                        description={
                            settings.serverApi === 'openAi'
                                ? t(`${P}.server_model_description`)
                                : t(`${P}.server_model_optional`)
                        }
                        controlId="subtitles-server-model"
                    >
                        <TextSetting
                            id="subtitles-server-model"
                            value={settings.serverModel}
                            placeholder={service.model}
                            onSave={(serverModel) => save({ serverModel })}
                        />
                    </Field>
                    <Field
                        settingId="vr.subtitles.server-key"
                        label={t(`${P}.server_key`)}
                        description={t(`${P}.server_key_description`)}
                        controlId="subtitles-server-key"
                    >
                        <div className="flex items-center gap-2">
                            <TextSetting
                                id="subtitles-server-key"
                                secret
                                value=""
                                placeholder={
                                    view.serverKeySaved
                                        ? t(`${P}.server_key_saved`)
                                        : undefined
                                }
                                onSave={(key) => save({}, key)}
                            />
                            {view.serverKeySaved ? (
                                <Button
                                    type="button"
                                    variant="outline"
                                    size="sm"
                                    onClick={() => save({}, '')}
                                >
                                    {t(`${P}.server_key_remove`)}
                                </Button>
                            ) : null}
                        </div>
                    </Field>
                </>
            ) : null}

            <Field
                settingId="vr.subtitles.language"
                label={t(`${P}.language`)}
                description={t(`${P}.language_description`)}
                controlId="subtitles-language"
            >
                <Choice
                    id="subtitles-language"
                    value={settings.language || DETECT}
                    items={[
                        { value: DETECT, label: t(`${P}.language_detect`) },
                        ...(settings.engine === 'download' &&
                        model?.languages.length
                            ? model.languages
                            : LANGUAGES
                        ).map((value) => ({
                            value,
                            label: languageName(value)
                        }))
                    ]}
                    onChange={(value) =>
                        save({ language: value === DETECT ? '' : value })
                    }
                />
            </Field>

            <Field
                settingId="vr.subtitles.voices"
                label={t(`${P}.voices`)}
                description={t(`${P}.voices_description`)}
                error={
                    downloadError(view.voiceModel) ??
                    (view.voiceError
                        ? t(`${P}.voices_failed`, { message: view.voiceError })
                        : undefined)
                }
            >
                <div className="space-y-2">
                    <Switch
                        checked={settings.separateVoices}
                        onCheckedChange={(checked) =>
                            save({ separateVoices: checked === true })
                        }
                    />
                    {settings.separateVoices
                        ? modelDownload(view.voiceModel)
                        : null}
                </div>
            </Field>

            <Field
                settingId="vr.subtitles.headset"
                label={t(`${P}.headset`)}
                description={t(`${P}.headset_description`)}
            >
                <Switch
                    checked={settings.hudEnabled}
                    onCheckedChange={(checked) =>
                        save({ hudEnabled: checked === true })
                    }
                />
            </Field>
            <Field
                settingId="vr.subtitles.position"
                label={t(`${P}.position`)}
                controlId="subtitles-position"
            >
                <Choice
                    id="subtitles-position"
                    value={settings.hudPosition}
                    items={POSITIONS.map((value) => ({
                        value,
                        label: t(`${P}.positions.${value}`)
                    }))}
                    onChange={(hudPosition) => save({ hudPosition })}
                />
            </Field>
            <Field
                settingId="vr.subtitles.text-size"
                label={t(`${P}.text_size`)}
                controlId="subtitles-text-size"
            >
                <NumberSetting
                    id="subtitles-text-size"
                    value={settings.hudTextPercent}
                    min={50}
                    max={200}
                    step={10}
                    onSave={(hudTextPercent) => save({ hudTextPercent })}
                />
            </Field>
            <Field
                settingId="vr.subtitles.opacity"
                label={t(`${P}.opacity`)}
                controlId="subtitles-opacity"
            >
                <NumberSetting
                    id="subtitles-opacity"
                    value={settings.hudOpacityPercent}
                    min={10}
                    max={100}
                    step={10}
                    onSave={(hudOpacityPercent) => save({ hudOpacityPercent })}
                />
            </Field>
            <Field
                settingId="vr.subtitles.seconds"
                label={t(`${P}.seconds`)}
                description={t(`${P}.seconds_description`)}
                controlId="subtitles-seconds"
            >
                <NumberSetting
                    id="subtitles-seconds"
                    value={settings.hudSeconds}
                    min={2}
                    max={30}
                    step={1}
                    onSave={(hudSeconds) => save({ hudSeconds })}
                />
            </Field>
            <Field
                settingId="vr.subtitles.headset-content"
                label={t(`${P}.headset_content`)}
                controlId="subtitles-headset-content"
            >
                <Choice
                    id="subtitles-headset-content"
                    value={settings.hudContent}
                    items={contents}
                    onChange={(hudContent) => save({ hudContent })}
                />
            </Field>
            <Field
                settingId="vr.subtitles.wrist-content"
                label={t(`${P}.wrist_content`)}
                description={t(`${P}.wrist_content_description`)}
                controlId="subtitles-wrist-content"
            >
                <Choice
                    id="subtitles-wrist-content"
                    value={settings.wristContent}
                    items={contents}
                    onChange={(wristContent) => save({ wristContent })}
                />
            </Field>

            <Field
                settingId="vr.subtitles.translate"
                label={t(`${P}.translate`)}
                description={t(`${P}.translate_description`)}
            >
                <Switch
                    checked={settings.translate}
                    onCheckedChange={(checked) =>
                        save({ translate: checked === true })
                    }
                />
            </Field>
            <Field
                settingId="vr.subtitles.translate-to"
                label={t(`${P}.translate_to`)}
                controlId="subtitles-translate-to"
            >
                <Choice
                    id="subtitles-translate-to"
                    value={settings.translateTo}
                    items={LANGUAGES.map((value) => ({
                        value,
                        label: languageName(value)
                    }))}
                    onChange={(translateTo) => save({ translateTo })}
                />
            </Field>
            <Field
                settingId="vr.subtitles.translate-skip"
                label={t(`${P}.translate_skip`)}
                description={t(`${P}.translate_skip_description`)}
                controlId="subtitles-translate-skip"
            >
                <TextSetting
                    id="subtitles-translate-skip"
                    value={settings.translateSkip.join(', ')}
                    onSave={(value) =>
                        save({ translateSkip: parseLanguageList(value) })
                    }
                />
            </Field>

            <SettingsSubtitleHistory
                view={view}
                onSave={(history) => save({ history })}
            />

            <Field
                settingId="vr.subtitles.storage"
                label={t(`${P}.storage`)}
                description={t(`${P}.storage_description`)}
            >
                <div className="space-y-1">
                    {files.length ? (
                        files.map((file) => (
                            <div
                                key={file.id}
                                className="flex items-center justify-between gap-2 text-sm"
                            >
                                <span>
                                    {t(`${P}.storage_item`, {
                                        name: file.name,
                                        size: file.sizeMb
                                    })}
                                </span>
                                <Button
                                    type="button"
                                    variant="outline"
                                    size="sm"
                                    onClick={() =>
                                        void run(
                                            commands.appLiveSubtitlesDownloadDelete(
                                                file.id
                                            )
                                        )
                                    }
                                >
                                    {t('common.actions.delete')}
                                </Button>
                            </div>
                        ))
                    ) : (
                        <span className="text-muted-foreground text-sm">
                            {t(`${P}.storage_empty`)}
                        </span>
                    )}
                </div>
            </Field>
        </SettingsCard>
    );
}
