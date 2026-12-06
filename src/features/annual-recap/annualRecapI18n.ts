import i18n from '@/services/i18nService';

import en from './locales/en.json';
import ja from './locales/ja.json';
import ko from './locales/ko.json';
import zhCN from './locales/zh-CN.json';
import zhTW from './locales/zh-TW.json';

export const ANNUAL_RECAP_NS = 'annualRecap';

const bundles: Record<string, object> = {
    en,
    ja,
    ko,
    'zh-CN': zhCN,
    'zh-TW': zhTW
};

for (const [language, messages] of Object.entries(bundles)) {
    i18n.addResourceBundle(language, ANNUAL_RECAP_NS, messages, true, true);
}
