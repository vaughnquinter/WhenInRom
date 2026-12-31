export type BuiltInCollectionKey =
  "favorites" | "play_next" | "playing" | "completed" | "recently_played";

export type NavTab =
  | { kind: "overview" }
  | { kind: "missing" }
  | { kind: "extras"; category?: string }
  | { kind: "settings" }
  | {
      kind: "collection";
      builtIn?: BuiltInCollectionKey;
      collectionId?: number;
      title?: string;
    }
  | {
      kind: "system";
      systemId: number;
      subcategory?: string;
      initialSearch?: string;
    };
