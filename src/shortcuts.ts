export type AppShortcut = "search" | "add" | "settings";

export function appShortcut(
  event: Pick<
    KeyboardEvent,
    | "key"
    | "ctrlKey"
    | "metaKey"
    | "shiftKey"
    | "altKey"
    | "isComposing"
    | "repeat"
  >,
): AppShortcut | null {
  if (
    !(event.ctrlKey || event.metaKey) ||
    event.altKey ||
    event.shiftKey ||
    event.isComposing ||
    event.repeat
  )
    return null;
  switch (event.key.toLowerCase()) {
    case "f":
    case "k":
      return "search";
    case "n":
      return "add";
    case ",":
      return "settings";
    default:
      return null;
  }
}
