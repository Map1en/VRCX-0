import { useTranslation } from 'react-i18next';

import { userStatusLabel } from '@/shared/utils/userStatus';
import {
    Field,
    FieldDescription,
    FieldGroup,
    FieldLabel,
    FieldLegend,
    FieldSet
} from '@/ui/shadcn/field';
import { Input } from '@/ui/shadcn/input';
import {
    Select,
    SelectContent,
    SelectGroup,
    SelectItem,
    SelectTrigger,
    SelectValue
} from '@/ui/shadcn/select';
import { Switch } from '@/ui/shadcn/switch';

import { statusOptions } from '../toolsDialogUtils';

const I18N_ROOT = 'view.tools.social_automation';

type PresenceRuleActionFieldsProps = {
    idPrefix: string;
    disabled?: boolean;
    status?: string;
    statusDescriptionEnabled: boolean;
    statusDescription: string;
    pronounsEnabled: boolean;
    pronouns: string;
    onStatusChange: (status: string) => void;
    onStatusDescriptionEnabledChange: (enabled: boolean) => void;
    onStatusDescriptionChange: (statusDescription: string) => void;
    onPronounsEnabledChange: (enabled: boolean) => void;
    onPronounsChange: (pronouns: string) => void;
};

function TextActionSwitch({
    id,
    label,
    checked,
    disabled,
    onCheckedChange
}: {
    id: string;
    label: string;
    checked: boolean;
    disabled?: boolean;
    onCheckedChange: (checked: boolean) => void;
}) {
    return (
        <Field
            orientation="horizontal"
            className="w-auto"
            data-disabled={disabled}
        >
            <Switch
                id={id}
                checked={checked}
                disabled={disabled}
                onCheckedChange={onCheckedChange}
            />
            <FieldLabel htmlFor={id}>{label}</FieldLabel>
        </Field>
    );
}

function TextActionInput({
    id,
    label,
    value,
    placeholder,
    disabled,
    onChange
}: {
    id: string;
    label: string;
    value: string;
    placeholder?: string;
    disabled?: boolean;
    onChange: (value: string) => void;
}) {
    return (
        <Field className="sm:max-w-md">
            <div className="flex min-w-0 items-center gap-2">
                <Input
                    id={id}
                    className="min-w-0"
                    value={value}
                    maxLength={32}
                    disabled={disabled}
                    placeholder={placeholder}
                    aria-label={label}
                    onChange={(event) => onChange(event.target.value)}
                />
                <FieldDescription className="shrink-0 text-xs tabular-nums">
                    {value.length}/32
                </FieldDescription>
            </div>
        </Field>
    );
}

export function PresenceRuleActionFields({
    idPrefix,
    disabled,
    status,
    statusDescriptionEnabled,
    statusDescription,
    pronounsEnabled,
    pronouns,
    onStatusChange,
    onStatusDescriptionEnabledChange,
    onStatusDescriptionChange,
    onPronounsEnabledChange,
    onPronounsChange
}: PresenceRuleActionFieldsProps) {
    const { t } = useTranslation();
    const statusId = `${idPrefix}-status-action`;

    return (
        <FieldSet
            className="border-t pt-4"
            disabled={disabled}
            data-disabled={disabled}
        >
            <FieldLegend variant="label">
                {t(`${I18N_ROOT}.status`)}
            </FieldLegend>
            <FieldGroup className="gap-3">
                <div className="flex flex-wrap items-center gap-x-5 gap-y-3">
                    <Field className="w-full sm:w-60">
                        <Select
                            value={status || 'no-change'}
                            disabled={disabled}
                            onValueChange={(value) =>
                                onStatusChange(value ?? '')
                            }
                            items={[
                                {
                                    value: 'no-change',
                                    label: t(`${I18N_ROOT}.do_not_change`)
                                },
                                ...statusOptions.map((statusOption) => ({
                                    value: statusOption,
                                    label: userStatusLabel(statusOption, t)
                                }))
                            ]}
                        >
                            <SelectTrigger
                                id={statusId}
                                aria-label={t(`${I18N_ROOT}.status`)}
                            >
                                <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                                <SelectGroup>
                                    <SelectItem value="no-change">
                                        {t(`${I18N_ROOT}.do_not_change`)}
                                    </SelectItem>
                                    {statusOptions.map((statusOption) => (
                                        <SelectItem
                                            key={statusOption}
                                            value={statusOption}
                                        >
                                            {userStatusLabel(statusOption, t)}
                                        </SelectItem>
                                    ))}
                                </SelectGroup>
                            </SelectContent>
                        </Select>
                    </Field>
                    <TextActionSwitch
                        id={`${idPrefix}-status-description-action`}
                        label={t(`${I18N_ROOT}.signature`)}
                        checked={statusDescriptionEnabled}
                        disabled={disabled}
                        onCheckedChange={onStatusDescriptionEnabledChange}
                    />
                    <TextActionSwitch
                        id={`${idPrefix}-pronouns-action`}
                        label={t(`${I18N_ROOT}.pronouns`)}
                        checked={pronounsEnabled}
                        disabled={disabled}
                        onCheckedChange={onPronounsEnabledChange}
                    />
                </div>
                {statusDescriptionEnabled ? (
                    <TextActionInput
                        id={`${idPrefix}-status-description-input`}
                        label={t(`${I18N_ROOT}.signature`)}
                        value={statusDescription}
                        placeholder={t(
                            'view.settings.general.automation.status_description_placeholder'
                        )}
                        disabled={disabled}
                        onChange={onStatusDescriptionChange}
                    />
                ) : null}
                {pronounsEnabled ? (
                    <TextActionInput
                        id={`${idPrefix}-pronouns-input`}
                        label={t(`${I18N_ROOT}.pronouns`)}
                        value={pronouns}
                        disabled={disabled}
                        onChange={onPronounsChange}
                    />
                ) : null}
            </FieldGroup>
        </FieldSet>
    );
}
