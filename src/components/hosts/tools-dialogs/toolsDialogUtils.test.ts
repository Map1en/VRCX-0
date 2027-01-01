import { describe, expect, it } from 'vitest';

import { truncateExportMemo } from './toolsDialogUtils';

describe('truncateExportMemo', () => {
    it('drops an emoji that does not fit instead of cutting it in half', () => {
        expect(truncateExportMemo(`${'a'.repeat(255)}😀`)).toBe(
            'a'.repeat(255)
        );
        expect(truncateExportMemo(`${'a'.repeat(254)}😀b`)).toBe(
            `${'a'.repeat(254)}😀`
        );
    });
});
