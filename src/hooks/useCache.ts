import { useState, useCallback, useRef } from "react";
import {
  api,
  MediaEntry,
  EntryFilter,
  SortOrder,
  ScanSummary,
} from "../lib/tauri";

const PAGE_SIZE = 50;

export function useCache() {
  const [entries, setEntries] = useState<MediaEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [hasMore, setHasMore] = useState(true);
  const [filter, setFilter] = useState<EntryFilter>({});
  const [sort, setSort] = useState<SortOrder>("newest_first");

  // Keep refs in sync so callbacks can always read latest values
  const filterRef = useRef(filter);
  const sortRef = useRef(sort);
  const entriesRef = useRef(entries);
  filterRef.current = filter;
  sortRef.current = sort;
  entriesRef.current = entries;

  const loadEntries = useCallback(async (reset = false) => {
    setLoading((prev) => {
      if (prev) return prev;
      return true;
    });

    // Use a local flag to avoid stale closure issues with setLoading guard
    let didSetLoading = false;
    setLoading((prev) => {
      if (prev && !didSetLoading) return prev; // already loading, abort
      didSetLoading = true;
      return true;
    });

    const offset = reset ? 0 : entriesRef.current.length;

    try {
      const batch = await api.getEntries(
        filterRef.current,
        sortRef.current,
        offset,
        PAGE_SIZE
      );

      setEntries((prev) => (reset ? batch : [...prev, ...batch]));
      setHasMore(batch.length === PAGE_SIZE);
    } catch {
      // silently fail — caller can retry
    } finally {
      setLoading(false);
    }
  }, []);

  const refresh = useCallback(() => {
    setEntries([]);
    setHasMore(true);
    loadEntries(true);
  }, [loadEntries]);

  const scan = useCallback(async (): Promise<ScanSummary | null> => {
    setScanning(true);
    try {
      const summary = await api.scan();
      refresh();
      return summary;
    } catch {
      return null;
    } finally {
      setScanning(false);
    }
  }, [refresh]);

  const updateFilter = useCallback(
    (newFilter: EntryFilter) => {
      filterRef.current = newFilter;
      setFilter(newFilter);
      setEntries([]);
      setHasMore(true);
      loadEntries(true);
    },
    [loadEntries]
  );

  const updateSort = useCallback(
    (newSort: SortOrder) => {
      sortRef.current = newSort;
      setSort(newSort);
      setEntries([]);
      setHasMore(true);
      loadEntries(true);
    },
    [loadEntries]
  );

  return {
    entries,
    loading,
    scanning,
    hasMore,
    filter,
    sort,
    loadEntries,
    refresh,
    scan,
    updateFilter,
    updateSort,
  };
}
