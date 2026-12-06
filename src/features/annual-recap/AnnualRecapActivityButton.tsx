import { CalendarHeartIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { Button } from '@/ui/shadcn/button';

import { ANNUAL_RECAP_NS } from './annualRecapI18n';
import { openAnnualRecapPrompt } from './annualRecapWarmup';

export function AnnualRecapActivityButton() {
    const { t } = useTranslation(ANNUAL_RECAP_NS);
    return (
        <Button type="button" variant="outline" onClick={openAnnualRecapPrompt}>
            <CalendarHeartIcon
                data-icon="inline-start"
                className="text-primary"
            />
            {t('title_bar_label')}
        </Button>
    );
}
