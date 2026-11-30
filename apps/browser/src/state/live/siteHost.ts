const MAX_SITE_INPUT = 2048;
const MAX_HOSTNAME = 253;
const LABEL = /^(?!-)[a-z0-9-]{1,63}(?<!-)$/;
const IPV4 = /^\d{1,3}(?:\.\d{1,3}){3}$/;
const HAS_SCHEME = /^[a-z][a-z0-9+.-]*:\/\//i;

const isIpLiteral = (host: string) => host.startsWith("[") || IPV4.test(host);

function webHostOf(url: URL): string | null {
  if (url.protocol !== "https:" && url.protocol !== "http:") return null;
  const host = url.hostname.endsWith(".") ? url.hostname.slice(0, -1) : url.hostname;
  if (!host) return null;
  if (isIpLiteral(host)) return host;
  return host.length <= MAX_HOSTNAME && host.split(".").every((label) => LABEL.test(label)) ? host : null;
}

function parsed(text: string): URL | null {
  try {
    return new URL(text);
  } catch {
    return null;
  }
}

export function normalizeSite(input: unknown): string | null {
  if (typeof input !== "string") return null;
  const text = input.trim();
  if (!text || text.length > MAX_SITE_INPUT || /\s/.test(text)) return null;
  const url = parsed(HAS_SCHEME.test(text) ? text : `https://${text}`);
  if (!url || url.username || url.password) return null;
  return webHostOf(url);
}

export function webHostOfUrl(url: string): string | null {
  const u = url ? parsed(url) : null;
  return u ? webHostOf(u) : null;
}

export function hostInSite(host: string | null, site: string): boolean {
  if (!host) return false;
  if (host === site) return true;
  return !isIpLiteral(site) && !isIpLiteral(host) && host.endsWith(`.${site}`);
}

export const isSiteTabUrl = (url: string, site: string) => hostInSite(webHostOfUrl(url), site);
