import { invoke } from "@tauri-apps/api/core";

export interface MediaEntry {
  id: string;
  source: string;
  original_path: string;
  media_type: string;
  size: number;
  discovered_at: string;
  metadata: EntryMetadata;
}

export interface EntryMetadata {
  caption: string | null;
  author: string | null;
  original_date: string | null;
  source_url: string | null;
}

export interface ScanSummary {
  total: number;
  by_source: Record<string, number>;
}

export interface SourceInfo {
  id: string;
  name: string;
  path: string;
  entry_count: number;
}

export interface EntryFilter {
  source?: string;
  media_type?: string;
  date_from?: string;
  date_to?: string;
}

export type SortOrder =
  | "newest_first"
  | "oldest_first"
  | "largest_first"
  | "smallest_first";

export interface AppSettings {
  sources: SourceConfig[];
  default_save_dir: string;
  theme: "light" | "dark" | "system";
}

export interface SourceConfig {
  source_type: string;
  path: string;
  enabled: boolean;
}

export const api = {
  scan: () => invoke<ScanSummary>("scan"),
  getEntries: (
    filter: EntryFilter,
    sort: SortOrder,
    offset: number,
    limit: number
  ) => invoke<MediaEntry[]>("get_entries", { filter, sort, offset, limit }),
  getSources: () => invoke<SourceInfo[]>("get_sources"),
  getThumbnailPath: (entryId: string) =>
    invoke<string>("get_thumbnail_path", { entryId }),
  getPreviewPath: (entryId: string) =>
    invoke<string>("get_preview_path", { entryId }),
  saveFile: (entryId: string) => invoke<string>("save_file", { entryId }),
  exportFile: (entryId: string, destination: string) =>
    invoke<string>("export_file", { entryId, destination }),
  deleteFile: (entryId: string) => invoke<void>("delete_file", { entryId }),
  copyToClipboard: (entryId: string) =>
    invoke<void>("copy_to_clipboard", { entryId }),
  getSettings: () => invoke<AppSettings>("get_settings"),
  updateSettings: (newSettings: AppSettings) =>
    invoke<void>("update_settings", { newSettings }),
  getThumbnailStats: () => invoke<number>("get_thumbnail_stats"),
  clearThumbnails: () => invoke<number>("clear_thumbnails"),
};
