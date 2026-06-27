'use client';

import { useTranslation } from '../i18n/context';

const locales = [
  { code: 'zh-CN', label: '中文' },
  { code: 'en', label: 'English' },
];

export default function LangSwitcher() {
  const { locale, changeLocale } = useTranslation();

  return (
    <div className="lang-switcher">
      {locales.map((l) => (
        <button
          key={l.code}
          className={locale === l.code ? 'active' : ''}
          onClick={() => changeLocale(l.code)}
        >
          {l.label}
        </button>
      ))}
    </div>
  );
}
