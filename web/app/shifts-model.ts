export type Duty = {
  id: string;
  duty_role: string;
  begins: number;
  ends: number;
  site: string;
  meeting: string;
  assignee: string;
  candidate: string;
  offered: number;
  cancelled: number;
  started: number;
  stopped: number;
};
export type State = {
  duties: Duty[];
  people: [string, string][];
  limits: [string, string][];
  availability: [string, string, number, number, number][];
  sites: Record<string, string>;
  events: [string, string][];
  me: string;
  stamp: number;
};
