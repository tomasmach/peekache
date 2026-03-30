import { useEffect, useState } from "react";
import { useTheme } from "./hooks/useTheme";
import { useCache } from "./hooks/useCache";
import { MediaEntry } from "./lib/tauri";
import { TitleBar } from "./components/TitleBar";
import { Sidebar } from "./components/Sidebar";
import { FilterBar } from "./components/FilterBar";
import { Gallery } from "./components/Gallery";
import { Preview } from "./components/Preview";
import { Settings } from "./components/Settings";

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

  // Load initial entries on mount
  useEffect(() => {
    loadEntries(true);
  }, [loadEntries]);

  return (
    <div className="flex flex-col h-screen bg-[var(--color-bg)] text-[var(--color-text)] overflow-hidden">
      <TitleBar />

      <div className="flex flex-1 overflow-hidden">
        <Sidebar
          scanning={scanning}
          onScan={scan}
          onSettingsClick={() => setShowSettings(true)}
        />

        <main className="flex-1 flex flex-col overflow-hidden">
          <div className="px-4 pt-4 pb-2">
            <FilterBar
              filter={filter}
              sort={sort}
              totalCount={entries.length}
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
    </div>
  );
}

export default App;
