import { useEffect } from "react";
import { useTheme } from "./hooks/useTheme";
import { useCache } from "./hooks/useCache";

function App() {
  const { theme, setTheme } = useTheme();
  const {
    entries,
    loading,
    scanning,
    hasMore,
    loadEntries,
    scan,
  } = useCache();

  // Load initial entries on mount
  useEffect(() => {
    loadEntries(true);
  }, [loadEntries]);

  return (
    <div className="flex min-h-screen bg-[var(--color-bg)] text-[var(--color-text)]">
      {/* Sidebar */}
      <aside className="w-56 flex-shrink-0 border-r border-[var(--color-border)] bg-[var(--color-bg-secondary)] flex flex-col gap-4 p-4">
        <h1 className="text-lg font-semibold tracking-tight">Peekache</h1>

        <button
          onClick={() => scan()}
          disabled={scanning}
          className="rounded px-3 py-2 text-sm bg-[var(--color-accent)] text-white disabled:opacity-50"
        >
          {scanning ? "Scanning…" : "Scan"}
        </button>

        <div className="mt-auto">
          <label className="text-xs text-[var(--color-text-secondary)] block mb-1">
            Theme
          </label>
          <select
            value={theme}
            onChange={(e) =>
              setTheme(e.target.value as "light" | "dark" | "system")
            }
            className="w-full rounded border border-[var(--color-border)] bg-[var(--color-bg)] text-sm px-2 py-1"
          >
            <option value="system">System</option>
            <option value="light">Light</option>
            <option value="dark">Dark</option>
          </select>
        </div>
      </aside>

      {/* Main content */}
      <main className="flex-1 flex flex-col p-6 gap-4 overflow-auto">
        <div className="text-sm text-[var(--color-text-secondary)]">
          {loading && entries.length === 0
            ? "Loading…"
            : `${entries.length} entries`}
        </div>

        {/* Grid of entries */}
        <div className="grid grid-cols-4 gap-3">
          {entries.map((entry) => (
            <div
              key={entry.id}
              className="rounded border border-[var(--color-border)] bg-[var(--color-bg-secondary)] p-3 text-sm overflow-hidden"
            >
              <span className="inline-block rounded px-1.5 py-0.5 text-xs bg-[var(--color-bg-tertiary)] text-[var(--color-text-secondary)] mb-1">
                {entry.media_type}
              </span>
              <p
                className="truncate text-[var(--color-text)]"
                title={entry.original_path}
              >
                {entry.original_path.split("/").pop() ?? entry.id}
              </p>
              <p className="text-xs text-[var(--color-text-secondary)] mt-1">
                {entry.source}
              </p>
            </div>
          ))}
        </div>

        {/* Load more */}
        {hasMore && (
          <button
            onClick={() => loadEntries()}
            disabled={loading}
            className="self-center rounded px-4 py-2 text-sm border border-[var(--color-border)] bg-[var(--color-bg-secondary)] disabled:opacity-50"
          >
            {loading ? "Loading…" : "Load more"}
          </button>
        )}
      </main>
    </div>
  );
}

export default App;
