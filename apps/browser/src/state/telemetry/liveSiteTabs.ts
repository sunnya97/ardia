import type { ConsentToken } from "./choice";
import { consentOrNow, countFor } from "./countFor";

let foldersCreated = 0;
let activations = 0;

export function noteSiteTabsFolderCreated(consent: ConsentToken | null) {
  countFor(consentOrNow(consent), () => void foldersCreated++);
}

export function noteSiteTabActivation() {
  countFor(consentOrNow(undefined), () => void activations++);
}

export function takeLiveSiteTabsCounts() {
  const taken = { live_site_tabs_folders_created: foldersCreated, live_site_tabs_activations: activations };
  foldersCreated = 0;
  activations = 0;
  return taken;
}
