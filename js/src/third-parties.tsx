// Scripts and frames of others, such as `@next/third-parties/google` has them. The difference: nothing is
// asked of Google before the visitor has agreed, unless `consent={false}` says that it is not needed.

import { useEffect, useState, useSyncExternalStore, type CSSProperties, type ReactNode } from 'react';

import Script from './script.js';

/** What the visitor is asked for. These components use the first two; others are yours. */
export type Purpose = 'analytics' | 'media' | (string & {});
export type Consent = Readonly<Partial<Record<Purpose, boolean>>>;

const KEY = 'inertia-rsc:consent';
const NONE: Consent = {};
const listeners = new Set<() => void>();
/** As it is stored, and read: the same object until it changes. */
let known: { text: string | null; consent: Consent } = { text: null, consent: NONE };

function now(): Consent {
  let text: string | null;
  try {
    text = localStorage.getItem(KEY);
  } catch {
    return known.consent; // No storage: it is remembered until the document goes.
  }
  if (text !== known.text) known = { text, consent: parse(text) };
  return known.consent;
}

function parse(text: string | null): Consent {
  try {
    const value: unknown = JSON.parse(text ?? '{}');
    return typeof value === 'object' && value !== null ? (value as Consent) : NONE;
  } catch {
    return NONE;
  }
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  addEventListener('storage', listener); // Another tab.
  return () => {
    listeners.delete(listener);
    removeEventListener('storage', listener);
  };
}

/** What the visitor has answered. A purpose that is not in it has not been answered yet. */
export function useConsent(): Consent {
  return useSyncExternalStore(subscribe, now, () => NONE);
}

/** Remembers the answers in this browser: `setConsent({ analytics: true, media: false })`. Others stay as they are. */
export function setConsent(answers: Consent): void {
  const consent = { ...now(), ...answers };
  const text = JSON.stringify(consent);
  known = { text, consent };
  try {
    localStorage.setItem(KEY, text);
  } catch {
    // No storage.
  }
  listeners.forEach((listener) => listener());
}

type Asks = {
  /** What the visitor must have agreed to, or `false` when no one has to. */
  consent?: Purpose | false;
};

function useMay(consent: Purpose | false): boolean {
  const answers = useConsent();
  return consent === false || answers[consent] === true;
}

type Layer = unknown[];
const layers = globalThis as unknown as Record<string, Layer | undefined>;
/** Where events go. Without it nobody listens, or the visitor has not agreed. */
let analytics: string | undefined;
let tags: string | undefined;
/** By id: Google has been told of it, once for as long as the document lives. */
const told = new Set<string>();

/** Google wants the `arguments` of a function here, not an array. */
function gtag(layer: string, ..._command: unknown[]): void {
  function command(..._all: unknown[]) {
    (layers[layer] ??= []).push(arguments);
  }
  command(..._command);
}

export type GoogleAnalyticsProps = Asks & { gaId: string; dataLayerName?: string; debugMode?: boolean };

/** Google Analytics 4. It counts visits of Inertia by itself, when "Enhanced measurement" is on. */
export function GoogleAnalytics({ gaId, dataLayerName = 'dataLayer', debugMode = false, consent = 'analytics' }: GoogleAnalyticsProps): ReactNode {
  const may = useMay(consent);
  useEffect(() => {
    // A script that runs cannot be taken away. This is how Google lets it be silenced.
    (globalThis as unknown as Record<string, boolean>)[`ga-disable-${gaId}`] = !may;
    if (!may) return;
    if (!told.has(gaId)) {
      told.add(gaId);
      gtag(dataLayerName, 'js', new Date());
      gtag(dataLayerName, 'config', gaId, ...(debugMode ? [{ debug_mode: true }] : []));
    }
    analytics = dataLayerName;
    return () => void (analytics = undefined);
  }, [may, gaId, dataLayerName, debugMode]);
  const layer = dataLayerName === 'dataLayer' ? '' : `&l=${encodeURIComponent(dataLayerName)}`;
  return may && <Script src={`https://www.googletagmanager.com/gtag/js?id=${encodeURIComponent(gaId)}${layer}`} />;
}

/** `sendGAEvent('event', 'buttonClicked', { value: 'xyz' })`. Does nothing for a visitor who has not agreed. */
export function sendGAEvent(...command: unknown[]): void {
  if (analytics !== undefined) gtag(analytics, ...command);
}

export type GoogleTagManagerProps = Asks & {
  gtmId?: string;
  /** Your own server for tags, in place of Google's. */
  gtmScriptUrl?: string;
  /** What the container starts with. */
  dataLayer?: object;
  dataLayerName?: string;
  auth?: string;
  preview?: string;
};

export function GoogleTagManager({ gtmId, gtmScriptUrl = 'https://www.googletagmanager.com/gtm.js', dataLayer, dataLayerName = 'dataLayer', auth, preview, consent = 'analytics' }: GoogleTagManagerProps): ReactNode {
  const may = useMay(consent);
  useEffect(() => {
    if (!may) return;
    const layer = (layers[dataLayerName] ??= []);
    if (!layer.some((entry) => (entry as { event?: string })?.event === 'gtm.js')) {
      layer.push({ 'gtm.start': Date.now(), event: 'gtm.js' });
      if (dataLayer) layer.push(dataLayer);
    }
    tags = dataLayerName;
    return () => void (tags = undefined);
  }, [may, dataLayerName]);
  if (!may) return null;
  const url = new URL(gtmScriptUrl);
  const add = (name: string, value: string | undefined) => value && url.searchParams.set(name, value);
  add('id', gtmId);
  add('l', dataLayerName === 'dataLayer' ? undefined : dataLayerName);
  add('gtm_auth', auth);
  add('gtm_preview', preview);
  add('gtm_cookies_win', preview && 'x');
  return <Script src={url.href} />;
}

/** `sendGTMEvent({ event: 'buttonClicked', value: 'xyz' })`. Does nothing for a visitor who has not agreed. */
export function sendGTMEvent(data: object): void {
  if (tags !== undefined) (layers[tags] ??= []).push(data);
}

type FrameProps = Asks & {
  width?: number | string;
  height?: number | string;
  style?: CSSProperties;
  /** What a screen reader says of it. */
  title?: string;
  /** Shown until the visitor agrees, or asks for this one alone. */
  placeholder?: (show: () => void) => ReactNode;
};

function Frame({ src, consent = 'media', width = '100%', height, style, title, placeholder, allow, words }: FrameProps & { src: string; allow?: string; words: string }): ReactNode {
  const may = useMay(consent);
  const [asked, setAsked] = useState(false);
  const size: CSSProperties = { display: 'block', width, height, border: 0, ...style };
  if (may || asked) {
    return <iframe src={src} title={title} loading="lazy" allowFullScreen referrerPolicy="strict-origin-when-cross-origin" allow={allow} style={size} />;
  }
  const show = () => setAsked(true);
  if (placeholder) return placeholder(show);
  // The same size, so that nothing moves.
  return (
    <div style={{ ...size, display: 'grid', placeItems: 'center' }}>
      <button type="button" onClick={show}>
        {words}
      </button>
    </div>
  );
}

export type GoogleMapsEmbedProps = FrameProps & {
  apiKey: string;
  mode: 'place' | 'view' | 'directions' | 'streetview' | 'search';
  q?: string;
  center?: string;
  zoom?: number | string;
  maptype?: 'roadmap' | 'satellite';
  language?: string;
  region?: string;
  /** Others that a mode needs, such as `origin` and `destination`. */
  more?: Record<string, string>;
};

export function GoogleMapsEmbed({ apiKey, mode, q, center, zoom, maptype, language, region, more, ...frame }: GoogleMapsEmbedProps): ReactNode {
  const url = new URL(`https://www.google.com/maps/embed/v1/${mode}`);
  const all = { key: apiKey, q, center, zoom, maptype, language, region, ...more };
  for (const [name, value] of Object.entries(all)) if (value !== undefined) url.searchParams.set(name, String(value));
  return <Frame title="Google Maps" height={300} words="Show the map from Google" {...frame} src={url.href} />;
}

export type YouTubeEmbedProps = FrameProps & {
  videoid: string;
  /** Of YouTube's player: `controls=0&start=10`. */
  params?: string;
};

export function YouTubeEmbed({ videoid, params = '', ...frame }: YouTubeEmbedProps): ReactNode {
  const src = `https://www.youtube-nocookie.com/embed/${encodeURIComponent(videoid)}${params && `?${params}`}`;
  return <Frame title="YouTube video" height={315} words="Show the video from YouTube" {...frame} src={src} allow="autoplay; encrypted-media; fullscreen" />;
}
