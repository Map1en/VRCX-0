import { CheckCircle2Icon } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import { SettingsCard } from '@/components/layout/SettingsCard';
import { openExternalLink } from '@/services/entityMediaService';
import { submitTelemetryFeedback } from '@/services/telemetry/telemetryEvent';
import { toast } from '@/services/toastService';
import {
    MAX_FEEDBACK_CONTACT_LENGTH,
    MAX_FEEDBACK_MESSAGE_LENGTH
} from '@/shared/constants/feedback';
import { links } from '@/shared/constants/link';
import {
    composeFeedbackContent,
    feedbackCooldownRemainingMs,
    useFeedbackDraftStore
} from '@/state/feedbackDraftStore';
import { Button } from '@/ui/shadcn/button';
import { Input } from '@/ui/shadcn/input';
import { Textarea } from '@/ui/shadcn/textarea';

import { SettingsTabContent } from '../SettingsViewParts';

const COUNTER_VISIBLE_LENGTH = Math.round(MAX_FEEDBACK_MESSAGE_LENGTH * 0.8);

const COMPOSER_CLASS =
    '[&>[data-slot=card]]:transition-[box-shadow] [&>[data-slot=card]]:duration-150 [&:has(:is(textarea,input):focus-visible)>[data-slot=card]]:ring-ring/50 [&:has(:is(textarea,input):focus-visible)>[data-slot=card]]:ring-3';
const STATUS_ANIMATION =
    'animate-in fade-in-0 slide-in-from-bottom-1 duration-200 ease-[cubic-bezier(0.23,1,0.32,1)] motion-reduce:animate-none';

export function SettingsFeedbackTab() {
    const { t } = useTranslation();
    const draft = useFeedbackDraftStore((state) => state.draft);
    const contact = useFeedbackDraftStore((state) => state.contact);
    const submitting = useFeedbackDraftStore((state) => state.submitting);
    const thanksVisible = useFeedbackDraftStore((state) => state.thanksVisible);
    const submittedAt = useFeedbackDraftStore((state) => state.submittedAt);
    const setDraft = useFeedbackDraftStore((state) => state.setDraft);
    const setContact = useFeedbackDraftStore((state) => state.setContact);
    const setSubmitting = useFeedbackDraftStore((state) => state.setSubmitting);
    const markSubmitted = useFeedbackDraftStore((state) => state.markSubmitted);
    const [now, setNow] = useState(() => Date.now());

    const cooldownRemaining = feedbackCooldownRemainingMs(submittedAt, now);

    useEffect(() => {
        if (feedbackCooldownRemainingMs(submittedAt, Date.now()) === 0) {
            return;
        }
        const timer = window.setInterval(() => {
            const tick = Date.now();
            setNow(tick);
            if (feedbackCooldownRemainingMs(submittedAt, tick) === 0) {
                window.clearInterval(timer);
            }
        }, 1000);
        return () => window.clearInterval(timer);
    }, [submittedAt]);

    const canSubmit =
        !submitting && cooldownRemaining === 0 && draft.trim().length > 0;

    async function submit() {
        if (!canSubmit) {
            return;
        }
        setSubmitting(true);
        try {
            await submitTelemetryFeedback(
                composeFeedbackContent(draft, contact)
            );
            markSubmitted(Date.now());
            setNow(Date.now());
        } catch {
            toast.add({
                type: 'error',
                title: t('view.settings.feedback.error_generic')
            });
        } finally {
            setSubmitting(false);
        }
    }

    function renderStatus(): ReactNode {
        if (thanksVisible) {
            return (
                <div
                    className={`flex items-center gap-1.5 text-sm text-emerald-600 dark:text-emerald-400 ${STATUS_ANIMATION}`}
                >
                    <CheckCircle2Icon className="size-4" data-icon />
                    {t('view.settings.feedback.thanks')}
                </div>
            );
        }
        if (cooldownRemaining > 0) {
            return (
                <span
                    className={`text-muted-foreground text-xs tabular-nums ${STATUS_ANIMATION}`}
                >
                    {t('view.settings.feedback.cooldown', {
                        seconds: Math.ceil(cooldownRemaining / 1000)
                    })}
                </span>
            );
        }
        if (draft.length >= COUNTER_VISIBLE_LENGTH) {
            return (
                <span className="text-muted-foreground text-xs tabular-nums">
                    {draft.length}/{MAX_FEEDBACK_MESSAGE_LENGTH}
                </span>
            );
        }
        return null;
    }

    return (
        <SettingsTabContent value="feedback">
            <div className="flex max-w-2xl shrink-0 flex-col gap-2">
                <SettingsCard
                    cardId="feedback.message"
                    className={COMPOSER_CLASS}
                    title={t('view.settings.feedback.title')}
                    description={
                        <>
                            {t('view.settings.feedback.description')}{' '}
                            {t('view.settings.feedback.privacy_note')}
                        </>
                    }
                    bodyClassName="flex flex-col gap-2"
                >
                    <Textarea
                        value={draft}
                        maxLength={MAX_FEEDBACK_MESSAGE_LENGTH}
                        disabled={submitting}
                        placeholder={t('view.settings.feedback.placeholder')}
                        className="min-h-32 resize-none rounded-none border-0 bg-transparent p-0 focus-visible:ring-0 disabled:bg-transparent dark:bg-transparent dark:disabled:bg-transparent"
                        onChange={(event) => setDraft(event.target.value)}
                    />
                    <div className="border-stroke-subtle -mx-4 flex items-center gap-3 border-t px-4 pt-2.5">
                        <Input
                            value={contact}
                            maxLength={MAX_FEEDBACK_CONTACT_LENGTH}
                            disabled={submitting}
                            aria-label={t(
                                'view.settings.feedback.contact_placeholder'
                            )}
                            placeholder={t(
                                'view.settings.feedback.contact_placeholder'
                            )}
                            className="flex-1 rounded-none border-0 bg-transparent px-0 focus-visible:ring-0 disabled:bg-transparent dark:bg-transparent dark:disabled:bg-transparent"
                            onChange={(event) => setContact(event.target.value)}
                        />
                        {renderStatus()}
                        <Button
                            type="button"
                            size="sm"
                            disabled={!canSubmit}
                            onClick={() => void submit()}
                        >
                            {submitting
                                ? t('view.settings.feedback.submitting')
                                : t('view.settings.feedback.submit')}
                        </Button>
                    </div>
                </SettingsCard>
                <p className="text-muted-foreground px-1 text-xs">
                    {t('view.settings.feedback.reply_note')}
                    <br />
                    {t('view.settings.feedback.more_help')}{' '}
                    <button
                        type="button"
                        className="hover:text-foreground font-medium transition-colors"
                        onClick={() => void openExternalLink(links.issues)}
                    >
                        GitHub Issues
                    </button>
                    {' · '}
                    <button
                        type="button"
                        className="hover:text-foreground font-medium transition-colors"
                        onClick={() => void openExternalLink(links.discord)}
                    >
                        Discord
                    </button>
                </p>
            </div>
        </SettingsTabContent>
    );
}
