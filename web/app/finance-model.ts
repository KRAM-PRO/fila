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
export type State = {
  plan: {
    double: boolean;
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
