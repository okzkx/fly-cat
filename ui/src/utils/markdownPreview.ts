export function dirnameNormalized(filePath: string): string {
  const n = filePath.replace(/\\/g, "/");
  const i = n.lastIndexOf("/");
  if (i <= 0) return n;
  return n.slice(0, i);
}

export function resolveAgainstMdFile(mdFilePath: string, src: string): string {
  if (/^https?:\/\//i.test(src) || src.startsWith("data:")) {
    return src;
  }
  const normalizedSrc = src.replace(/\\/g, "/");
  if (normalizedSrc.startsWith("/") || /^[a-zA-Z]:\//.test(normalizedSrc)) {
    return normalizedSrc;
  }
  const mdDir = dirnameNormalized(mdFilePath);
  const baseSegs = mdDir.split("/").filter((s) => s.length > 0);
  for (const part of normalizedSrc.split("/")) {
    if (part === "" || part === ".") continue;
    if (part === "..") {
      baseSegs.pop();
    } else {
      baseSegs.push(part);
    }
  }
  return baseSegs.join("/");
}

/**
 * 双宿本地图片重写（根治 F-07）：
 * 1. 优先命中后端返回的安全内联 `inlineImages` data URI（Tauri 与 AGY MCP App 100% 通用）；
 * 2. 若未内联且当前宿主支持 `convertFileSrc`（Tauri 桌面端），回退 `asset://` 本地转换。
 */
export function rewritePreviewImages(
  html: string,
  mdOutputPath: string,
  inlineImages?: Record<string, string>,
  convertFileSrc?: (filePath: string) => string
): string {
  const wrapped = `<div data-md-preview-root="1">${html}</div>`;
  const doc = new DOMParser().parseFromString(wrapped, "text/html");
  const root = doc.querySelector("[data-md-preview-root]");
  if (!root) return html;

  for (const img of root.querySelectorAll("img")) {
    const src = img.getAttribute("src");
    if (!src || /^https?:\/\//i.test(src) || src.startsWith("data:")) {
      continue;
    }

    if (inlineImages && inlineImages[src]) {
      img.setAttribute("src", inlineImages[src]);
      continue;
    }

    if (convertFileSrc && mdOutputPath) {
      const absolutePosix = resolveAgainstMdFile(mdOutputPath, src);
      const osPath = absolutePosix.replace(/\//g, "\\");
      try {
        const forTauri = /^[a-zA-Z]:\\/.test(osPath) ? osPath : absolutePosix;
        img.setAttribute("src", convertFileSrc(forTauri));
      } catch {
        // keep original src
      }
    }
  }

  return root.innerHTML;
}

const SUPPORTED_EXTERNAL_PREVIEW_PROTOCOLS = new Set(["http:", "https:", "mailto:"]);

function tryHttpsSchemelessExternal(trimmed: string): URL | null {
  if (/^[./#?\\]/.test(trimmed) || /\s/.test(trimmed)) {
    return null;
  }
  try {
    const parsed = new URL(`https://${trimmed}`);
    const host = parsed.hostname;
    if (!(host.includes(".") || host === "localhost")) {
      return null;
    }
    return parsed;
  } catch {
    return null;
  }
}

export function getSupportedExternalPreviewUrl(href: string | null): string | null {
  if (!href) return null;
  const trimmed = href.trim();
  if (!trimmed) return null;

  const toParse = trimmed.startsWith("//") ? `https:${trimmed}` : trimmed;
  let parsed: URL;
  try {
    parsed = new URL(toParse);
  } catch {
    const fallback = tryHttpsSchemelessExternal(trimmed);
    if (!fallback) return null;
    parsed = fallback;
  }

  if (!SUPPORTED_EXTERNAL_PREVIEW_PROTOCOLS.has(parsed.protocol)) {
    return null;
  }
  return parsed.toString();
}
