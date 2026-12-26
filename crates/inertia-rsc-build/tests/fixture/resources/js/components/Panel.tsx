// Children of several kinds, texts from a fixed set in a list and in an object,
// and mixed types that may be null.
import type { ReactNode } from 'react';

type Style = { tone: 'info' | 'warning'; size?: 'small' | 'large' };
type Props = {
  children: string;
  style: Style;
  tones?: ('info' | 'warning')[];
  extra?: string | number | null;
  footers?: ReactNode[];
  find?: (id: number) => Promise<Style | null>;
};

export default function Panel({ children, style, tones, extra, footers }: Props) {
  return (
    <div className={`${style.tone} ${style.size ?? ''} ${tones?.join(' ')}`}>
      {children} {extra} {footers}
    </div>
  );
}
