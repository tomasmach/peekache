import { MediaEntry } from "../lib/tauri";
import { useInfiniteScroll } from "../hooks/useInfiniteScroll";
import { Thumbnail } from "./Thumbnail";

interface GalleryProps {
  entries: MediaEntry[];
  loading: boolean;
  hasMore: boolean;
  onLoadMore: () => void;
  onEntryClick: (entry: MediaEntry) => void;
}

export function Gallery({
  entries,
  loading,
  hasMore,
  onLoadMore,
  onEntryClick,
}: GalleryProps) {
  const containerRef = useInfiniteScroll({ loading, hasMore, onLoadMore });

  return (
    <div ref={containerRef} className="flex-1 overflow-y-auto">
      {entries.length === 0 && !loading ? (
        <div className="flex items-center justify-center h-40 text-[var(--color-text-secondary)] text-sm">
          No files found
        </div>
      ) : (
        <div className="grid gap-2 grid-cols-[repeat(auto-fill,minmax(140px,1fr))]">
          {entries.map((entry) => (
            <Thumbnail
              key={entry.id}
              entry={entry}
              onClick={() => onEntryClick(entry)}
            />
          ))}
        </div>
      )}

      {loading && (
        <div className="flex items-center justify-center py-4 text-[var(--color-text-secondary)] text-sm">
          Loading...
        </div>
      )}
    </div>
  );
}
