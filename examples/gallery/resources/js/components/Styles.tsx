import { useServerInsertedHTML } from 'inertia-rsc/navigation';
import { useState, type ReactNode } from 'react';

import { SheetContext, type Sheet } from '../lib/styles';

/** Around everything that uses these styles, so that the first HTML has them. */
export default function Styles({ children }: { children: ReactNode }) {
  const [sheet] = useState<Sheet>(() => ({ fresh: [], known: new Set() }));
  useServerInsertedHTML(() => {
    const css = sheet.fresh.splice(0).join('');
    return css && <style data-css={[...sheet.known].join(' ')} dangerouslySetInnerHTML={{ __html: css }} />;
  });
  return <SheetContext value={sheet}>{children}</SheetContext>;
}
