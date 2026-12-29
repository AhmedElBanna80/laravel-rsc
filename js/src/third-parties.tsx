// Scripts and frames of others, such as `@next/third-parties/google` has them. The difference: nothing is
// asked of Google before the visitor has agreed, unless `consent={false}` says that it is not needed.

import { useEffect, useState, useSyncExternalStore, type CSSProperties, type ReactNode } from 'react';

import Script from './script.js';

/** What the visitor is asked for. These components use the first two; others are yours. */
export type Purpose = 'analytics' | 'media' | (string & {});
export type Consent = Readonly<Partial<Record<Purpose, boolean>>>;

const KEY = 'inertia-rsc:consent';
/** For the server, which reads it in consent.rs. */
const COOKIE = 'rsc_consent';
const YEAR = 365 * 24 * 60 * 60;
const NONE: Consent = {};
const listeners = new Set<() => void>();
/** As it is stored, and read: the same object until it changes. */
let known: { text: string | null; consent: Consent } = { text: null, consent: NONE };
/** Answers that could not be stored. They hold until the document goes, or another tab stores newer ones. */
let unsaved: Consent | undefined;

function now(): Consent {
  if (unsaved) return unsaved;
  const text = stored();
  if (text !== known.text) known = { text, consent: parse(text) };
  return known.consent;
}

function stored(): string | null {
  try {
    const text = localStorage.getItem(KEY);
    if (text !== null) return text;
  } catch {
    // No storage.
  }
  try {
    return new RegExp(`(?:^|; )${COOKIE}=([^;]*)`).exec(document.cookie)?.[1] ?? null;
  } catch {
    return null; // On the server, or in a frame without an origin.
  }
}

function writeCookie(consent: Consent): void {
  const answers = Object.entries(consent).filter(([, answer]) => typeof answer === 'boolean');
  const text = new URLSearchParams(answers.map(([purpose, answer]) => [purpose, answer ? '1' : '0']));
  const cookie = `${COOKIE}=${text}; Path=/; Max-Age=${YEAR}; SameSite=Lax${location.protocol === 'https:' ? '; Secure' : ''}`;
  try {
    document.cookie = cookie;
  } catch {
    // In a frame without an origin.
  }
}

function parse(text: string | null): Consent {
  if (text !== null && !text.startsWith('{')) {
    return Object.fromEntries([...new URLSearchParams(text)].map(([purpose, answer]) => [purpose, answer === '1']));
  }
  try {
    const value: unknown = JSON.parse(text ?? '{}');
    return typeof value === 'object' && value !== null ? (value as Consent) : NONE;
  } catch {
    return NONE;
  }
}

/** Some browsers forget a cookie from a script after a week, and answers from before 1.15 have none. */
let renewed = false;

function subscribe(listener: () => void): () => void {
  if (!renewed && Object.keys(now()).length > 0) writeCookie(now());
  renewed = true;
  const elsewhere = ({ key }: StorageEvent) => {
    if (key === KEY || key === null) unsaved = undefined;
    listener();
  };
  listeners.add(listener);
  addEventListener('storage', elsewhere); // Another tab.
  return () => {
    listeners.delete(listener);
    removeEventListener('storage', elsewhere);
  };
}

/**
 * What the visitor has answered. A purpose that is not in it has not been answered yet.
 *
 * `onServer`: the answers as Rust read them, for the first HTML: `useConsent({ analytics: answer })`. Without it nothing
 * has been answered there, and a question for the visitor is on screen until the scripts run.
 */
export function useConsent(onServer?: { [purpose: string]: boolean | null | undefined }): Consent {
  const [first] = useState<Consent>(() => {
    const answers = Object.entries(onServer ?? NONE).filter(([, answer]) => typeof answer === 'boolean');
    return answers.length > 0 ? (Object.fromEntries(answers) as Consent) : NONE;
  });
  return useSyncExternalStore(subscribe, now, () => first);
}

/** Remembers the answers in this browser: `setConsent({ analytics: true, media: false })`. Others stay as they are. */
export function setConsent(answers: Consent): void {
  const consent = { ...now(), ...answers };
  const text = JSON.stringify(consent);
  try {
    localStorage.setItem(KEY, text);
    known = { text, consent };
    unsaved = undefined;
  } catch {
    unsaved = consent;
    try {
      localStorage.removeItem(KEY); // The next document asks again, and does not find an old "yes".
    } catch {
      // No storage at all.
    }
  }
  writeCookie(consent);
  events.forget();
  tags.forget();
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

function agreed(consent: Purpose | false): boolean {
  return consent === false || now()[consent] === true;
}

type Place = { layer: string; consent: Purpose | false };

/** Where events go: to the component that was mounted last and may pass them on. */
class Outlet {
  #open: Place[] = [];
  /** From effects that ran before that of the component, with what the visitor had answered then. */
  #early: { push: (layer: string) => void; answers: Consent }[] = [];
  #opened = false;

  open(place: Place): () => void {
    this.#open.push(place);
    const early = this.#early;
    this.#early = [];
    this.#opened = true;
    for (const { push, answers } of early) if (place.consent === false || answers[place.consent] === true) push(place.layer);
    return () => void (this.#open = this.#open.filter((other) => other !== place));
  }

  send(push: (layer: string) => void): void {
    if (typeof document === 'undefined') return;
    const place = this.#open.filter(({ consent }) => agreed(consent)).pop();
    if (place) push(place.layer);
    else if (this.#early.length < 100) {
      const event = { push, answers: now() };
      this.#early.push(event);
      // The next page brings its own component in the same moment, or it has none.
      if (this.#opened) setTimeout(() => (this.#early = this.#early.filter((other) => other !== event)));
    }
  }

  /** The visitor has answered anew. */
  forget(): void {
    this.#early = [];
  }
}

const events = new Outlet();
const tags = new Outlet();

/** By id: Google has been told of it, once for as long as the document lives. */
const told = new Set<string>();
/** What runs cannot be taken away. These hear of the visitor's answers, also when no component is there. */
const counters = new Map<string, Purpose | false>();
const containers = new Map<string, { asks: Set<Purpose | false>; denied: boolean }>();
let following = false;

function follow(): void {
  if (!following) subscribe(tell);
  following = true;
  tell();
}

function tell(): void {
  // This is how Google Analytics lets itself be silenced.
  counters.forEach((consent, id) => ((globalThis as unknown as Record<string, boolean>)[`ga-disable-${id}`] = !agreed(consent)));
  // Tag Manager has no such switch. Its tags of Google hear it, and its other tags when they ask for consent.
  containers.forEach((container, layer) => {
    // One layer has one state, also for two containers.
    const denied = ![...container.asks].every(agreed);
    if (denied === container.denied) return;
    container.denied = denied;
    const state = denied ? 'denied' : 'granted';
    // Who agrees to be counted has not agreed to advertisements.
    const ads = [...container.asks].every((purpose) => purpose === 'analytics') ? 'denied' : state;
    gtag(layer, 'consent', 'update', { ad_storage: ads, ad_user_data: ads, ad_personalization: ads, analytics_storage: state });
  });
}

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
    counters.set(gaId, consent);
    follow();
    if (!may) return;
    if (!told.has(gaId)) {
      told.add(gaId);
      gtag(dataLayerName, 'js', new Date());
      gtag(dataLayerName, 'config', gaId, ...(debugMode ? [{ debug_mode: true }] : []));
    }
    return events.open({ layer: dataLayerName, consent });
  }, [may, consent, gaId, dataLayerName, debugMode]);
  const layer = dataLayerName === 'dataLayer' ? '' : `&l=${encodeURIComponent(dataLayerName)}`;
  return may && <Script src={`https://www.googletagmanager.com/gtag/js?id=${encodeURIComponent(gaId)}${layer}`} />;
}

/** `sendGAEvent('event', 'buttonClicked', { value: 'xyz' })`. Does nothing for a visitor who has not agreed. */
export function sendGAEvent(...command: unknown[]): void {
  events.send((layer) => gtag(layer, ...command));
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
    const container = `${dataLayerName} ${gtmId} ${gtmScriptUrl}`;
    if (!told.has(container)) {
      told.add(container);
      const layer = (layers[dataLayerName] ??= []);
      layer.push({ 'gtm.start': Date.now(), event: 'gtm.js' });
      if (dataLayer) layer.push(dataLayer);
    }
    const here = containers.get(dataLayerName) ?? { asks: new Set(), denied: false };
    here.asks.add(consent);
    containers.set(dataLayerName, here);
    follow();
    return tags.open({ layer: dataLayerName, consent });
  }, [may, consent, gtmId, gtmScriptUrl, dataLayerName]);
  if (!may) return null;
  // Not `new URL`: it can be a path on this site, and Node has no address to complete it with.
  const [path, query] = gtmScriptUrl.split('?');
  const params = new URLSearchParams(query);
  const add = (name: string, value: string | undefined) => value && params.set(name, value);
  add('id', gtmId);
  add('l', dataLayerName === 'dataLayer' ? undefined : dataLayerName);
  add('gtm_auth', auth);
  add('gtm_preview', preview);
  add('gtm_cookies_win', preview && 'x');
  return <Script src={`${params}` ? `${path}?${params}` : path!} />;
}

/** `sendGTMEvent({ event: 'buttonClicked', value: 'xyz' })`. Does nothing for a visitor who has not agreed. */
export function sendGTMEvent(data: object): void {
  tags.send((layer) => (layers[layer] ??= []).push(data));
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
    return <iframe src={src} title={title} loading="lazy" allowFullScreen={allow === undefined} referrerPolicy="strict-origin-when-cross-origin" allow={allow} style={size} />;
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
  // By its key: asking for one map is not asking for the next.
  return <Frame key={url.href} title="Google Maps" height={300} words="Show the map from Google" {...frame} src={url.href} />;
}

export type YouTubeEmbedProps = FrameProps & {
  videoid: string;
  /** Of YouTube's player: `controls=0&start=10`. */
  params?: string;
};

export function YouTubeEmbed({ videoid, params = '', ...frame }: YouTubeEmbedProps): ReactNode {
  const src = `https://www.youtube-nocookie.com/embed/${encodeURIComponent(videoid)}${params && `?${params}`}`;
  // By its key: asking for one video is not asking for the next.
  return <Frame key={videoid} title="YouTube video" height={315} words="Show the video from YouTube" {...frame} src={src} allow="autoplay; encrypted-media; fullscreen" />;
}
