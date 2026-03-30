import { useEffect, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { api, AppSettings, SourceConfig } from "../lib/tauri";
import { getProvider } from "../providers";

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

interface SettingsProps {
  onClose: () => void;
  theme: "light" | "dark" | "system";
  onThemeChange: (theme: "light" | "dark" | "system") => void;
}

export function Settings({ onClose, theme, onThemeChange }: SettingsProps) {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [saving, setSaving] = useState(false);
  const [thumbnailBytes, setThumbnailBytes] = useState<number | null>(null);
  const [clearingThumbs, setClearingThumbs] = useState(false);

  useEffect(() => {
    api.getSettings().then(setSettings).catch(() => {});
    api.getThumbnailStats().then(setThumbnailBytes).catch(() => {});
  }, []);

  async function save(updated: AppSettings) {
    setSaving(true);
    try {
      await api.updateSettings(updated);
      setSettings(updated);
    } catch {
      // silently fail
    } finally {
      setSaving(false);
    }
  }

  async function handleTheme(next: "light" | "dark" | "system") {
    onThemeChange(next);
    if (settings) {
      await save({ ...settings, theme: next });
    }
  }

  async function handleToggleSource(index: number) {
    if (!settings) return;
    const sources = settings.sources.map((s, i) =>
      i === index ? { ...s, enabled: !s.enabled } : s
    );
    await save({ ...settings, sources });
  }

  async function handleRemoveSource(index: number) {
    if (!settings) return;
    const sources = settings.sources.filter((_, i) => i !== index);
    await save({ ...settings, sources });
  }

  async function handleAddCustomDir() {
    if (!settings) return;
    try {
      const dir = await openDialog({ directory: true });
      if (!dir) return;
      const newSource: SourceConfig = {
        source_type: "custom",
        path: dir as string,
        enabled: true,
      };
      await save({ ...settings, sources: [...settings.sources, newSource] });
    } catch {
      // cancelled
    }
  }

  async function handleChangeSaveDir() {
    if (!settings) return;
    try {
      const dir = await openDialog({ directory: true });
      if (!dir) return;
      await save({ ...settings, default_save_dir: dir as string });
    } catch {
      // cancelled
    }
  }

  async function handleClearThumbnails() {
    setClearingThumbs(true);
    try {
      const freed = await api.clearThumbnails();
      setThumbnailBytes(freed);
    } catch {
      // silently fail
    } finally {
      setClearingThumbs(false);
    }
  }

  return (
    <div
      className="fixed inset-0 z-50 bg-black/80 flex items-center justify-center"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="bg-[var(--color-bg)] border border-[var(--color-border)] rounded-lg shadow-xl w-full max-w-lg max-h-[80vh] flex flex-col overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between p-4 border-b border-[var(--color-border)]">
          <h2 className="text-base font-semibold text-[var(--color-text)]">
            Settings
          </h2>
          <button
            onClick={onClose}
            className="text-[var(--color-text-secondary)] hover:text-[var(--color-text)] text-lg leading-none"
          >
            ×
          </button>
        </div>

        {/* Body */}
        <div className="overflow-y-auto flex-1 p-4 flex flex-col gap-6">
          {settings === null ? (
            <p className="text-sm text-[var(--color-text-secondary)]">
              Loading settings...
            </p>
          ) : (
            <>
              {/* Sources section */}
              <section className="flex flex-col gap-3">
                <h3 className="text-sm font-semibold text-[var(--color-text)]">
                  Sources
                </h3>
                <div className="flex flex-col gap-2">
                  {settings.sources.map((source, index) => {
                    const provider = getProvider(source.source_type);
                    const isCustom = source.source_type === "custom";
                    return (
                      <div
                        key={`${source.source_type}-${source.path}-${index}`}
                        className="flex items-center gap-3 rounded border border-[var(--color-border)] px-3 py-2"
                      >
                        <input
                          type="checkbox"
                          checked={source.enabled}
                          onChange={() => handleToggleSource(index)}
                          className="accent-[var(--color-accent)]"
                        />
                        <div className="flex-1 min-w-0">
                          <p
                            className="text-sm font-medium"
                            style={{ color: provider.color }}
                          >
                            {provider.displayName}
                          </p>
                          <p className="text-xs text-[var(--color-text-secondary)] truncate">
                            {source.path}
                          </p>
                        </div>
                        {isCustom && (
                          <button
                            onClick={() => handleRemoveSource(index)}
                            className="text-xs text-[var(--color-danger)] hover:opacity-70 flex-shrink-0"
                          >
                            Remove
                          </button>
                        )}
                      </div>
                    );
                  })}
                </div>
                <button
                  onClick={handleAddCustomDir}
                  className="self-start text-sm rounded border border-[var(--color-border)] px-3 py-1.5 text-[var(--color-text)] hover:bg-[var(--color-bg-tertiary)] transition-colors"
                >
                  + Add custom directory
                </button>
              </section>

              {/* Save directory */}
              <section className="flex flex-col gap-3">
                <h3 className="text-sm font-semibold text-[var(--color-text)]">
                  Save Directory
                </h3>
                <div className="flex items-center gap-3 rounded border border-[var(--color-border)] px-3 py-2">
                  <p className="flex-1 text-sm text-[var(--color-text)] truncate">
                    {settings.default_save_dir || "Not set"}
                  </p>
                  <button
                    onClick={handleChangeSaveDir}
                    className="text-sm text-[var(--color-accent)] hover:opacity-70 flex-shrink-0"
                  >
                    Change
                  </button>
                </div>
              </section>

              {/* Theme */}
              <section className="flex flex-col gap-3">
                <h3 className="text-sm font-semibold text-[var(--color-text)]">
                  Theme
                </h3>
                <div className="flex gap-2">
                  {(["system", "light", "dark"] as const).map((t) => (
                    <button
                      key={t}
                      onClick={() => handleTheme(t)}
                      className={`rounded px-4 py-1.5 text-sm font-medium border transition-colors capitalize ${
                        theme === t
                          ? "bg-[var(--color-accent)] text-white border-[var(--color-accent)]"
                          : "border-[var(--color-border)] text-[var(--color-text)] hover:bg-[var(--color-bg-tertiary)]"
                      }`}
                    >
                      {t}
                    </button>
                  ))}
                </div>
              </section>

              {/* Thumbnail cache */}
              <section className="flex flex-col gap-3">
                <h3 className="text-sm font-semibold text-[var(--color-text)]">
                  Thumbnail Cache
                </h3>
                <div className="flex items-center gap-3 rounded border border-[var(--color-border)] px-3 py-2">
                  <p className="flex-1 text-sm text-[var(--color-text)]">
                    {thumbnailBytes === null
                      ? "Calculating..."
                      : formatBytes(thumbnailBytes)}
                  </p>
                  <button
                    onClick={handleClearThumbnails}
                    disabled={clearingThumbs}
                    className="text-sm text-[var(--color-danger)] hover:opacity-70 flex-shrink-0 disabled:opacity-40"
                  >
                    {clearingThumbs ? "Clearing..." : "Clear"}
                  </button>
                </div>
              </section>

              {/* About */}
              <section className="flex flex-col gap-2">
                <h3 className="text-sm font-semibold text-[var(--color-text)]">
                  About
                </h3>
                <div className="rounded border border-[var(--color-border)] px-3 py-3 flex flex-col gap-1">
                  <p className="text-sm font-medium text-[var(--color-text)]">
                    Peekache{" "}
                    <span className="text-xs font-normal text-[var(--color-text-secondary)]">
                      v0.1.0
                    </span>
                  </p>
                  <p className="text-xs text-[var(--color-text-secondary)]">
                    Browse and manage cached media from apps like Discord
                  </p>
                  <a
                    href="https://github.com/tomasmach/peekache"
                    target="_blank"
                    rel="noreferrer"
                    className="text-xs text-[var(--color-accent)] hover:opacity-70 mt-1"
                  >
                    github.com/tomasmach/peekache
                  </a>
                </div>
              </section>
            </>
          )}
        </div>

        {saving && (
          <div className="px-4 py-2 border-t border-[var(--color-border)]">
            <p className="text-xs text-[var(--color-text-secondary)]">
              Saving...
            </p>
          </div>
        )}
      </div>
    </div>
  );
}
