import { EntryFilter, SortOrder, SourceInfo } from "../lib/tauri";

interface FilterBarProps {
  filter: EntryFilter;
  sort: SortOrder;
  totalCount: number;
  sources: SourceInfo[];
  onFilterChange: (filter: EntryFilter) => void;
  onSortChange: (sort: SortOrder) => void;
}

const FILTER_CHIPS: { label: string; value: string | undefined }[] = [
  { label: "All", value: undefined },
  { label: "PNG", value: "png" },
  { label: "JPEG", value: "jpeg" },
  { label: "GIF", value: "gif" },
  { label: "WebP", value: "webp" },
  { label: "MP4", value: "mp4" },
  { label: "WebM", value: "webm" },
];

const SORT_OPTIONS: { label: string; value: SortOrder }[] = [
  { label: "Newest", value: "newest_first" },
  { label: "Oldest", value: "oldest_first" },
  { label: "Largest", value: "largest_first" },
  { label: "Smallest", value: "smallest_first" },
];

export function FilterBar({
  filter,
  sort,
  totalCount,
  sources,
  onFilterChange,
  onSortChange,
}: FilterBarProps) {
  return (
    <div className="flex items-center gap-3 flex-wrap">
      <div className="flex items-center gap-1 flex-wrap">
        {FILTER_CHIPS.map(({ label, value }) => {
          const active = filter.media_type === value;
          return (
            <button
              key={label}
              onClick={() => onFilterChange({ ...filter, media_type: value })}
              className={`rounded-full px-3 py-1 text-xs font-medium transition-colors ${
                active
                  ? "bg-[var(--color-accent)] text-white"
                  : "bg-[var(--color-bg-tertiary)] text-[var(--color-text-secondary)] hover:bg-[var(--color-bg-secondary)]"
              }`}
            >
              {label}
            </button>
          );
        })}
      </div>

      {sources.length > 0 && (
        <select
          value={filter.source ?? ""}
          onChange={(e) =>
            onFilterChange({
              ...filter,
              source: e.target.value === "" ? undefined : e.target.value,
            })
          }
          className="rounded border border-[var(--color-border)] bg-[var(--color-bg)] text-sm px-2 py-1 text-[var(--color-text)]"
        >
          <option value="">All Sources</option>
          {sources.map((s) => (
            <option key={s.id} value={s.id}>
              {s.name}
            </option>
          ))}
        </select>
      )}

      <div className="ml-auto flex items-center gap-3">
        <span className="text-xs text-[var(--color-text-secondary)]">
          {totalCount} files
        </span>
        <select
          value={sort}
          onChange={(e) => onSortChange(e.target.value as SortOrder)}
          className="rounded border border-[var(--color-border)] bg-[var(--color-bg)] text-sm px-2 py-1 text-[var(--color-text)]"
        >
          {SORT_OPTIONS.map(({ label, value }) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
      </div>
    </div>
  );
}
