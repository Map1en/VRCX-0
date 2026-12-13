import { useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import { cn } from '@/lib/utils';
import { Button } from '@/ui/shadcn/button';

const CLAMP_CLASS_NAMES = {
    2: 'line-clamp-2',
    3: 'line-clamp-3',
    4: 'line-clamp-4'
} as const;

export function ExpandableText({
    lines,
    className,
    children
}: {
    lines: keyof typeof CLAMP_CLASS_NAMES;
    className?: string;
    children: ReactNode;
}) {
    const { t } = useTranslation();
    const textRef = useRef<HTMLDivElement>(null);
    const [expanded, setExpanded] = useState(false);
    const [overflowing, setOverflowing] = useState(false);

    useLayoutEffect(() => {
        const element = textRef.current;
        if (element && !expanded) {
            setOverflowing(element.scrollHeight > element.clientHeight + 1);
        }
    }, [children, expanded]);

    return (
        <div className="min-w-0">
            <div
                ref={textRef}
                className={cn(
                    'break-words whitespace-pre-wrap',
                    className,
                    !expanded && CLAMP_CLASS_NAMES[lines]
                )}
            >
                {children}
            </div>
            {overflowing || expanded ? (
                <Button
                    type="button"
                    variant="ghost"
                    size="xs"
                    className="text-muted-foreground hover:text-foreground mt-1 h-auto px-0 hover:bg-transparent"
                    onClick={() => setExpanded((value) => !value)}
                >
                    {t(
                        expanded
                            ? 'dialog.group.posts.collapse'
                            : 'dialog.group.posts.expand'
                    )}
                </Button>
            ) : null}
        </div>
    );
}
