import { describe, expect, it } from 'vitest';

import { truncateExportMemo } from './toolsDialogUtils';

describe('truncateExportMemo', () => {
    it.each(['😀', '🇫🇷', '👍🏽', '👨‍👩‍👧'])(
        'keeps %s whole or drops it at the limit',
        (emoji) => {
            const fits = 'a'.repeat(256 - emoji.length);
            expect(truncateExportMemo(`${fits}${emoji}b`)).toBe(
                `${fits}${emoji}`
            );
            expect(truncateExportMemo(`${fits}a${emoji}`)).toBe(`${fits}a`);
        }
    );
});
