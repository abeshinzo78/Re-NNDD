const ALLOWED_TAGS = new Set(['A', 'B', 'BR', 'EM', 'FONT', 'I', 'P', 'S', 'SPAN', 'STRONG', 'U']);

const ALLOWED_ATTRS: Record<string, ReadonlySet<string>> = {
  A: new Set(['href']),
  FONT: new Set(['color']),
};

const SAFE_URL_SCHEMES = new Set(['http:', 'https:', 'mailto:']);
function isSafeRelativeHref(href: string): boolean {
  return href.startsWith('#') || href.startsWith('/');
}

function isSafeHref(href: string): boolean {
  const trimmed = href.trim();
  if (!trimmed) return false;
  if (isSafeRelativeHref(trimmed)) return true;
  try {
    const u = new URL(trimmed);
    return SAFE_URL_SCHEMES.has(u.protocol);
  } catch {
    return false;
  }
}

function isSafeColor(value: string): boolean {
  const v = value.trim();
  if (v.length === 0 || v.length > 32) return false;
  return /^(#[0-9a-fA-F]{3,8}|[a-zA-Z]+|rgba?\([\d.,\s%]+\))$/.test(v);
}

function sanitizeNode(node: Node, out: Node, doc: Document): void {
  for (const child of Array.from(node.childNodes)) {
    if (child.nodeType === Node.TEXT_NODE) {
      out.appendChild(doc.createTextNode(child.nodeValue ?? ''));
      continue;
    }
    if (child.nodeType !== Node.ELEMENT_NODE) {
      continue;
    }
    const el = child as Element;
    const tag = el.tagName.toUpperCase();
    if (!ALLOWED_TAGS.has(tag)) {
      sanitizeNode(el, out, doc);
      continue;
    }
    const replacement = doc.createElement(tag.toLowerCase());
    const allowedAttrs = ALLOWED_ATTRS[tag];
    if (allowedAttrs) {
      for (const attr of Array.from(el.attributes)) {
        if (!allowedAttrs.has(attr.name.toLowerCase())) continue;
        const name = attr.name.toLowerCase();
        const value = attr.value;
        if (tag === 'A' && name === 'href') {
          if (!isSafeHref(value)) continue;
          replacement.setAttribute('href', value);
          replacement.setAttribute('rel', 'noopener noreferrer');
          replacement.setAttribute('target', '_blank');
        } else if (tag === 'FONT' && name === 'color') {
          if (!isSafeColor(value)) continue;
          replacement.setAttribute('color', value);
        }
      }
    }
    sanitizeNode(el, replacement, doc);
    out.appendChild(replacement);
  }
}

export function sanitizeDescriptionHtml(input: string | null | undefined): string {
  if (!input) return '';
  if (typeof DOMParser === 'undefined') {
    return escapeHtmlEntities(input);
  }
  const doc = new DOMParser().parseFromString(`<!doctype html><body>${input}`, 'text/html');
  const body = doc.body;
  const out = doc.createElement('div');
  sanitizeNode(body, out, doc);
  return out.innerHTML;
}

const HTML_ENTITY_MAP: Record<string, string> = {
  '&': '&amp;',
  '<': '&lt;',
  '>': '&gt;',
  '"': '&quot;',
  "'": '&#39;',
};

function escapeHtmlEntities(input: string): string {
  return input.replace(/[&<>"']/g, (c) => HTML_ENTITY_MAP[c] ?? c);
}
