import type { SqliteErrorCategory } from '@/platform/tauri/bindings';
import i18n from '@/services/i18nService';
import { subscribeSQLiteError } from '@/shared/sqliteErrorEvents';
import { useModalStore } from '@/state/modalStore';
import { useRuntimeStore } from '@/state/runtimeStore';

type SQLiteDialogDefinition = {
    descriptionKey: string;
    titleKey: string;
    offerBackup: boolean;
    repeatAfterMs: number | null;
};

const SQLITE_ERROR_PATTERNS = [
    {
        category: 'malformed',
        matches: ['database disk image is malformed']
    },
    { category: 'disk_full', matches: ['database or disk is full'] },
    {
        category: 'locked',
        matches: ['database is locked', 'attempt to write a readonly database']
    },
    { category: 'io_error', matches: ['disk i/o error'] }
] satisfies Array<{ category: SqliteErrorCategory; matches: string[] }>;

const SQLITE_DIALOG_COOLDOWN_MS = 60_000;

const SQLITE_ERROR_DIALOGS = {
    malformed: {
        descriptionKey:
            'repository.sqlite_repository.modal.database_corrupted_description',
        titleKey: 'repository.sqlite_repository.modal.database_corrupted_title',
        offerBackup: true,
        repeatAfterMs: null
    },
    disk_full: {
        descriptionKey:
            'repository.sqlite_repository.modal.disk_full_description',
        titleKey: 'repository.sqlite_repository.modal.disk_full_title',
        offerBackup: false,
        repeatAfterMs: SQLITE_DIALOG_COOLDOWN_MS
    },
    locked: {
        descriptionKey:
            'repository.sqlite_repository.modal.database_locked_description',
        titleKey: 'repository.sqlite_repository.modal.database_locked_title',
        offerBackup: false,
        repeatAfterMs: SQLITE_DIALOG_COOLDOWN_MS
    },
    io_error: {
        descriptionKey:
            'repository.sqlite_repository.modal.disk_io_error_description',
        titleKey: 'repository.sqlite_repository.modal.disk_io_error_title',
        offerBackup: false,
        repeatAfterMs: SQLITE_DIALOG_COOLDOWN_MS
    }
} satisfies Record<SqliteErrorCategory, SQLiteDialogDefinition>;

let cleanupSQLiteErrorListener: (() => void) | null = null;
const lastShownAtByCategory = new Map<SqliteErrorCategory, number>();

function isSQLiteErrorCategory(
    category: unknown
): category is SqliteErrorCategory {
    return SQLITE_ERROR_PATTERNS.some((entry) => entry.category === category);
}

function getSQLiteErrorCategory(error: Error): SqliteErrorCategory | null {
    const category =
        'sqliteCategory' in error ? error.sqliteCategory : undefined;
    if (isSQLiteErrorCategory(category)) {
        return category;
    }

    const message = error.message.toLowerCase();
    return (
        SQLITE_ERROR_PATTERNS.find(({ matches }) =>
            matches.some((pattern) => message.includes(pattern))
        )?.category ?? null
    );
}

export async function showSQLiteErrorDialog(error: unknown): Promise<boolean> {
    if (!(error instanceof Error)) {
        return false;
    }

    const category = getSQLiteErrorCategory(error);
    if (!category) {
        return false;
    }

    const dialog = SQLITE_ERROR_DIALOGS[category];
    const lastShownAt = lastShownAtByCategory.get(category);
    if (
        lastShownAt !== undefined &&
        (dialog.repeatAfterMs === null ||
            Date.now() - lastShownAt < dialog.repeatAfterMs)
    ) {
        return false;
    }
    lastShownAtByCategory.set(category, Date.now());

    const modalStore = useModalStore.getState();
    const options = {
        description: i18n.t(dialog.descriptionKey),
        details: error.message,
        title: i18n.t(dialog.titleKey)
    };
    try {
        if (dialog.offerBackup) {
            const result = await modalStore.confirm({
                ...options,
                cancelText: i18n.t(
                    'repository.sqlite_repository.modal.not_now'
                ),
                confirmText: i18n.t(
                    'repository.sqlite_repository.modal.open_backup_tools'
                )
            });
            if (result.ok) {
                useRuntimeStore
                    .getState()
                    .setSystemHostOpen('profileBackupOpen', true);
            }
        } else {
            await modalStore.alert(options);
        }
        return true;
    } catch (dialogError) {
        console.warn('Failed to show SQLite error dialog:', dialogError);
        return false;
    } finally {
        lastShownAtByCategory.set(category, Date.now());
    }
}

export function bindSQLiteErrorDialogService(): () => void {
    if (cleanupSQLiteErrorListener) {
        return cleanupSQLiteErrorListener;
    }

    const unsubscribe = subscribeSQLiteError((error) => {
        void showSQLiteErrorDialog(error);
    });

    const cleanup = () => {
        if (cleanupSQLiteErrorListener === cleanup) {
            unsubscribe();
            cleanupSQLiteErrorListener = null;
        }
    };
    cleanupSQLiteErrorListener = cleanup;
    return cleanup;
}
