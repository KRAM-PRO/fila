import type { BrandKit } from "./model";
type Shop = {
  adapter: "stripe-live" | "redsys-live";
  bizum: boolean;
  yr: number;
};
export type GuestCard = {
  icon?: string;
  accent?: string;
  kit?: Pick<BrandKit, "font" | "backdrop" | "welcome" | "ticket">;
  online?: Shop;
  pass: string;
  balance: number;
  history: [number, number, number, string][];
  code: string;
  name?: string;
  web?: boolean;
  rate?: number;
  label?: string;
  cents?: number;
};
export type Visitors = {
  online?: Shop;
  guest_enabled: boolean;
  entry_enabled: boolean;
  config: {
    guests: {
      rate: number;
      cap: number;
      age: string;
      web: boolean;
      verify_hours: number;
    };
    rules: Record<
      string,
      {
        price: number;
        paid: boolean;
        pass_only: boolean;
        reentry: boolean;
        advance: boolean;
      }
    >;
  };
  events: {
    id: string;
    title: string;
    begins: string;
    finishes: string;
    capacity: number;
    inside: number;
    visits: number;
    issued: number;
  }[];
  tickets: {
    id: string;
    meeting: string;
    label: string;
    cents: number;
    method: string;
    pass: string;
    revoked: number;
  }[];
  visitors: { pass: string; balance: number }[];
};
