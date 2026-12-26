// PROTOTYPE. A type shared by client components, to show that imported types are followed.
export type VenueSummary = {
  id: number;
  name: string;
  tags: string[];
};

// EXPERIMENT (struct copy): a nested object, and field names written the TypeScript way.
export type Address = {
  city: string;
  postalCode: string;
};
export type VenueDetail = {
  id: number;
  displayName: string;
  address: Address;
  ratingCount?: number;
};
