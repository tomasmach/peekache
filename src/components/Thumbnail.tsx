import { useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { api, MediaEntry } from "../lib/tauri";

interface ThumbnailProps {
  entry: MediaEntry;
  onClick: () => void;
}

export function Thumbnail({ entry, onClick }: ThumbnailProps) {
  const [src, setSrc] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .getThumbnailPath(entry.id)
      .then((path) => {
        if (!cancelled) {
          setSrc(convertFileSrc(path));
        }
      })
      .catch(() => {
        // silently fail — placeholder stays
      });
    return () => {
      cancelled = true;
    };
  }, [entry.id]);

  return (
    <button
      onClick={onClick}
      className="relative aspect-square rounded overflow-hidden bg-[var(--color-bg-tertiary)] focus:outline-none focus:ring-2 focus:ring-[var(--color-accent)] hover:opacity-90 transition-opacity w-full"
    >
      {src ? (
        <img
          src={src}
          alt={entry.original_path.split("/").pop() ?? entry.id}
          className="w-full h-full object-cover"
        />
      ) : (
        <div className="w-full h-full flex items-center justify-center text-[var(--color-text-secondary)] text-sm">
          ...
        </div>
      )}
      <span className="absolute bottom-1 right-1 text-[10px] font-medium bg-black/60 text-white px-1 py-0.5 rounded">
        {entry.media_type.toUpperCase()}
      </span>
    </button>
  );
}
