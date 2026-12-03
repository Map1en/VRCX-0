// @vitest-environment jsdom

import { cleanup, render } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', async (importOriginal) => ({
    ...(await importOriginal<typeof import('react-i18next')>()),
    useTranslation: () => ({ t: (key: string) => key })
}));

vi.mock('@/components/language/useLanguageNames', () => ({
    useLanguageNames: () => ({
        languageName: (key: string) =>
            ({ JPN: 'Japanese', jpn: 'Japanese', eng: 'English' })[key] ?? key
    })
}));

vi.mock('@/components/LocationWorld', () => ({
    LocationWorld: () => <span>Friends+ #20808</span>
}));

vi.mock('@/components/location/RegionCodeBadge', () => ({
    RegionCodeBadge: () => null
}));

import {
    WorldInstanceLanguage,
    WorldInstanceRowTitle
} from './WorldInstanceRowTitle';

describe('WorldInstanceRowTitle', () => {
    afterEach(() => cleanup());

    it('lists access and then the default category and vibe on one line', () => {
        const { getByText } = render(
            <WorldInstanceRowTitle
                location="wrld_1:20808~region(jp)"
                displayName="Cozy room"
                description=""
                tags={[
                    { label: 'Hangout' },
                    { label: 'Chill', hint: 'まったり' }
                ]}
                locationWorldProps={{ locationObject: {} }}
            />
        );

        const metaLine = getByText('Chill').closest('.text-xs');
        expect(metaLine?.textContent).toBe('Friends+ #20808·Hangout · Chill');
    });
});

describe('WorldInstanceLanguage', () => {
    afterEach(() => cleanup());

    it('shows the first language and counts the rest', () => {
        const { container } = render(
            <WorldInstanceLanguage
                languageSource={{
                    creationLanguages: ['ja', 'en'],
                    languages: ['ja', 'en'],
                    languagesIso639: ['jpn', 'eng']
                }}
            />
        );

        expect(container.textContent).toBe('Japanese +1');
    });

    it('renders nothing without any language', () => {
        const { container } = render(
            <WorldInstanceLanguage languageSource={{}} />
        );

        expect(container.textContent).toBe('');
    });
});
