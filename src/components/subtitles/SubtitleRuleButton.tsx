import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import {
    commands,
    type SubtitleHistoryRule,
    type SubtitleHistoryRuleKind
} from '@/platform/tauri/bindings';
import { toast } from '@/services/toastService';
import { Button } from '@/ui/shadcn/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle
} from '@/ui/shadcn/dialog';

import { withRule, withoutRule } from './subtitleHistoryRules';
import { SubtitleKeepPicker } from './SubtitleKeepPicker';

const P = 'view.settings.vr.subtitles.history';
const DEFAULT_KEEP_HOURS = 30 * 24;

type RuleTarget = {
    kind: Extract<SubtitleHistoryRuleKind, 'user' | 'group' | 'world'>;
    id: string;
    label: string;
};

/** Fork: a subtitle keeping rule for this user, group or world. Only shown
 * while subtitles are saved. */
export function SubtitleRuleButton({ kind, id, label }: RuleTarget) {
    const { t } = useTranslation();
    const [saving, setSaving] = useState(false);
    const [rule, setRule] = useState<SubtitleHistoryRule | null>(null);
    const [open, setOpen] = useState(false);
    const [keepHours, setKeepHours] = useState<number | null>(
        DEFAULT_KEEP_HOURS
    );
    const [busy, setBusy] = useState(false);

    useEffect(() => {
        let active = true;
        setSaving(false);
        setRule(null);
        setOpen(false);
        async function load() {
            try {
                const view = await commands.appLiveSubtitlesGet();
                if (!active) return;
                const history = view.settings.history;
                setSaving(view.supported && history?.enabled === true);
                setRule(
                    history?.rules?.find(
                        (item) => item.kind === kind && item.value === id
                    ) ?? null
                );
            } catch {
                // Without the settings there is nothing to offer.
            }
        }
        void load();
        return () => {
            active = false;
        };
    }, [kind, id]);

    if (!saving) {
        return null;
    }

    async function save(next: SubtitleHistoryRule | null) {
        setBusy(true);
        try {
            // Read again, because the settings page may have changed it.
            const { settings } = await commands.appLiveSubtitlesGet();
            const rules = settings.history?.rules ?? [];
            await commands.appLiveSubtitlesSet(
                {
                    ...settings,
                    history: {
                        ...settings.history,
                        rules: next
                            ? withRule(rules, next)
                            : withoutRule(rules, kind, id)
                    }
                },
                null
            );
            setRule(next);
            setOpen(false);
        } catch (error) {
            toast.add({
                type: 'error',
                title: error instanceof Error ? error.message : String(error)
            });
        } finally {
            setBusy(false);
        }
    }

    return (
        <>
            <Button
                type="button"
                variant="outline"
                size="sm"
                aria-pressed={rule !== null}
                onClick={() => {
                    const saved = rule?.keepHours;
                    setKeepHours(
                        saved === undefined ? DEFAULT_KEEP_HOURS : saved
                    );
                    setOpen(true);
                }}
            >
                {t(`${P}.${rule ? 'rule_edit_here' : 'rule_add_here'}`)}
            </Button>
            <Dialog open={open} onOpenChange={setOpen}>
                <DialogContent>
                    <DialogHeader>
                        <DialogTitle>
                            {t(`${P}.rule_title`, { name: label || id })}
                        </DialogTitle>
                        <DialogDescription>
                            {t(`${P}.rule_here_descriptions.${kind}`)}{' '}
                            {t(`${P}.rule_here_warning`)}
                        </DialogDescription>
                    </DialogHeader>
                    <SubtitleKeepPicker
                        hours={keepHours}
                        onChange={setKeepHours}
                    />
                    <DialogFooter>
                        {rule ? (
                            <Button
                                type="button"
                                variant="outline"
                                disabled={busy}
                                onClick={() => void save(null)}
                            >
                                {t(`${P}.rule_remove`)}
                            </Button>
                        ) : null}
                        <Button
                            type="button"
                            disabled={busy}
                            onClick={() =>
                                void save({ kind, value: id, label, keepHours })
                            }
                        >
                            {t('common.actions.save')}
                        </Button>
                    </DialogFooter>
                </DialogContent>
            </Dialog>
        </>
    );
}
