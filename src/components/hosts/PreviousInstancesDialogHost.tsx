import { lazy, Suspense } from 'react';

import type { InstanceHistoryDialog as InstanceHistoryDialogComponent } from '@/components/dialogs/InstanceHistoryDialog';
import { usePreviousInstancesDialogStore } from '@/state/previousInstancesDialogStore';

// lazy() drops the dialog's row type parameter, so the cast restores it.
const InstanceHistoryDialog = lazy(() =>
    import('@/components/dialogs/InstanceHistoryDialog').then((module) => ({
        default: module.InstanceHistoryDialog
    }))
) as unknown as typeof InstanceHistoryDialogComponent;

export function PreviousInstancesDialogHost() {
    const dialog = usePreviousInstancesDialogStore((state) => state.dialog);
    const setRows = usePreviousInstancesDialogStore(
        (state) => state.setPreviousInstancesDialogRows
    );
    const setOpen = usePreviousInstancesDialogStore(
        (state) => state.setPreviousInstancesDialogOpen
    );

    if (!dialog.open) {
        return null;
    }

    return (
        <Suspense fallback={null}>
            <InstanceHistoryDialog
                open={dialog.open}
                onOpenChange={setOpen}
                title={dialog.title}
                instances={dialog.rows}
                onRowsChange={setRows}
                detailsOnly={dialog.detailsOnly}
            />
        </Suspense>
    );
}
