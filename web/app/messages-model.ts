export type Letter = [string, string, string, number, number, string];
export type Template = { title: string; body: string };
export type Campaign = Template & {
  id: string;
  segment: string;
  sender: string;
  channels: string;
  automatic: string;
  due: number;
  cancelled: number;
};
export type State = {
  pref: string;
  phone: string;
  inbox: Letter[];
  changed: number;
  templates: Record<string, Template>;
  campaigns: Campaign[];
  stats: [string, string, string, number, number][];
  sender?: string | null;
  mail_pause?: number;
  mail?: [
    campaign: string,
    id: string,
    status: string,
    issue: string,
    tries: number,
    retry: number,
    reference: string,
    name: string,
  ][];
};
