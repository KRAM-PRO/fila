export type Quote = {
  household: number;
  pending: number;
  left: number;
  next: number;
  late: number;
  blocked: boolean;
  due_date: string;
  schedule: [string, number][];
  title: string;
  recovery: string;
  spent: number;
};
export type Receipt = {
  reference: string;
  household: number;
  member: number;
  method: string;
  cents: number;
  status: string;
  created: number;
  rule: string;
  delay_days: number;
  release_at: number;
  batch: string;
  reason: string;
  provider: string;
};
export type Rules = {
  cash: string;
  tpv: string;
  debit: string;
  delay: number;
  returns: string;
  costs: number;
  mixed: boolean;
  gateway: string;
};
export type Line = [string, string, string, number, string, string];
export type Rate = {
  title: string;
  base: number;
  adult: number;
  minor: number;
  discount: number;
  min: number;
  max: number;
  plan: number;
  award: number;
  opens: string;
  closes: string;
};
export type BillingData = {
  rules: Rules;
  quotes: Quote[];
  receipts: Receipt[];
  accounts: [string, string, string][];
  mandates: [number, string, string, string, number][];
  batches: [string, string, string, number, number, number][];
  lines: Line[];
  rates: { code: string; rate: Rate }[];
};
export type BillResult = {
  id?: string;
  xml?: string;
  added?: number;
  matched?: number;
  duplicates?: number;
};
