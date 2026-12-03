import { useTranslation } from 'react-i18next';

import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogHeader,
    DialogTitle
} from '@/ui/shadcn/dialog';

import { InstanceHistoryListPanel } from './previous-instances-table/InstanceHistoryListPanel';
import {
    formatPreviousInstanceCount,
    type PreviousInstanceRow
} from './previous-instances-table/previousInstancesRows';
import {
    instanceDetailsSummary,
    PreviousInstanceDetailsPanel
} from './previous-instances-table/PreviousInstancesViewParts';

type PreviousInstancesTableDialogProps<TRow extends PreviousInstanceRow> = {
    detailsOnly?: boolean;
    instances?: TRow[];
    onOpenChange: (open: boolean) => void;
    onRowsChange?: ((rows: TRow[]) => void) | null;
    open: boolean;
    title?: string;
};

function PreviousInstancesTableDialog<TRow extends PreviousInstanceRow>({
    open,
    onOpenChange,
    title = 'Instance History',
    instances = [],
    onRowsChange = null,
    detailsOnly = false
}: PreviousInstancesTableDialogProps<TRow>) {
    const { t } = useTranslation();
    const detailRow = detailsOnly ? instances[0] || null : null;
    const dialogTitle = detailsOnly
        ? t('dialog.previous_instances.info')
        : title;
    const dialogDescription = detailsOnly
        ? instanceDetailsSummary(detailRow, t)
        : t('dialog.previous_instances.label.recorded_instance_visits_count', {
              count: formatPreviousInstanceCount(instances.length)
          });

    return (
        <Dialog open={open} onOpenChange={onOpenChange}>
            <DialogContent className="flex max-h-[90vh] flex-col overflow-hidden sm:max-w-[min(92vw,72rem)]">
                <DialogHeader>
                    <DialogTitle>{dialogTitle}</DialogTitle>
                    <DialogDescription>{dialogDescription}</DialogDescription>
                </DialogHeader>
                {detailsOnly ? (
                    <PreviousInstanceDetailsPanel
                        row={detailRow}
                        showTitle={false}
                        className="flex-1"
                    />
                ) : (
                    <InstanceHistoryListPanel
                        instances={instances}
                        variant="world"
                        onRowsChange={onRowsChange}
                        className="flex-1"
                    />
                )}
            </DialogContent>
        </Dialog>
    );
}

export { PreviousInstancesTableDialog };
