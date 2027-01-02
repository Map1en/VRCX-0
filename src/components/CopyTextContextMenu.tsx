import { CopyIcon } from 'lucide-react';
import { useRef, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';

import { copyTextToClipboard } from '@/services/clipboardService';
import {
    ContextMenu,
    ContextMenuContent,
    ContextMenuItem,
    ContextMenuTrigger
} from '@/ui/shadcn/context-menu';

export function CopyTextContextMenu({
    text,
    children
}: {
    text: string;
    children: ReactNode;
}) {
    const { t } = useTranslation();
    const triggerRef = useRef<HTMLDivElement>(null);

    function copy() {
        const selection = window.getSelection();
        const selected =
            selection && triggerRef.current?.contains(selection.anchorNode)
                ? selection.toString()
                : '';
        void copyTextToClipboard(selected || text, {
            successMessage: t('common.actions.copied')
        });
    }

    return (
        <ContextMenu>
            <ContextMenuTrigger
                ref={triggerRef}
                className="min-w-0 select-text"
            >
                {children}
            </ContextMenuTrigger>
            <ContextMenuContent>
                <ContextMenuItem disabled={!text} onClick={copy}>
                    <CopyIcon />
                    {t('common.actions.copy')}
                </ContextMenuItem>
            </ContextMenuContent>
        </ContextMenu>
    );
}
