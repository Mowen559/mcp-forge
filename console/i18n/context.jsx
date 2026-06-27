'use client';

import { createContext, useContext, useState, useCallback, useEffect } from 'react';

import en from './locales/en.json';
import zh from './locales/zh-CN.json';

const allMessages = { en, 'zh-CN': zh };

const I18nContext = createContext(null);

export function I18nProvider({ children, initialLocale = 'zh-CN' }) {
  const [locale, setLocale] = useState(() => {
    if (typeof window !== 'undefined') {
      const browserLang = navigator.language || navigator.userLanguage;
      if (browserLang && browserLang.toLowerCase().startsWith('zh')) {
        return 'zh-CN';
      }
      return 'en';
    }
    return initialLocale;
  });

  // Set the lang attribute on mount
  useEffect(() => {
    if (typeof document !== 'undefined') {
      document.documentElement.lang = locale;
    }
  }, []);

  const changeLocale = useCallback((newLocale) => {
    if (allMessages[newLocale]) {
      setLocale(newLocale);
      document.documentElement.lang = newLocale;
    }
  }, []);

  const messages = allMessages[locale];

  const t = useCallback((key, args) => {
    let msg = messages[key] ?? key;
    if (args) {
      for (const [k, v] of Object.entries(args)) {
        msg = msg.replace(`{${k}}`, String(v));
      }
    }
    return msg;
  }, [messages]);

  return (
    <I18nContext.Provider value={{ locale, changeLocale, t }}>
      {children}
    </I18nContext.Provider>
  );
}

export function useTranslation() {
  const ctx = useContext(I18nContext);
  if (!ctx) {
    return { t: (key) => key, locale: 'zh-CN', changeLocale: () => {} };
  }
  return ctx;
}
