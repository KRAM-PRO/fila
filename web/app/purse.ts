export type Pack = {
  title: string;
  cents: number;
  points: number;
  bonus: number;
  meeting: string;
  until: string;
  cap: number;
};
export type PointRules = {
  reload: string;
  rate: number;
  guest_rate: number;
  cap: number;
  pending: string;
  transfer: string;
  limit: number;
  per_transfer: number;
  incoming: number;
  request_hours: number;
  origins: string[];
  minors: boolean;
  first_expiry: boolean;
  days: number;
  promo_days: number;
  warning: number;
  packs: Pack[];
};
export type Balance = {
  transfer?: { sent: number; received: number; available: number };
  mode: string;
  expires: number;
  fee: number;
  extra: number;
  locked: boolean;
  total: number;
  blocked: boolean;
  pin?: boolean;
  photo?: string;
  profile?: {
    reserved: number;
    daily: number;
    denied: string;
    denied_item: string;
  };
  lots?: {
    id: string;
    origin: string;
    remaining: number;
    expires: number;
    meeting: string;
  }[];
};
export type TransferPart = {
  origin: string;
  points: number;
  expires: number;
  meeting: string;
};
export type Purse = {
  alias: string;
  rules: PointRules;
  balances: Record<number, Balance>;
  requests: {
    id: string;
    sender: number;
    recipient: number;
    initiator: number;
    expires: number;
    decided: number;
    can_answer: boolean;
    parts: TransferPart[];
    points: number;
    status: string;
    created: number;
  }[];
  history: {
    member: number;
    instant: number;
    delta: number;
    kind: string;
    cents: number;
    method: string;
    other: number;
  }[];
};
