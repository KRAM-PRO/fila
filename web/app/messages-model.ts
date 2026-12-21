export type Letter = [string, string, string, number, number, string];
export type Template = { title: string; body: string };
export type Campaign = Template & {
  id: string;
  segment: string;
  sender: string;
  sms_route: string;
  whatsapp_route: string;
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
  twilio?: {
    sms: string | null;
    whatsapp: string | null;
    prefixes: string[];
    text: string;
  };
  phone_deliveries?: [
    campaign: string,
    id: string,
    channel: string,
    status: string,
    issue: string,
    reference: string,
    name: string,
  ][];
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
