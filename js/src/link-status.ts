// What a link says about its own visit. Free of imports from the rest of this package:
// client components import it.

import { createContext, useContext } from 'react';

export type LinkStatus = { pending: boolean };
export const LinkContext = createContext<LinkStatus>({ pending: false });

/**
 * For a component inside a `<Link>`: is the page that it leads to on its way? As in
 * Next.js. Outside a link it is never pending.
 */
export const useLinkStatus = (): LinkStatus => useContext(LinkContext);
