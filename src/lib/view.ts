export type View =
  | { kind: "library" }
  | { kind: "mix" }
  | { kind: "playlist"; id: string; providerId: string }
  | { kind: "services" }
  | { kind: "import" }
  | { kind: "settings" }
  | { kind: "search"; query: string }
  | { kind: "artist"; name: string; id?: string }
  | { kind: "album"; id: string };

export function viewKey(v: View): string {
  switch (v.kind) {
    case "playlist": return `pl:${v.providerId}:${v.id}`;
    case "search": return "search";
    case "artist": return `artist:${v.id ?? v.name}`;
    case "album": return `album:${v.id}`;
    default: return v.kind;
  }
}
