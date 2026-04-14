import { useEffect, useState, useRef } from "react";
import { useTheme } from "./hooks/useTheme";
import { useCache } from "./hooks/useCache";
import { api, MediaEntry, ScanSummary, SourceInfo } from "./lib/tauri";
import { TitleBar } from "./components/TitleBar";
import { Sidebar } from "./components/Sidebar";
import { FilterBar } from "./components/FilterBar";
import { Gallery } from "./components/Gallery";
import { Preview } from "./components/Preview";
import { Settings } from "./components/Settings";

function formatNumber(n: number): string {
  return n.toLocaleString();
}

function ScanToast({ summary, onDone }: { summary: ScanSummary; onDone: () => void }) {
  const sourceCount = Object.keys(summary.by_source).length;
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    // Trigger fade-in on next frame
    const raf = requestAnimationFrame(() => setVisible(true));
    timerRef.current = setTimeout(() => {
      setVisible(false);
      setTimeout(onDone, 300); // wait for fade-out
    }, 4000);
    return () => {
      cancelAnimationFrame(raf);
      if (timerRef.current) clearTimeout(timerRef.current);
    };
  }, [onDone]);

  return (
    <div
      className="fixed bottom-5 right-5 z-50 bg-[var(--color-bg-secondary)] border border-[var(--color-border)] text-[var(--color-text)] text-sm px-4 py-3 rounded-lg shadow-xl transition-all duration-300"
      style={{ opacity: visible ? 1 : 0, transform: visible ? "translateY(0)" : "translateY(8px)" }}
    >
      Found {formatNumber(summary.total)} files across {sourceCount}{" "}
      {sourceCount === 1 ? "source" : "sources"}
    </div>
  );
}

function App() {
  const { theme, setTheme } = useTheme();
  const {
    entries,
    loading,
    scanning,
    hasMore,
    filter,
    sort,
    loadEntries,
    scan,
    updateFilter,
    updateSort,
  } = useCache();

  const [selectedEntry, setSelectedEntry] = useState<MediaEntry | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const [scanSummary, setScanSummary] = useState<ScanSummary | null>(null);
  const [sources, setSources] = useState<SourceInfo[]>([]);

  // Load initial entries on mount
  useEffect(() => {
    loadEntries(true);
  }, [loadEntries]);

  // Fetch sources on mount and keep them updated
  useEffect(() => {
    api.getSources().then(setSources).catch(() => {});
  }, []);

  // Refresh sources after scan completes
  useEffect(() => {
    if (!scanning) {
      api.getSources().then(setSources).catch(() => {});
    }
  }, [scanning]);

  async function handleScan() {
    const summary = await scan();
    if (summary) {
      setScanSummary(summary);
    }
  }

  return (
    <div className="flex flex-col h-screen bg-[var(--color-bg)] text-[var(--color-text)] overflow-hidden">
      <TitleBar />

      <div className="flex flex-1 overflow-hidden">
        <Sidebar
          scanning={scanning}
          onScan={handleScan}
          onSettingsClick={() => setShowSettings(true)}
        />

        <main className="flex-1 flex flex-col overflow-hidden">
          <div className="px-4 pt-4 pb-2">
            <FilterBar
              filter={filter}
              sort={sort}
              totalCount={entries.length}
              sources={sources}
              onFilterChange={updateFilter}
              onSortChange={updateSort}
            />
          </div>

          <div className="flex-1 overflow-hidden px-4 pb-4">
            <Gallery
              entries={entries}
              loading={loading}
              hasMore={hasMore}
              onLoadMore={() => loadEntries()}
              onEntryClick={setSelectedEntry}
            />
          </div>
        </main>
      </div>

      {selectedEntry && (
        <Preview
          entry={selectedEntry}
          entries={entries}
          onClose={() => setSelectedEntry(null)}
          onNavigate={setSelectedEntry}
        />
      )}

      {showSettings && (
        <Settings
          onClose={() => setShowSettings(false)}
          theme={theme}
          onThemeChange={setTheme}
        />
      )}

      {scanSummary && (
        <ScanToast
          summary={scanSummary}
          onDone={() => setScanSummary(null)}
        />
      )}
    </div>
  );
}

export default App;
