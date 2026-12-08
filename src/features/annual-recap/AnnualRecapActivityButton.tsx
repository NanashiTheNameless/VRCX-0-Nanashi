import { CalendarHeartIcon, ChevronDownIcon } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { useRuntimeStore } from '@/state/runtimeStore';
import { Button } from '@/ui/shadcn/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuGroup,
    DropdownMenuItem,
    DropdownMenuTrigger
} from '@/ui/shadcn/dropdown-menu';

import { listAnnualRecapYears } from './annualRecapData';
import { ANNUAL_RECAP_NS } from './annualRecapI18n';
import {
    openAnnualRecapPrompt,
    openAnnualRecapYear
} from './annualRecapWarmup';

function useRecapYears(ownerUserId: string): number[] {
    const [years, setYears] = useState<number[]>([]);
    useEffect(() => {
        if (!ownerUserId) {
            setYears([]);
            return undefined;
        }
        let live = true;
        listAnnualRecapYears(ownerUserId, Date.now()).then(
            (found) => {
                if (live) {
                    setYears(found);
                }
            },
            (error: unknown) => {
                console.warn('Failed to list annual recap years:', error);
            }
        );
        return () => {
            live = false;
        };
    }, [ownerUserId]);
    return years;
}

export function AnnualRecapActivityButton() {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    const ownerUserId = useRuntimeStore(
        (state) => state.auth.currentUserId ?? ''
    );
    const years = useRecapYears(ownerUserId);
    const label = (
        <>
            <CalendarHeartIcon
                data-icon="inline-start"
                className="text-primary"
            />
            {t('title_bar_label')}
        </>
    );

    if (years.length < 2) {
        const [onlyYear] = years;
        return (
            <Button
                type="button"
                variant="outline"
                onClick={() => {
                    if (onlyYear === undefined) {
                        openAnnualRecapPrompt();
                    } else {
                        openAnnualRecapYear(onlyYear);
                    }
                }}
            >
                {label}
            </Button>
        );
    }
    return (
        <DropdownMenu>
            <DropdownMenuTrigger
                render={
                    <Button type="button" variant="outline">
                        {label}
                        <ChevronDownIcon data-icon="inline-end" />
                    </Button>
                }
            />
            <DropdownMenuContent align="end" className="w-40">
                <DropdownMenuGroup>
                    {years.map((year) => (
                        <DropdownMenuItem
                            key={year}
                            onClick={() => {
                                openAnnualRecapYear(year);
                            }}
                        >
                            {t('year_option', { year })}
                        </DropdownMenuItem>
                    ))}
                </DropdownMenuGroup>
            </DropdownMenuContent>
        </DropdownMenu>
    );
}
