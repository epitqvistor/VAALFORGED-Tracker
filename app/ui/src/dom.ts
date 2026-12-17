import { version } from "../../package.json";
import { esc } from "./format";
import { PAINTINGS } from "./paintings";

export const $ = <T extends HTMLElement = HTMLElement>(selector: string, root: ParentNode = document): T => {
  const found = root.querySelector<T>(selector);
  if (!found) throw new Error(`no ${selector}`);
  return found;
};

/** Makes `el` hold `html`, keeping every element that is still there, so hover, focus and scroll survive. */
export function morph(el: Element, html: string): void {
  const wanted = document.createElement("template");
  wanted.innerHTML = html;
  children(el, wanted.content);
}

const key = (n: Node) => (n instanceof Element ? n.getAttribute("data-k") : null);

function children(parent: Node, wanted: Node): void {
  // Several of one name stand for each other in their order.
  const keyed = new Map<string, Node[]>();
  for (const n of parent.childNodes) {
    const k = key(n);
    if (k !== null) keyed.set(k, [...(keyed.get(k) ?? []), n]);
  }
  let at = parent.firstChild;
  for (const want of [...wanted.childNodes]) {
    const k = key(want);
    let have: Node | null = k === null ? at : (keyed.get(k)?.shift() ?? null);
    if (have && (have.nodeName !== want.nodeName || key(have) !== k)) have = null;
    if (!have) {
      parent.insertBefore(want, at);
      continue;
    }
    if (have === at) at = at.nextSibling;
    else parent.insertBefore(have, at);
    if (have instanceof Element && want instanceof Element) {
      attributes(have, want);
      children(have, want);
    } else if (have.nodeValue !== want.nodeValue) have.nodeValue = want.nodeValue;
  }
  while (at) {
    const next = at.nextSibling;
    at.parentNode?.removeChild(at);
    at = next;
  }
}

function attributes(have: Element, want: Element): void {
  for (const { name } of [...have.attributes]) if (!want.hasAttribute(name)) have.removeAttribute(name);
  for (const { name, value } of want.attributes) if (have.getAttribute(name) !== value) have.setAttribute(name, value);
  // Once used, these no longer follow their attributes.
  if (have instanceof HTMLInputElement && want instanceof HTMLInputElement && have !== document.activeElement) {
    if (have.type === "checkbox") have.checked = want.hasAttribute("checked");
    if (have.type === "range") have.value = want.value;
  }
}

/** Pictures the game does not have. */
const missing = new Set<string>();

/** The window keeps pictures for a day; the version in the address makes it ask again after an update. */
export const artUrl = (key: string) => `http://art.localhost/${encodeURI(key)}?${version}`;

/** Waits until the window's own pictures are there, so it never shows half a frame; gives up after a few seconds. */
export async function preload(theme: string): Promise<void> {
  const ui = ["corner-tl", "corner-tr", "side-l", "side-r", "top", "jewel", "crest-top", "crest-bottom", "plate"];
  const keys = [`painting/${theme}`, ...ui.map((piece) => `ui/${theme}/${piece}`)];
  const loads = keys.map((key) => {
    const img = new Image();
    img.src = `http://art.localhost/${key}`; // the very address base.css uses
    return img.decode().catch(() => {});
  });
  await Promise.race([Promise.all(loads), new Promise((done) => setTimeout(done, 8000))]);
}

/** An item's picture; its name stands in when there is none. */
export function icon(item: { icon: string | null; name: string }, width?: number): string {
  const name = esc(item.name);
  if (!item.icon || missing.has(artUrl(`icon/${item.icon}`))) return `<span class="noicon" title="${name}">${name}</span>`;
  const style = width ? ` style="width:${width}px"` : "";
  return `<img src="${esc(artUrl(`icon/${item.icon}`))}" alt="${name}" title="${name}"${style} draggable="false">`;
}

/** Nothing beside a value that is not known. */
export const orb = (kind: "div" | "c" | null) =>
  kind === null ? "" : icon({
    icon: `Art/2DItems/Currency/${kind === "div" ? "CurrencyModValues" : "CurrencyRerollRare"}.dds`,
    name: kind === "div" ? "Divine Orb" : "Chaos Orb",
  });

const BLANK_RUNE = `<svg class="norune" viewBox="0 0 80 80" aria-hidden="true"><path d="M40 20 58 40 40 60 22 40Z" fill="none" stroke="currentColor" stroke-width="3"/></svg>`;

const rune = (path: string | null) =>
  path && !missing.has(artUrl(`rune/${path}`)) ? `<img class="rune" src="${esc(artUrl(`rune/${path}`))}" alt="" draggable="false">` : BLANK_RUNE;

const paintingUrl = (map: string | null) => {
  const art = map && PAINTINGS[map];
  const url = art ? artUrl(`card/${art}`) : null;
  return url && !missing.has(url) ? url : null;
};

/** What a map's round badge holds: its painting, or else the sign it has on the Atlas. */
export function badge(map: string | null, sign: string | null): string {
  const url = paintingUrl(map);
  return url ? `<img class="face" src="${esc(url)}" alt="" draggable="false">` : rune(sign);
}

/** The painting of a map, for the head of what is said about it; nothing for a map without one. */
export function painting(map: string): string {
  const url = paintingUrl(map);
  return url ? `<img class="mapart" data-k="art-${esc(map)}" src="${esc(url)}" alt="" draggable="false">` : "";
}

/** A missing picture gives way to a name or a plain sign, a painting to nothing. */
export function watchMissingPictures(): void {
  document.addEventListener(
    "error",
    (e) => {
      const img = e.target;
      if (!(img instanceof HTMLImageElement)) return;
      missing.add(img.src);
      if (img.classList.contains("mapart")) img.remove();
      else if (img.matches(".rune, .face")) img.outerHTML = BLANK_RUNE;
      else img.replaceWith(Object.assign(document.createElement("span"), { className: "noicon", title: img.alt, textContent: img.alt }));
    },
    true,
  );
}
