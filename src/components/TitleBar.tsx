export function TitleBar() {
  return (
    <div
      data-tauri-drag-region
      className="h-8 flex items-center px-4 bg-[var(--color-bg-secondary)] border-b border-[var(--color-border)] select-none flex-shrink-0"
    >
      <span className="text-sm font-semibold tracking-tight text-[var(--color-text)]">
        Peekache
      </span>
    </div>
  );
}
