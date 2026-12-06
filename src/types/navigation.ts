export type NavTab =
  | { kind: "overview" }
  | { kind: "missing" }
  | { kind: "extras"; category?: string }
  | { kind: "settings" }
  | {
      kind: "system";
      systemId: number;
      subcategory?: string;
      initialSearch?: string;
    };
