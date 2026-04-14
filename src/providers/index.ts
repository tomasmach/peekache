export interface ProviderMeta {
  id: string;
  displayName: string;
  icon: string;
  color: string;
}

export const providers: Record<string, ProviderMeta> = {
  discord: {
    id: "discord",
    displayName: "Discord",
    icon: "/icons/discord.svg",
    color: "#5865F2",
  },
  custom: {
    id: "custom",
    displayName: "Custom",
    icon: "/icons/folder.svg",
    color: "#6B7280",
  },
};

export function getProvider(id: string): ProviderMeta {
  return (
    providers[id] ?? {
      id,
      displayName: id,
      icon: "/icons/folder.svg",
      color: "#6B7280",
    }
  );
}
