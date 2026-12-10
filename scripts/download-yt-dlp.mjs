#!/usr/bin/env node

import crypto from "node:crypto";
import fs from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

export const YT_DLP_RELEASE_BASE_URL =
  "https://github.com/yt-dlp/yt-dlp/releases/latest/download/";

const TRUSTED_EXACT_HOSTS = new Set([
  "github.com",
  "objects.githubusercontent.com",
  "release-assets.githubusercontent.com",
  "github-releases.githubusercontent.com",
]);

const REDIRECT_STATUSES = new Set([301, 302, 303, 307, 308]);
const MIN_BINARY_BYTES = 1_000_000;
const MAX_SUMS_BYTES = 1024 * 1024;
const MAX_BINARY_BYTES = 100 * 1024 * 1024;

/**
 * Resolves the official yt-dlp release asset metadata for a target platform and architecture.
 *
 * @param {string} [platform=process.platform]
 * @param {string} [arch=process.arch]
 * @returns {{ assetName: string, binaryName: string, downloadUrl: string, sumsUrl: string }}
 */
export function getAssetInfoForPlatform(
  platform = process.platform,
  arch = process.arch
) {
  let assetName;
  let binaryName;

  if (platform === "win32") {
    assetName = "yt-dlp.exe";
    binaryName = "yt-dlp.exe";
  } else if (platform === "darwin") {
    assetName = "yt-dlp_macos";
    binaryName = "yt-dlp";
  } else if (platform === "linux") {
    assetName = arch === "arm64" ? "yt-dlp_linux_aarch64" : "yt-dlp_linux";
    binaryName = "yt-dlp";
  } else {
    throw new Error(
      `Unsupported platform for yt-dlp bundle: ${platform} (${arch})`
    );
  }

  return {
    assetName,
    binaryName,
    downloadUrl: `${YT_DLP_RELEASE_BASE_URL}${assetName}`,
    sumsUrl: `${YT_DLP_RELEASE_BASE_URL}SHA2-256SUMS`,
  };
}

/**
 * Parses an official SHA2-256SUMS manifest and returns the lowercase 64-char hex digest
 * for `assetName`, or `null` if not found or invalid.
 *
 * @param {string} sumsText
 * @param {string} assetName
 * @returns {string | null}
 */
export function parseSha256Sums(sumsText, assetName) {
  if (
    typeof sumsText !== "string" ||
    typeof assetName !== "string" ||
    assetName.trim().length === 0
  ) {
    return null;
  }

  for (const line of sumsText.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("#")) {
      continue;
    }

    const match = trimmed.match(/^([0-9a-fA-F]{64})\s+(.+)$/);
    if (!match) {
      continue;
    }

    const [, hexDigest, rawFile] = match;
    const normalizedFile = rawFile.replace(/^\*/, "").replace(/^\.\//, "");
    if (normalizedFile === assetName) {
      return hexDigest.toLowerCase();
    }
  }

  return null;
}

/**
 * Validates that a download or redirect URL uses HTTPS and points exclusively to
 * official GitHub / GitHub release asset hosts.
 *
 * @param {string} urlStr
 * @returns {boolean}
 */
export function isTrustedDownloadUrl(urlStr) {
  if (typeof urlStr !== "string" || urlStr.length === 0) {
    return false;
  }

  let parsed;
  try {
    parsed = new URL(urlStr);
  } catch {
    return false;
  }

  if (parsed.protocol !== "https:") {
    return false;
  }

  if (parsed.username || parsed.password || parsed.port !== "") {
    return false;
  }

  const host = parsed.hostname.toLowerCase();
  if (TRUSTED_EXACT_HOSTS.has(host)) {
    return true;
  }

  return host.endsWith(".github.com") && host.length > ".github.com".length;
}

/**
 * Downloads a resource while manually following redirects, validating every hop with
 * `isTrustedDownloadUrl`, and enforcing a strict maximum byte limit.
 *
 * @param {string} urlStr
 * @param {{ maxRedirects?: number, maxBytes?: number, timeoutMs?: number, fetchImpl?: typeof fetch }} [options]
 * @returns {Promise<Buffer>}
 */
export async function fetchWithTrustedRedirects(
  urlStr,
  {
    maxRedirects = 10,
    maxBytes = MAX_BINARY_BYTES,
    timeoutMs = 120_000,
    fetchImpl = globalThis.fetch,
  } = {}
) {
  if (typeof fetchImpl !== "function") {
    throw new Error("Global fetch API is unavailable in this Node runtime");
  }

  let currentUrl = urlStr;
  let redirects = 0;

  while (true) {
    if (!isTrustedDownloadUrl(currentUrl)) {
      throw new Error(`Refusing to fetch untrusted URL: ${currentUrl}`);
    }

    const response = await fetchImpl(currentUrl, {
      method: "GET",
      redirect: "manual",
      signal: AbortSignal.timeout(timeoutMs),
      headers: {
        "User-Agent": "youtube-music-rust-release-builder/1.0",
      },
    });

    if (REDIRECT_STATUSES.has(response.status)) {
      await response.body?.cancel?.().catch(() => {});
      const location = response.headers.get("location");
      if (!location) {
        throw new Error(
          `Redirect response (${response.status}) missing Location header from ${currentUrl}`
        );
      }

      redirects += 1;
      if (redirects > maxRedirects) {
        throw new Error(
          `Too many redirects (exceeded ${maxRedirects}) while downloading ${urlStr}`
        );
      }

      let nextUrl;
      try {
        nextUrl = new URL(location, currentUrl).toString();
      } catch {
        throw new Error(`Invalid redirect Location header: ${location}`);
      }

      currentUrl = nextUrl;
      continue;
    }

    if (!response.ok) {
      await response.body?.cancel?.().catch(() => {});
      throw new Error(
        `Failed to download ${currentUrl}: HTTP ${response.status}`
      );
    }

    const contentLengthHeader = response.headers.get("content-length");
    if (contentLengthHeader !== null) {
      const declaredLength = Number(contentLengthHeader);
      if (Number.isFinite(declaredLength) && declaredLength > maxBytes) {
        await response.body?.cancel?.().catch(() => {});
        throw new Error(
          `Response size (${declaredLength} bytes) exceeds limit of ${maxBytes} bytes`
        );
      }
    }

    if (response.body && typeof response.body.getReader === "function") {
      const reader = response.body.getReader();
      const chunks = [];
      let totalBytes = 0;

      try {
        while (true) {
          const { done, value } = await reader.read();
          if (done) {
            break;
          }
          const chunk = Buffer.from(
            value.buffer,
            value.byteOffset,
            value.byteLength
          );
          totalBytes += chunk.length;
          if (totalBytes > maxBytes) {
            await reader.cancel().catch(() => {});
            throw new Error(
              `Downloaded payload exceeded limit of ${maxBytes} bytes`
            );
          }
          chunks.push(chunk);
        }
      } finally {
        reader.releaseLock();
      }

      return Buffer.concat(chunks, totalBytes);
    }

    const buffer = Buffer.from(await response.arrayBuffer());
    if (buffer.length > maxBytes) {
      throw new Error(
        `Downloaded payload (${buffer.length} bytes) exceeded limit of ${maxBytes} bytes`
      );
    }
    return buffer;
  }
}

/**
 * Downloads, SHA-256 verifies, and atomically writes the official yt-dlp binary
 * for the target platform into `outDir`.
 *
 * @param {{
 *   outDir?: string,
 *   platform?: string,
 *   arch?: string,
 *   minBytes?: number,
 *   fetchImpl?: typeof fetch,
 * }} [options]
 */
export async function downloadYtDlp({
  outDir = "src-tauri/resources/bin",
  platform = process.platform,
  arch = process.arch,
  minBytes = MIN_BINARY_BYTES,
  fetchImpl = globalThis.fetch,
} = {}) {
  const { assetName, binaryName, downloadUrl, sumsUrl } =
    getAssetInfoForPlatform(platform, arch);

  const sumsBuffer = await fetchWithTrustedRedirects(sumsUrl, {
    maxBytes: MAX_SUMS_BYTES,
    timeoutMs: 60_000,
    fetchImpl,
  });

  const expectedSha256 = parseSha256Sums(
    sumsBuffer.toString("utf8"),
    assetName
  );
  if (!expectedSha256) {
    throw new Error(
      `SHA2-256SUMS does not contain a valid SHA-256 entry for ${assetName}`
    );
  }

  const binaryBuffer = await fetchWithTrustedRedirects(downloadUrl, {
    maxBytes: MAX_BINARY_BYTES,
    timeoutMs: 180_000,
    fetchImpl,
  });

  if (binaryBuffer.length <= minBytes) {
    throw new Error(
      `Downloaded ${assetName} is unexpectedly small (${binaryBuffer.length} bytes; minimum > ${minBytes})`
    );
  }

  const actualSha256 = crypto
    .createHash("sha256")
    .update(binaryBuffer)
    .digest("hex");

  const expectedBuf = Buffer.from(expectedSha256, "hex");
  const actualBuf = Buffer.from(actualSha256, "hex");
  if (
    expectedBuf.length !== actualBuf.length ||
    !crypto.timingSafeEqual(expectedBuf, actualBuf)
  ) {
    throw new Error(
      `SHA-256 mismatch for ${assetName}: expected ${expectedSha256}, got ${actualSha256}`
    );
  }

  const resolvedOutDir = path.resolve(outDir);
  await fs.mkdir(resolvedOutDir, { recursive: true });

  const destPath = path.join(resolvedOutDir, binaryName);
  const partPath = `${destPath}.part`;

  try {
    await fs.writeFile(partPath, binaryBuffer);
    if (process.platform !== "win32") {
      await fs.chmod(partPath, 0o755);
    }
    await fs.rename(partPath, destPath);
  } catch (err) {
    await fs.rm(partPath, { force: true }).catch(() => {});
    throw err;
  }

  return {
    destPath,
    assetName,
    binaryName,
    sizeBytes: binaryBuffer.length,
    sha256: actualSha256,
  };
}

function parseCliArgs(argv) {
  let outDir = "src-tauri/resources/bin";

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--out-dir") {
      const next = argv[i + 1];
      if (!next) {
        throw new Error("Missing value for --out-dir");
      }
      outDir = next;
      i += 1;
    } else if (arg.startsWith("--out-dir=")) {
      outDir = arg.slice("--out-dir=".length);
      if (!outDir) {
        throw new Error("Missing value for --out-dir");
      }
    } else if (arg === "--help" || arg === "-h") {
      console.log(
        "Usage: node scripts/download-yt-dlp.mjs [--out-dir src-tauri/resources/bin]"
      );
      process.exit(0);
    } else {
      throw new Error(`Unknown argument: ${arg}`);
    }
  }

  return { outDir };
}

const isDirectExecution =
  Boolean(process.argv[1]) &&
  import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;

if (isDirectExecution) {
  try {
    const { outDir } = parseCliArgs(process.argv.slice(2));
    const result = await downloadYtDlp({ outDir });
    const sizeMb = (result.sizeBytes / (1024 * 1024)).toFixed(2);
    console.log(
      `[download-yt-dlp] Verified ${result.assetName} -> ${result.destPath} (${sizeMb} MB, ${result.sizeBytes} bytes, sha256:${result.sha256.slice(0, 16)}...)`
    );
  } catch (err) {
    console.error(`[download-yt-dlp] ERROR: ${err.message}`);
    process.exit(1);
  }
}
