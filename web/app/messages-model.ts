export type Letter = [string, string, string, number, number, string];
export type Template = { title: string; body: string };
export type Campaign = Template & {
  id: string;
  segment: string;
  meeting: string;
  sender: string;
  google_class: string;
  apple_type: string;
  sms_route: string;
  whatsapp_route: string;
  channels: string;
  automatic: string;
  due: number;
  cancelled: number;
};
export type PushSettings = {
  key: string | null;
  eligible: boolean;
  devices: {
    id: string;
    label: string;
    changed: number;
    fingerprint: string;
    preview: boolean;
    current: boolean;
  }[];
};
export type ReminderKind = "instalment" | "overdue" | "expiry" | "shift";
export type ReminderRule = {
  kind: ReminderKind;
  lead: number;
  channels: string;
  sender: string;
  enabled: number;
  last_run: number;
  next_run: number;
};
export type Reach = {
  selected: number;
  people: number;
  deliveries: number;
  devices: number;
  channels: Record<string, number>;
  declined: number;
  restricted: number;
  unavailable: number;
};
export type CampaignCounts = {
  people: number;
  read: number;
  app_read: number;
  attempts: number;
  latest: number;
  first?: Reach;
  measured?: number;
};
export type State = {
  choices: [number, string, number][];
  reach: Record<string, CampaignCounts>;
  reminders?: {
    rules: ReminderRule[];
    stats: [kind: ReminderKind, events: number, people: number, last: number][];
  };
  muted_reminders?: ReminderKind[];
  push?: PushSettings;
  push_stats?: [string, string, string, number][];
  pref: string;
  phone: string;
  inbox: Letter[];
  changed: number;
  templates: Record<string, Template>;
  campaigns: Campaign[];
  stats: [string, string, string, number, number][];
  sender?: string | null;
  apple_wallet?: {
    type: string;
    eligible: boolean;
    devices: number;
    serial: string;
    active: boolean;
  };
  apple_stats?: [state: string, count: number][];
  google_pass?: {
    id: string;
    closing: number;
    state: string;
    issue: string;
    synced: number;
    live: boolean;
    eligible: boolean;
  };
  google_pass_stats?: [state: string, issue: string, count: number][];
  google_wallet?: {
    pass_id: string;
    class_id: string | null;
    eligible: boolean;
    active: boolean;
  };
  google_deliveries?: [
    campaign: string,
    id: string,
    status: string,
    issue: string,
    name: string,
  ][];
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
