import { PlusIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import {
    optionalAvatarProvider,
    OPTIONAL_AVATAR_PROVIDERS
} from '@/domain/avatars/avatarProviders';
import { Button } from '@/ui/shadcn/button';

export function AvatarProviderSuggestions({
    providerList,
    onAdd,
    disabled = false
}: {
    providerList: readonly string[];
    onAdd: (url: string) => void;
    disabled?: boolean;
}) {
    const configured = new Set(
        providerList.map((url) => optionalAvatarProvider(url)?.url ?? url)
    );
    const available = OPTIONAL_AVATAR_PROVIDERS.filter(
        (provider) => !configured.has(provider.url)
    );
    const { t } = useTranslation();
    if (!available.length) return null;
    return (
        <div className="grid gap-2">
            <p className="text-muted-foreground text-xs">
                {t('dialog.avatar_database_provider.available_providers')}
            </p>
            <div className="flex flex-wrap gap-2">
                {available.map((provider) => (
                    <Button
                        key={provider.url}
                        type="button"
                        variant="outline"
                        size="sm"
                        disabled={disabled}
                        onClick={() => onAdd(provider.url)}
                    >
                        <PlusIcon data-icon="inline-start" />
                        {t(
                            'dialog.avatar_database_provider.add_named_provider',
                            { name: provider.name }
                        )}
                    </Button>
                ))}
            </div>
        </div>
    );
}
