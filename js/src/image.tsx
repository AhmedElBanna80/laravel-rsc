// `<Image>`, like `next/image`: the browser chooses a picture of the right size, which
// crates/inertia-rsc/src/images.rs makes. Built in for `.rsx` files, and client components can
// import it.

import { useCallback, useState, type ComponentProps, type CSSProperties } from 'react';
import { preload as preloadIn } from 'react-dom';

import { loader as appLoader, type ImageLoader } from './image-loader.js';

export type { ImageLoader };

/** As in images.rs, which refuses other widths. */
const SMALL = [16, 32, 48, 64, 96, 128, 256, 384];
const DEVICES = [640, 750, 828, 1080, 1200, 1920, 2048, 3840];

export type ImageProps = Omit<ComponentProps<'img'>, 'src' | 'srcSet' | 'width' | 'height' | 'alt' | 'ref'> & {
  /** A file in the app's `public` folder, such as `/photos/dunes.jpg`, or an allowed address. */
  src: string;
  /** What it shows, for who cannot see it. Empty for a decoration. */
  alt: string;
  /** Both are needed, unless it has `fill`, so that nothing moves when it arrives. */
  width?: number;
  height?: number;
  /** As large as the element around it, which has a `position`. */
  fill?: boolean;
  /** How wide it is on the page, such as `(max-width: 600px) 100vw, 33vw`. */
  sizes?: string;
  /** From 1 to 100, and one of those that `Images::qualities` allows. Default: 75. */
  quality?: number;
  /** For the main picture of the page: fetch it at once. */
  preload?: boolean;
  placeholder?: 'empty' | 'blur';
  /** A tiny copy for `placeholder="blur"`. `picture(…)` in Rust makes it. */
  blurDataURL?: string;
  /** In a client component: makes the addresses, for a service that resizes pictures. For all pictures: `imageLoader` in `vite.config.ts`. */
  loader?: ImageLoader;
  /** Use the file as it is. */
  unoptimized?: boolean;
};

const optimized: ImageLoader = ({ src, width, quality = 75 }) => `/_image?url=${encodeURIComponent(src)}&w=${width}&q=${quality}`;

/** What the `<img>` gets, for a `<picture>` or a background of your own. */
export function getImageProps({ fill, quality, loader = appLoader, preload, placeholder, blurDataURL, unoptimized, src, width, height, sizes, style, loading, ...rest }: ImageProps): { props: ComponentProps<'img'> & { src: string } } {
  if (!fill && (width === undefined || height === undefined)) throw new Error(`<Image src="${src}"> needs a \`width\` and a \`height\`, or \`fill\`.`);
  // A drawing has every size, and one in the address has nothing to fetch.
  const asItIs = unoptimized || /^(data|blob):/.test(src) || (!loader && /\.svg($|[?#])/i.test(src));
  const address = (width: number) => (loader ?? optimized)({ src, width, ...(quality !== undefined && { quality }) });
  let srcSet: string | undefined;
  let shown = src;
  if (!asItIs) {
    const all = [...SMALL, ...DEVICES];
    const byWidth = fill || sizes !== undefined;
    // As wide as the smallest part of a window that `sizes` names.
    const parts = [...(sizes?.matchAll(/(^|\s)(1?\d?\d)vw/g) ?? [])].map(([, , part]) => Number(part));
    const least = parts.length > 0 ? (DEVICES[0]! * Math.min(...parts)) / 100 : 0;
    const enough = (wanted: number) => all.find((other) => other >= wanted) ?? all.at(-1)!;
    const widths = byWidth ? (sizes === undefined ? DEVICES : all.filter((other) => other >= least)) : [...new Set([enough(width!), enough(width! * 2)])];
    srcSet = widths.map((other, at) => `${address(other)} ${byWidth ? `${other}w` : `${at + 1}x`}`).join(', ');
    shown = address(widths.at(-1)!);
  }
  const blur: CSSProperties =
    placeholder === 'blur' && blurDataURL ? { backgroundImage: `url("${blurDataURL}")`, backgroundSize: 'cover', backgroundPosition: '50% 50%', backgroundRepeat: 'no-repeat' } : {};
  const filling: CSSProperties = fill ? { position: 'absolute', inset: 0, width: '100%', height: '100%' } : {};
  return {
    props: {
      ...rest,
      loading: preload ? undefined : (loading ?? ('lazy' as const)),
      ...(preload && { fetchPriority: 'high' as const }),
      decoding: 'async' as const,
      ...(!fill && { width, height }),
      style: { ...filling, ...blur, ...style },
      // Before `src`: some browsers start with that one as soon as they see it.
      sizes: srcSet ? (sizes ?? (fill ? '100vw' : undefined)) : undefined,
      srcSet,
      src: shown,
    },
  };
}

export default function Image(props: ImageProps) {
  const [arrived, setArrived] = useState(false);
  const { props: img } = getImageProps(arrived ? { ...props, placeholder: 'empty' } : props);
  if (props.preload) {
    preloadIn(img.src, { as: 'image', fetchPriority: 'high', ...(img.srcSet && { imageSrcSet: img.srcSet }), ...(img.sizes && { imageSizes: img.sizes }) });
  }
  // It can be there before the scripts are.
  const ref = useCallback((element: HTMLImageElement | null) => void (element?.complete && element.naturalWidth > 0 && setArrived(true)), []);
  return (
    <img
      {...img}
      ref={ref}
      onLoad={(event) => {
        setArrived(true);
        props.onLoad?.(event);
      }}
    />
  );
}
