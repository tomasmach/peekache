import { useEffect, useState, useCallback } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { open as openPath } from "@tauri-apps/plugin-shell";
import { api, MediaEntry } from "../lib/tauri";

interface PreviewProps {
  entry: MediaEntry;
  entries: MediaEntry[];
  onClose: () => void;
  onNavigate: (entry: MediaEntry) => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function formatDate(iso: string): string {
  try {
    return new Date(iso).toLocaleDateString(undefined, {
      year: "numeric",
      month: "short",
      day: "numeric",
    });
  } catch {
    return iso;
  }
}

export function Preview({ entry, entries, onClose, onNavigate }: PreviewProps) {
  const [mediaSrc, setMediaSrc] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  const currentIndex = entries.findIndex((e) => e.id === entry.id);
  const hasPrev = currentIndex > 0;
  const hasNext = currentIndex < entries.length - 1;

  const isVideo =
    entry.media_type === "mp4" || entry.media_type === "webm";

  useEffect(() => {
    setMediaSrc(null);
    api
      .getPreviewPath(entry.id)
      .then((path) => setMediaSrc(convertFileSrc(path)))
      .catch(() => {});
  }, [entry.id]);

  function showToast(msg: string) {
    setToast(msg);
    setTimeout(() => setToast(null), 3000);
  }

  const goNext = useCallback(() => {
    if (hasNext) onNavigate(entries[currentIndex + 1]);
  }, [hasNext, entries, currentIndex, onNavigate]);

  const goPrev = useCallback(() => {
    if (hasPrev) onNavigate(entries[currentIndex - 1]);
  }, [hasPrev, entries, currentIndex, onNavigate]);

  useEffect(() => {
    function handleKey(e: KeyboardEvent) {
      if (e.key === "Escape") onClose();
      else if (e.key === "ArrowRight") goNext();
      else if (e.key === "ArrowLeft") goPrev();
    }
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [onClose, goNext, goPrev]);

  async function handleSave() {
    try {
      const dest = await api.saveFile(entry.id);
      showToast(`Saved to ${dest}`);
    } catch {
      showToast("Save failed");
    }
  }

  async function handleExport() {
    try {
      const dir = await openDialog({ directory: true });
      if (!dir) return;
      const dest = await api.exportFile(entry.id, dir as string);
      showToast(`Exported to ${dest}`);
    } catch {
      showToast("Export failed");
    }
  }

  async function handleCopy() {
    try {
      await api.copyToClipboard(entry.id);
      showToast("Copied to clipboard");
    } catch {
      showToast("Copy failed");
    }
  }

  async function handleOpenSystem() {
    try {
      await openPath(entry.original_path);
    } catch {
      showToast("Could not open file");
    }
  }

  async function handleShowInFolder() {
    try {
      const parentDir = entry.original_path.replace(/[/\\][^/\\]*$/, "");
      await openPath(parentDir);
    } catch {
      showToast("Could not open folder");
    }
  }

  async function handleDelete() {
    if (!window.confirm("Delete this file from the cache?")) return;
    try {
      await api.deleteFile(entry.id);
      showToast("Deleted");
      onClose();
    } catch {
      showToast("Delete failed");
    }
  }

  return (
    <div
      className="fixed inset-0 z-50 bg-black/80 flex"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      {/* Main preview area */}
      <div className="flex-1 flex items-center justify-center p-6 min-w-0">
        {mediaSrc ? (
          isVideo ? (
            <video
              src={mediaSrc}
              controls
              autoPlay
              className="max-w-full max-h-full rounded shadow-lg"
            />
          ) : (
            <img
              src={mediaSrc}
              alt={entry.original_path.split("/").pop() ?? entry.id}
              className="max-w-full max-h-full object-contain rounded shadow-lg"
            />
          )
        ) : (
          <div className="text-white/50 text-sm">Loading...</div>
        )}
      </div>

      {/* Side panel */}
      <div
        className="w-72 flex-shrink-0 bg-[var(--color-bg-secondary)] border-l border-[var(--color-border)] flex flex-col overflow-y-auto"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Close button */}
        <div className="flex items-center justify-between p-4 border-b border-[var(--color-border)]">
          <span className="text-sm font-medium text-[var(--color-text)]">
            File Info
          </span>
          <button
            onClick={onClose}
            className="text-[var(--color-text-secondary)] hover:text-[var(--color-text)] text-lg leading-none"
          >
            ×
          </button>
        </div>

        {/* Info */}
        <div className="p-4 flex flex-col gap-2 border-b border-[var(--color-border)]">
          <InfoRow label="Type" value={entry.media_type.toUpperCase()} />
          <InfoRow label="Size" value={formatBytes(entry.size)} />
          <InfoRow label="Source" value={entry.source} />
          <InfoRow label="Found" value={formatDate(entry.discovered_at)} />
          {entry.metadata.caption && (
            <InfoRow label="Caption" value={entry.metadata.caption} />
          )}
          {entry.metadata.author && (
            <InfoRow label="Author" value={entry.metadata.author} />
          )}
          {entry.metadata.original_date && (
            <InfoRow
              label="Original Date"
              value={formatDate(entry.metadata.original_date)}
            />
          )}
          {entry.metadata.source_url && (
            <InfoRow label="URL" value={entry.metadata.source_url} />
          )}
        </div>

        {/* Actions */}
        <div className="p-4 flex flex-col gap-2 border-b border-[var(--color-border)]">
          <ActionButton onClick={handleSave} label="Save" />
          <ActionButton onClick={handleExport} label="Export..." />
          <ActionButton onClick={handleCopy} label="Copy to Clipboard" />
          <ActionButton onClick={handleOpenSystem} label="Open in System Viewer" />
          <ActionButton onClick={handleShowInFolder} label="Show Original Location" />
          <ActionButton
            onClick={handleDelete}
            label="Delete"
            danger
          />
        </div>

        {/* Navigation */}
        <div className="p-4 flex items-center justify-between mt-auto">
          <button
            onClick={goPrev}
            disabled={!hasPrev}
            className="rounded px-3 py-1.5 text-sm border border-[var(--color-border)] bg-[var(--color-bg)] text-[var(--color-text)] disabled:opacity-30 hover:bg-[var(--color-bg-tertiary)] transition-colors"
          >
            ← Previous
          </button>
          <span className="text-xs text-[var(--color-text-secondary)]">
            {currentIndex + 1} / {entries.length}
          </span>
          <button
            onClick={goNext}
            disabled={!hasNext}
            className="rounded px-3 py-1.5 text-sm border border-[var(--color-border)] bg-[var(--color-bg)] text-[var(--color-text)] disabled:opacity-30 hover:bg-[var(--color-bg-tertiary)] transition-colors"
          >
            Next →
          </button>
        </div>
      </div>

      {/* Toast */}
      {toast && (
        <div className="fixed bottom-6 left-1/2 -translate-x-1/2 bg-[var(--color-bg-secondary)] border border-[var(--color-border)] text-[var(--color-text)] text-sm px-4 py-2 rounded shadow-lg z-60">
          {toast}
        </div>
      )}
    </div>
  );
}

function InfoRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex flex-col gap-0.5">
      <span className="text-xs text-[var(--color-text-secondary)]">{label}</span>
      <span className="text-sm text-[var(--color-text)] break-all">{value}</span>
    </div>
  );
}

function ActionButton({
  onClick,
  label,
  danger,
}: {
  onClick: () => void;
  label: string;
  danger?: boolean;
}) {
  return (
    <button
      onClick={onClick}
      className={`w-full text-left rounded px-3 py-2 text-sm border transition-colors ${
        danger
          ? "border-[var(--color-danger)] text-[var(--color-danger)] hover:bg-red-50 dark:hover:bg-red-950/20"
          : "border-[var(--color-border)] text-[var(--color-text)] hover:bg-[var(--color-bg-tertiary)]"
      }`}
    >
      {label}
    </button>
  );
}
