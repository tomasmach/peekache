import { useEffect, useState } from "react";
import { api, SourceInfo } from "../lib/tauri";
import { getProvider } from "../providers";

interface SidebarProps {
  scanning: boolean;
  onScan: () => void;
  onSettingsClick: () => void;
}

export function Sidebar({ scanning, onScan, onSettingsClick }: SidebarProps) {
  const [sources, setSources] = useState<SourceInfo[]>([]);

  async function fetchSources() {
    try {
      const data = await api.getSources();
      setSources(data);
    } catch {
      // silently fail
    }
  }

  useEffect(() => {
    fetchSources();
  }, []);

  // Refresh sources after scanning completes
  useEffect(() => {
    if (!scanning) {
      fetchSources();
    }
  }, [scanning]);

  return (
    <aside className="w-56 flex-shrink-0 border-r border-[var(--color-border)] bg-[var(--color-bg-secondary)] flex flex-col gap-3 p-4">
      <button
        onClick={onScan}
        disabled={scanning}
        className="rounded px-3 py-2 text-sm bg-[var(--color-accent)] text-white disabled:opacity-50 font-medium"
      >
        {scanning ? "Scanning..." : "Scan"}
      </button>

      <div className="flex flex-col gap-1 flex-1 overflow-y-auto">
        <p className="text-xs text-[var(--color-text-secondary)] uppercase tracking-wide mb-1">
          Sources
        </p>
        {sources.length === 0 && (
          <p className="text-xs text-[var(--color-text-secondary)] italic">
            No sources yet
          </p>
        )}
        {sources.map((source) => {
          const provider = getProvider(source.id);
          return (
            <div
              key={source.id}
              className="flex items-center justify-between rounded px-2 py-1.5 hover:bg-[var(--color-bg-tertiary)] transition-colors"
            >
              <span
                className="text-sm font-medium truncate"
                style={{ color: provider.color }}
              >
                {provider.displayName}
              </span>
              <span className="text-xs text-[var(--color-text-secondary)] ml-2 flex-shrink-0">
                {source.entry_count}
              </span>
            </div>
          );
        })}
      </div>

      <div className="mt-auto pt-3 border-t border-[var(--color-border)]">
        <button
          onClick={onSettingsClick}
          className="w-full text-left text-sm text-[var(--color-text-secondary)] hover:text-[var(--color-text)] px-2 py-1.5 rounded hover:bg-[var(--color-bg-tertiary)] transition-colors"
        >
          Settings
        </button>
      </div>
    </aside>
  );
}
