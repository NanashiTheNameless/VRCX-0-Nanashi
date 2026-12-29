import { useTranslation } from 'react-i18next';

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

import {
    joinKeep,
    KEEP_UNITS,
    type KeepUnit,
    splitKeep
} from './subtitleHistoryRules';

const P = 'view.settings.vr.subtitles.history';

export function SubtitlePicker<T extends string>({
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

/** Hours to keep subtitles: 0 never saves, null keeps forever. */
export function SubtitleKeepPicker({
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
            <SubtitlePicker<KeepUnit>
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
