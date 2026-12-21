type MapOf<T> = Record<string, T>;
export type Sku = {
  label: string;
  category: string;
  unit: string;
  price: number;
  pack: number;
  cost: number;
  minimum: number;
  controlled: boolean;
  recipe: MapOf<number>;
  zone: string;
  allergens: string;
};
export type Purchase = {
  id: string;
  supplier: string;
  sku: string;
  units: number;
  size: number;
  price: number;
  deposit: number;
  discount: number;
  shipping: number;
  tax: number;
  total: number;
  paid: number;
  site: string;
  note: string;
  invoice: string;
  state: string;
  returned: number;
  credit: number;
  created: number;
  docs: string[];
};
export type Inventory = {
  sites: MapOf<string>;
  locations: MapOf<MapOf<number>>;
  products: MapOf<{
    price: number;
    zone: string;
    allergens: string;
    controlled: boolean;
  }>;
  costs: MapOf<number>;
  usage: [string, number][];
  events: {
    instant: number;
    site: string;
    sku: string;
    quantity: number;
    reason: string;
    operation: string;
  }[];
  book: {
    skus: MapOf<Sku>;
    sites: MapOf<string>;
    vendors: MapOf<string>;
    lots: {
      sku: string;
      site: string;
      quantity: number;
      code: string;
      expires: number;
    }[];
    orders: Purchase[];
  };
};
