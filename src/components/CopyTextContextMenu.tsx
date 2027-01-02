import { CopyIcon } from 'lucide-react';
import { useRef, type MouseEvent, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import { copyTextToClipboard } from '@/services/clipboardService';
import {
    ContextMenu,
    ContextMenuContent,
    ContextMenuItem,
    ContextMenuTrigger
} from '@/ui/shadcn/context-menu';

function selectedTextIn(element: Element): string {
    const selection = window.getSelection();
    return selection?.rangeCount &&
        selection.getRangeAt(0).intersectsNode(element)
        ? selection.toString()
        : '';
}

export function CopyTextContextMenu({
    text,
    children
}: {
    text: string;
    children: ReactNode;
}) {
    const { t } = useTranslation();
    const selectedTextRef = useRef('');

    return (
        <ContextMenu>
            <ContextMenuTrigger
                className="min-w-0 select-text"
                onContextMenu={(event: MouseEvent<HTMLDivElement>) => {
                    selectedTextRef.current = selectedTextIn(
                        event.currentTarget
                    );
                }}
            >
                {children}
            </ContextMenuTrigger>
            <ContextMenuContent>
                <ContextMenuItem
                    disabled={!text}
                    onClick={() => {
                        void copyTextToClipboard(
                            selectedTextRef.current || text,
                            { successMessage: t('common.actions.copied') }
                        );
                    }}
                >
                    <CopyIcon />
                    {t('common.actions.copy')}
                </ContextMenuItem>
            </ContextMenuContent>
        </ContextMenu>
    );
}
