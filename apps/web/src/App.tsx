import { useEffect, useRef } from "react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";

import { AppShell } from "./layout/AppShell.tsx";
import { CreateInstancePage } from "./pages/CreateInstancePage.tsx";
import { DaemonsPage } from "./pages/DaemonsPage.tsx";
import { DownloadsPage, ExtensionsPage } from "./pages/EcosystemPages.tsx";
import { FirstSetupPage } from "./pages/FirstSetupPage.tsx";
import { HomePage } from "./pages/HomePage.tsx";
import { InstanceDetailPage } from "./pages/InstanceDetailPage.tsx";
import { InstancesPage } from "./pages/InstancesPage.tsx";
import { HelpPage, SettingsPage } from "./pages/MetaPages.tsx";
import { useUiStore } from "./stores/uiStore.ts";

const queryClient = new QueryClient();

export function App() {
  const setupDone = useUiStore((s) => s.setupDone);
  const dark = useUiStore((s) => s.dark);
  const locale = useUiStore((s) => s.locale);
  const hasMountedTheme = useRef(false);

  useEffect(() => {
    const applyTheme = () => {
      document.documentElement.classList.toggle("dark", dark);
      document.documentElement.setAttribute("data-theme", dark ? "dark" : "light");
    };

    if (!hasMountedTheme.current) {
      hasMountedTheme.current = true;
      applyTheme();
      return;
    }

    const doc = document as Document & {
      startViewTransition?: (cb: () => void) => unknown;
    };
    if (typeof doc.startViewTransition === "function") {
      doc.startViewTransition(applyTheme);
    } else {
      applyTheme();
    }
  }, [dark]);

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  if (!setupDone) {
    return (
      <QueryClientProvider client={queryClient}>
        <FirstSetupPage />
      </QueryClientProvider>
    );
  }

  return (
    <QueryClientProvider client={queryClient}>
      <BrowserRouter>
        <Routes>
          <Route element={<AppShell />}>
            <Route path="/" element={<HomePage />} />
            <Route path="/instances" element={<InstancesPage />} />
            <Route path="/instances/:id" element={<InstanceDetailPage />} />
            <Route path="/create" element={<CreateInstancePage />} />
            <Route path="/daemons" element={<DaemonsPage />} />
            <Route path="/downloads" element={<DownloadsPage />} />
            <Route path="/extensions" element={<ExtensionsPage />} />
            <Route path="/settings" element={<SettingsPage />} />
            <Route path="/help" element={<HelpPage />} />
            <Route path="*" element={<Navigate to="/" replace />} />
          </Route>
        </Routes>
      </BrowserRouter>
    </QueryClientProvider>
  );
}
