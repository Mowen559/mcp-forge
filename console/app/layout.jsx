import "./globals.css";
import { I18nProvider } from "../i18n/context";

export const metadata = {
  title: "AI Service Repository Console",
  description: "Standalone management console for the AI Service Repository platform."
};

export default function RootLayout({ children }) {
  return (
    <html lang="zh-CN">
      <body><I18nProvider>{children}</I18nProvider></body>
    </html>
  );
}
