import { Trash2Icon } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { formatDateFilter } from '@/lib/dateTime';
import {
    commands,
    type LiveSubtitlesView,
    type SubtitleHistoryRule,
    type SubtitleHistoryRuleKind,
    type SubtitleHistorySettings,
    type SubtitleLogPage
} from '@/platform/tauri/bindings';
import { openUserDialog, openWorldDialog } from '@/services/dialogService';
import { toast } from '@/services/toastService';
import { useModalStore } from '@/state/modalStore';
import { Button } from '@/ui/shadcn/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogHeader,
    DialogTitle,
    DialogTrigger
} from '@/ui/shadcn/dialog';
import { Input } from '@/ui/shadcn/input';
import {
    NumberField,
    NumberFieldDecrement,
    NumberFieldGroup,
    NumberFieldIncrement,
    NumberFieldInput
} from '@/ui/shadcn/number-field';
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
import {
    joinKeep,
    KEEP_UNITS,
    type KeepUnit,
    parseRuleTarget,
    splitKeep
} from './subtitleHistoryRules';

const P = 'view.settings.vr.subtitles.history';
const SEARCH_DELAY_MS = 300;
const EMPTY_PAGE: SubtitleLogPage = { lines: [], visits: [], hasMore: false };
const RULE_KINDS: SubtitleHistoryRuleKind[] = [
    'user',
    'friends',
    'group',
    'watchedGroups',
    'world',
    'access'
];
const ACCESS_TYPES = [
    'public',
    'friends+',
    'friends',
    'invite+',
    'invite',
    'group'
];
/** Translation keys cannot hold a plus sign. */
const accessKey = (access: string) => access.replace('+', '_plus');

function showError(error: unknown) {
    toast.add({
        type: 'error',
        title: error instanceof Error ? error.message : String(error)
    });
}

function Picker<T extends string>({
    value,
    items,
    label,
    className,
    onChange
}: {
    value: T;
    items: { value: T; label: string }[];
    label: string;
    className?: string;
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
            <SelectTrigger aria-label={label} className={className}>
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

function KeepPicker({
    hours,
    onChange
}: {
    hours: number | null;
    onChange: (hours: number | null) => void;
}) {
    const { t } = useTranslation();
    const { unit, amount } = splitKeep(hours);
    return (
        <div className="flex items-center gap-2">
            {unit === 'hours' || unit === 'days' ? (
                <NumberField
                    value={amount}
                    min={1}
                    max={unit === 'hours' ? 999 : 36500}
                    step={1}
                    className="w-28"
                    onValueCommitted={(next) => {
                        if (next !== null) onChange(joinKeep(unit, next));
                    }}
                >
                    <NumberFieldGroup>
                        <NumberFieldDecrement />
                        <NumberFieldInput aria-label={t(`${P}.keep_amount`)} />
                        <NumberFieldIncrement />
                    </NumberFieldGroup>
                </NumberField>
            ) : null}
            <Picker<KeepUnit>
                value={unit}
                label={t(`${P}.keep_unit`)}
                className="w-36"
                items={KEEP_UNITS.map((value) => ({
                    value,
                    label: t(`${P}.keep_units.${value}`)
                }))}
                onChange={(next) => onChange(joinKeep(next, amount))}
            />
        </div>
    );
}

function RuleForm({ onAdd }: { onAdd: (rule: SubtitleHistoryRule) => void }) {
    const { t } = useTranslation();
    const [kind, setKind] = useState<SubtitleHistoryRuleKind>('user');
    const [target, setTarget] = useState('');
    const [label, setLabel] = useState('');
    const [access, setAccess] = useState('public');
    const [keepHours, setKeepHours] = useState<number | null>(30 * 24);

    const needsTarget = kind === 'user' || kind === 'group' || kind === 'world';
    const value =
        kind === 'access'
            ? access
            : needsTarget
              ? parseRuleTarget(kind, target)
              : '';

    return (
        <div className="flex flex-wrap items-center gap-2">
            <Picker
                value={kind}
                label={t(`${P}.rule_kind`)}
                className="w-56"
                items={RULE_KINDS.map((item) => ({
                    value: item,
                    label: t(`${P}.kinds.${item}`)
                }))}
                onChange={(next) => {
                    setKind(next);
                    setTarget('');
                    setLabel('');
                }}
            />
            {needsTarget ? (
                <>
                    <Input
                        value={target}
                        aria-label={t(`${P}.rule_target`)}
                        placeholder={t(`${P}.rule_target`)}
                        autoComplete="off"
                        className="w-64 font-mono"
                        onChange={(event) => setTarget(event.target.value)}
                    />
                    <Input
                        value={label}
                        aria-label={t(`${P}.rule_label`)}
                        placeholder={t(`${P}.rule_label`)}
                        autoComplete="off"
                        className="w-40"
                        onChange={(event) => setLabel(event.target.value)}
                    />
                </>
            ) : null}
            {kind === 'access' ? (
                <Picker
                    value={access}
                    label={t(`${P}.kinds.access`)}
                    className="w-36"
                    items={ACCESS_TYPES.map((item) => ({
                        value: item,
                        label: t(`${P}.access.${accessKey(item)}`)
                    }))}
                    onChange={setAccess}
                />
            ) : null}
            <KeepPicker hours={keepHours} onChange={setKeepHours} />
            <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={value === null}
                onClick={() => {
                    if (value === null) return;
                    onAdd({ kind, value, label: label.trim(), keepHours });
                    setTarget('');
                    setLabel('');
                }}
            >
                {t(`${P}.rule_add`)}
            </Button>
        </div>
    );
}

function SavedSubtitles({ total }: { total: number }) {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);
    const [search, setSearch] = useState('');
    const [page, setPage] = useState<SubtitleLogPage>(EMPTY_PAGE);
    const [busy, setBusy] = useState(false);

    useEffect(() => {
        if (!open) {
            return undefined;
        }
        let active = true;
        setBusy(true);
        const timer = window.setTimeout(
            () => {
                commands
                    .appLiveSubtitlesHistory(search, null)
                    .then((next) => {
                        if (active) setPage(next);
                    })
                    .catch((error: unknown) => {
                        if (active) showError(error);
                    })
                    .finally(() => {
                        if (active) setBusy(false);
                    });
            },
            search ? SEARCH_DELAY_MS : 0
        );
        return () => {
            active = false;
            window.clearTimeout(timer);
        };
    }, [open, search]);

    async function loadOlder() {
        const last = page.lines.at(-1);
        if (!last) return;
        setBusy(true);
        try {
            const next = await commands.appLiveSubtitlesHistory(
                search,
                last.id
            );
            // A new search may have replaced the lines in the meantime.
            setPage((current) =>
                current.lines.at(-1)?.id === last.id
                    ? {
                          lines: [...current.lines, ...next.lines],
                          visits: [
                              ...current.visits,
                              ...next.visits.filter(
                                  ({ id }) =>
                                      !current.visits.some(
                                          (visit) => visit.id === id
                                      )
                              )
                          ],
                          hasMore: next.hasMore
                      }
                    : current
            );
        } catch (error) {
            showError(error);
        } finally {
            setBusy(false);
        }
    }

    async function remove(id: number) {
        try {
            await commands.appLiveSubtitlesHistoryDelete(id);
            setPage((current) => ({
                ...current,
                lines: current.lines.filter((line) => line.id !== id)
            }));
        } catch (error) {
            showError(error);
        }
    }

    async function clear() {
        const confirmed = await useModalStore.getState().confirm({
            title: t(`${P}.clear_title`),
            description: t(`${P}.clear_description`),
            confirmText: t(`${P}.clear`),
            cancelText: t('common.actions.cancel')
        });
        if (!confirmed.ok) return;
        try {
            await commands.appLiveSubtitlesHistoryClear();
            setPage(EMPTY_PAGE);
        } catch (error) {
            showError(error);
        }
    }

    const visits = new Map(page.visits.map((visit) => [visit.id, visit]));
    return (
        <div className="flex items-center gap-2">
            <Dialog open={open} onOpenChange={setOpen}>
                <DialogTrigger
                    render={
                        <Button type="button" variant="outline" size="sm">
                            {t(`${P}.view`)}
                        </Button>
                    }
                />
                <DialogContent className="sm:max-w-3xl">
                    <DialogHeader>
                        <DialogTitle>{t(`${P}.saved`)}</DialogTitle>
                        <DialogDescription>
                            {t(`${P}.viewer_description`)}
                        </DialogDescription>
                    </DialogHeader>
                    <Input
                        value={search}
                        aria-label={t(`${P}.search`)}
                        placeholder={t(`${P}.search`)}
                        autoComplete="off"
                        onChange={(event) => setSearch(event.target.value)}
                    />
                    <div className="max-h-[60vh] min-h-32 overflow-y-auto rounded-md border">
                        {page.lines.length === 0 ? (
                            <p className="text-muted-foreground p-3 text-sm">
                                {busy ? t('common.loading') : t(`${P}.empty`)}
                            </p>
                        ) : null}
                        {page.lines.map((line, index) => {
                            const visit = visits.get(line.visitId);
                            const previous = page.lines[index - 1];
                            const sameVisit =
                                previous &&
                                visits.get(previous.visitId)?.location ===
                                    visit?.location;
                            return (
                                <div key={line.id}>
                                    {visit && !sameVisit ? (
                                        <div className="bg-muted/60 border-b px-3 py-2 text-xs">
                                            <button
                                                type="button"
                                                className="font-medium hover:underline"
                                                onClick={() =>
                                                    openWorldDialog({
                                                        worldId: visit.worldId,
                                                        title: visit.worldName
                                                    })
                                                }
                                            >
                                                {visit.worldName ||
                                                    visit.worldId}
                                            </button>
                                            {visit.people.length ? (
                                                <div className="text-muted-foreground mt-1 flex max-h-16 flex-wrap gap-x-2 overflow-y-auto">
                                                    {visit.people.map(
                                                        (person) => (
                                                            <button
                                                                key={
                                                                    person.userId
                                                                }
                                                                type="button"
                                                                className="hover:underline"
                                                                onClick={() =>
                                                                    openUserDialog(
                                                                        {
                                                                            userId: person.userId,
                                                                            title: person.displayName
                                                                        }
                                                                    )
                                                                }
                                                            >
                                                                {
                                                                    person.displayName
                                                                }
                                                            </button>
                                                        )
                                                    )}
                                                </div>
                                            ) : null}
                                        </div>
                                    ) : null}
                                    <div className="flex items-start gap-3 border-b px-3 py-2 text-sm">
                                        <span className="text-muted-foreground shrink-0 text-xs">
                                            {formatDateFilter(
                                                line.createdAt,
                                                'long'
                                            )}
                                        </span>
                                        <span className="min-w-0 flex-1 break-words">
                                            {line.text}
                                            {line.translation ? (
                                                <span className="text-muted-foreground block">
                                                    {line.translation}
                                                </span>
                                            ) : null}
                                        </span>
                                        <Button
                                            type="button"
                                            variant="ghost"
                                            size="icon-sm"
                                            aria-label={t(
                                                'common.actions.delete'
                                            )}
                                            onClick={() => void remove(line.id)}
                                        >
                                            <Trash2Icon />
                                        </Button>
                                    </div>
                                </div>
                            );
                        })}
                        {page.hasMore ? (
                            <div className="p-2 text-center">
                                <Button
                                    type="button"
                                    variant="outline"
                                    size="sm"
                                    disabled={busy}
                                    onClick={() => void loadOlder()}
                                >
                                    {t(`${P}.older`)}
                                </Button>
                            </div>
                        ) : null}
                    </div>
                </DialogContent>
            </Dialog>
            <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={!total}
                onClick={() => void clear()}
            >
                {t(`${P}.clear`)}
            </Button>
        </div>
    );
}

// The bindings mark these fields optional because the backend accepts partial
// input, but it always returns every field.
type LoadedHistorySettings = Required<
    Omit<SubtitleHistorySettings, 'rules'>
> & { rules: Required<SubtitleHistoryRule>[] };

/** Fork: which subtitles are saved on this PC, and for how long. */
export function SettingsSubtitleHistory({
    view,
    onSave
}: {
    view: LiveSubtitlesView;
    onSave: (history: SubtitleHistorySettings) => void;
}) {
    const { t } = useTranslation();
    const history = view.settings.history as LoadedHistorySettings;

    /** Shorter times and new rules can delete lines that are already saved. */
    async function saveRules(changes: Partial<SubtitleHistorySettings>) {
        if (view.historyLines) {
            const confirmed = await useModalStore.getState().confirm({
                title: t(`${P}.change_title`),
                description: t(`${P}.change_description`),
                confirmText: t('common.actions.save'),
                cancelText: t('common.actions.cancel')
            });
            if (!confirmed.ok) return;
        }
        onSave({ ...history, ...changes });
    }

    function ruleName(rule: Required<SubtitleHistoryRule>): string {
        const kind = t(`${P}.kinds.${rule.kind}`);
        if (rule.kind === 'access') {
            return `${kind}: ${t(`${P}.access.${accessKey(rule.value)}`)}`;
        }
        const target = rule.label || rule.value;
        return target ? `${kind}: ${target}` : kind;
    }

    return (
        <>
            <Field
                settingId="vr.subtitles.history"
                label={t(`${P}.enabled`)}
                description={t(`${P}.enabled_description`)}
                error={view.historyError ?? undefined}
            >
                <Switch
                    checked={history.enabled}
                    onCheckedChange={(checked) =>
                        onSave({ ...history, enabled: checked === true })
                    }
                />
            </Field>
            <Field
                settingId="vr.subtitles.history-keep"
                label={t(`${P}.keep`)}
                description={t(`${P}.keep_description`)}
            >
                <KeepPicker
                    hours={history.keepHours}
                    onChange={(keepHours) => void saveRules({ keepHours })}
                />
            </Field>
            <Field
                settingId="vr.subtitles.history-rules"
                label={t(`${P}.rules`)}
                description={t(`${P}.rules_description`)}
            >
                <div className="space-y-2">
                    {history.rules.map((rule) => (
                        <div
                            key={`${rule.kind}:${rule.value}`}
                            className="flex flex-wrap items-center gap-2 text-sm"
                        >
                            <span
                                className="min-w-0 flex-1 truncate"
                                title={rule.value || undefined}
                            >
                                {ruleName(rule)}
                            </span>
                            <KeepPicker
                                hours={rule.keepHours}
                                onChange={(keepHours) =>
                                    void saveRules({
                                        rules: history.rules.map((other) =>
                                            other === rule
                                                ? { ...rule, keepHours }
                                                : other
                                        )
                                    })
                                }
                            />
                            <Button
                                type="button"
                                variant="ghost"
                                size="icon-sm"
                                aria-label={t('common.actions.delete')}
                                onClick={() =>
                                    void saveRules({
                                        rules: history.rules.filter(
                                            (other) => other !== rule
                                        )
                                    })
                                }
                            >
                                <Trash2Icon />
                            </Button>
                        </div>
                    ))}
                    <RuleForm
                        onAdd={(rule) =>
                            void saveRules({ rules: [...history.rules, rule] })
                        }
                    />
                </div>
            </Field>
            <Field
                settingId="vr.subtitles.history-saved"
                label={t(`${P}.saved`)}
                description={t(`${P}.saved_description`, {
                    count: view.historyLines
                })}
            >
                <SavedSubtitles total={view.historyLines} />
            </Field>
        </>
    );
}
