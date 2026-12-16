import type { ReactNode } from 'react';

import { cn } from '@/lib/utils';

export function WizardProgress({
    step,
    total,
    label
}: {
    step: number;
    total: number;
    label: string;
}) {
    return (
        <div className="flex flex-col gap-2">
            <span className="text-muted-foreground text-xs">{label}</span>
            <div
                role="progressbar"
                aria-label={label}
                aria-valuemin={1}
                aria-valuemax={total}
                aria-valuenow={step}
                className="flex gap-1.5"
            >
                {Array.from({ length: total }, (_, index) => (
                    <span
                        key={index}
                        className={cn(
                            'h-1 flex-1 rounded-full transition-colors',
                            index < step ? 'bg-primary' : 'bg-muted'
                        )}
                    />
                ))}
            </div>
        </div>
    );
}

export function WizardStep({
    title,
    description,
    children,
    actions
}: {
    title: string;
    description: ReactNode;
    children?: ReactNode;
    actions: ReactNode;
}) {
    return (
        <section className="flex flex-col gap-4">
            <div className="flex flex-col gap-1">
                <h3 className="text-base font-medium">{title}</h3>
                <p className="text-muted-foreground text-sm leading-relaxed">
                    {description}
                </p>
            </div>
            {children}
            <div className="flex justify-end gap-2">{actions}</div>
        </section>
    );
}
