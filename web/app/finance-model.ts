export type Entry = {
  id: string;
  actor: string;
  label: string;
  debit: string;
  credit: string;
  cents: number;
  status: string;
  instant: number;
  source: string;
  reversal: string;
};
export type ExpensePayment = {
  id: string;
  method: "cash" | "bank";
  cents: number;
  instant: number;
  actor?: string;
  memo?: string;
  till?: string;
  reversal: string;
  reversed: string;
};
export type Claim = {
  id: string;
  actor?: string;
  label: string;
  own: boolean;
  status:
    | "requested"
    | "approved"
    | "partial"
    | "paid"
    | "rejected"
    | "withdrawn"
    | "reversed";
  cents: number;
  instant: number;
  paid: number;
  pending: number;
  legacy: boolean;
  reviewer?: string;
  reviewed: number;
  decision: string;
  mime: string;
  payments: ExpensePayment[];
};
export type State = {
  claims: Claim[];
  plan: {
    double: boolean;
    payable: string;
    accounts: Record<string, string>;
    budgets: Record<string, number>;
  };
  entries: Entry[];
  closed: boolean;
  seals: [string, number, number, string][];
  summary: Record<string, number>;
  previous: Record<string, number>;
  banks: [string, number, number][];
  delta: Entry[];
  me: string;
  people: [string, string][];
};
