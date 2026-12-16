import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import { WizardProgress, WizardStep } from '@/components/WizardSteps';
import type { FeedLoggerSession } from '@/platform/tauri/bindings';
import { Button } from '@/ui/shadcn/button';
import { Field, FieldLabel } from '@/ui/shadcn/field';
import { Input } from '@/ui/shadcn/input';

import {
    SETUP_STEPS,
    type RunAction,
    type SetupStep
} from './offlineRecordModel';
import { VrchatLoginForm } from './VrchatLoginForm';

export function SetupWizard({
    step,
    busy,
    session,
    savedCredentialsAvailable,
    error,
    onOpenBackup,
    onConnect,
    onCancelSetup,
    run
}: {
    step: SetupStep;
    busy: boolean;
    session: FeedLoggerSession | null;
    savedCredentialsAvailable: boolean;
    error: string;
    onOpenBackup: () => void;
    onConnect: (address: string, password: string) => void;
    onCancelSetup: () => void;
    run: RunAction;
}) {
    const { t } = useTranslation();
    const [address, setAddress] = useState('');
    const [password, setPassword] = useState('');
    const [enteringPassword, setEnteringPassword] = useState(false);
    const currentStep: SetupStep = step === 2 && enteringPassword ? 3 : step;

    return (
        <div className="flex flex-col gap-5">
            <WizardProgress
                step={currentStep}
                total={SETUP_STEPS}
                label={t('offline_record.setup.progress', {
                    current: currentStep,
                    total: SETUP_STEPS
                })}
            />
            {currentStep === 1 ? (
                <WizardStep
                    title={t('offline_record.setup.backup_title')}
                    description={t('offline_record.setup.backup_description')}
                    actions={
                        <Button type="button" onClick={onOpenBackup}>
                            {t('offline_record.open_backup')}
                        </Button>
                    }
                />
            ) : null}
            {currentStep === 2 ? (
                <WizardStep
                    title={t('offline_record.setup.address_title')}
                    description={t('offline_record.setup.address_description')}
                    actions={
                        <Button
                            type="button"
                            disabled={!address.trim()}
                            onClick={() => setEnteringPassword(true)}
                        >
                            {t('offline_record.next')}
                        </Button>
                    }
                >
                    <Field>
                        <FieldLabel htmlFor="offline-record-address">
                            {t('offline_record.address')}
                        </FieldLabel>
                        <Input
                            id="offline-record-address"
                            value={address}
                            placeholder="http://192.168.1.10:8787"
                            onChange={(event) => setAddress(event.target.value)}
                        />
                    </Field>
                </WizardStep>
            ) : null}
            {currentStep === 3 ? (
                <WizardStep
                    title={t('offline_record.setup.password_title')}
                    description={t('offline_record.setup.password_description')}
                    actions={
                        <>
                            <Button
                                type="button"
                                variant="outline"
                                disabled={busy}
                                onClick={() => setEnteringPassword(false)}
                            >
                                {t('offline_record.back')}
                            </Button>
                            <Button
                                type="button"
                                disabled={busy || !password}
                                onClick={() =>
                                    onConnect(address.trim(), password)
                                }
                            >
                                {t('offline_record.connect')}
                            </Button>
                        </>
                    }
                >
                    <Field data-disabled={busy}>
                        <FieldLabel htmlFor="offline-record-password">
                            {t('offline_record.password')}
                        </FieldLabel>
                        <Input
                            id="offline-record-password"
                            type="password"
                            value={password}
                            disabled={busy}
                            onChange={(event) =>
                                setPassword(event.target.value)
                            }
                        />
                    </Field>
                    {error ? (
                        <p className="text-destructive text-xs leading-relaxed">
                            {error}
                        </p>
                    ) : null}
                </WizardStep>
            ) : null}
            {currentStep === 4 && session ? (
                <WizardStep
                    title={t('offline_record.setup.login_title')}
                    description={t('offline_record.setup.login_description')}
                    actions={
                        <Button
                            type="button"
                            variant="ghost"
                            size="sm"
                            className="text-muted-foreground"
                            disabled={busy}
                            onClick={onCancelSetup}
                        >
                            {t('offline_record.disconnect')}
                        </Button>
                    }
                >
                    <VrchatLoginForm
                        session={session}
                        busy={busy}
                        savedCredentialsAvailable={savedCredentialsAvailable}
                        run={run}
                    />
                </WizardStep>
            ) : null}
        </div>
    );
}
