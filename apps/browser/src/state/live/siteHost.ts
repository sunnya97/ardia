import { urlParts } from "../../lib/urlParts";
import type { LiveFolder } from "./types";

export const SITE_TABS_NAME = "Site Tabs";
const MAX_SITE_INPUT = 2048;
const MAX_HOSTNAME = 253;
const LABEL = /^(?!-)[a-z0-9-]{1,63}(?<!-)$/;
const IPV4 = /^\d{1,3}(?:\.\d{1,3}){3}$/;
const SCHEME = /^([a-z][a-z0-9+.-]*):\/\//i;
const WEB_SCHEME = /^https?$/i;
const AUTHORITY_END = /[/?#\\]/;

const isIpLiteral = (host: string) => host.startsWith("[") || IPV4.test(host);

function webHostOf(address: string): string | null {
  const parts = urlParts(address);
  if (!parts || (parts.scheme !== "https" && parts.scheme !== "http")) return null;
  const host = parts.host.endsWith(".") ? parts.host.slice(0, -1) : parts.host;
  if (!host) return null;
  if (isIpLiteral(host)) return host;
  return host.length <= MAX_HOSTNAME && host.split(".").every((label) => LABEL.test(label)) ? host : null;
}

export function normalizeSite(input: unknown): string | null {
  if (typeof input !== "string" || input.length > MAX_SITE_INPUT) return null;
  const text = input.trim();
  if (!text || /\s/.test(text)) return null;
  const scheme = SCHEME.exec(text);
  if (scheme && !WEB_SCHEME.test(scheme[1]!)) return null;
  const authority = (scheme ? text.slice(scheme[0].length) : text).split(AUTHORITY_END, 1)[0];
  if (!authority || authority.includes("@") || authority.endsWith(":")) return null;
  return webHostOf(`https://${authority}/`);
}

export function webHostOfUrl(url: string): string | null {
  const authority = /^https?:\/\/([^/?#\\]+)/i.exec(url)?.[1];
  if (!authority) return null;
  const hostPort = authority.slice(authority.lastIndexOf("@") + 1);
  return webHostOf(`https://${hostPort}/`);
}

export function hostInSite(host: string | null, site: string): boolean {
  if (!host) return false;
  if (host === site) return true;
  return !isIpLiteral(site) && !isIpLiteral(host) && host.endsWith(`.${site}`);
}

export const isSiteTabUrl = (url: string, site: string) => hostInSite(webHostOfUrl(url), site);

export const siteFolderFields = (site: string | undefined): Partial<LiveFolder> => (site ? { name: site, sources: [], site } : { sources: [] });

export function restoredFolder(folder: LiveFolder): LiveFolder {
  if (folder.kind !== "siteTabs") return folder;
  const { site: savedSite, ...rest } = folder;
  const site = normalizeSite(savedSite) ?? undefined;
  const name = typeof folder.name === "string" && folder.name.trim() ? folder.name : (site ?? SITE_TABS_NAME);
  return { ...rest, ...siteFolderFields(site), name };
}
