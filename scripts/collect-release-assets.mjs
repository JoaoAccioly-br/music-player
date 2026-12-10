#!/usr/bin/env node

import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";

export const BUNDLE_SUBDIRS = ["appimage", "deb", "rpm", "msi", "nsis", "dmg"];
export const INSTALLER_EXTENSIONS = [
  ".appimage",
  ".deb",
  ".rpm",
  ".msi",
  ".exe",
  ".dmg",
];

const COMPOUND_EXTENSIONS = [".app.tar.gz", ".tar.gz"];
const VARIANT_PATTERN = /^[a-z0-9-]+$/i;

/**
 * Inserts `-${variant}` before the installer file extension, preserving compound
 * extensions (`.app.tar.gz`, `.tar.gz`) and original extension casing.
 *
 * @param {string} filename
 * @param {string} variant
 * @returns {string}
 */
export function addVariantSuffix(filename, variant) {
  if (typeof filename !== "string" || filename.trim().length === 0) {
    throw new Error("Filename must be a non-empty string");
  }

  if (typeof variant !== "string" || !VARIANT_PATTERN.test(variant)) {
    throw new Error(
      `Invalid variant "${variant}": must match /^[a-z0-9-]+$/i`
    );
  }

  const lower = filename.toLowerCase();
  for (const ext of COMPOUND_EXTENSIONS) {
    if (lower.endsWith(ext) && filename.length > ext.length) {
      const splitAt = filename.length - ext.length;
      return `${filename.slice(0, splitAt)}-${variant}${filename.slice(splitAt)}`;
    }
  }

  const dotIndex = filename.lastIndexOf(".");
  if (dotIndex > 0) {
    return `${filename.slice(0, dotIndex)}-${variant}${filename.slice(dotIndex)}`;
  }

  return `${filename}-${variant}`;
}

/**
 * Collects Tauri bundle installer artifacts from `bundleDir` and copies them into
 * `outputDir` with the variant suffix appended to each filename.
 *
 * @param {{ bundleDir: string, outputDir: string, variant: string }} options
 * @returns {Array<{ source: string, destination: string, filename: string }>}
 */
export function collectBundleAssets({ bundleDir, outputDir, variant }) {
  if (typeof bundleDir !== "string" || bundleDir.trim().length === 0) {
    throw new Error("bundleDir must be a non-empty string");
  }
  if (typeof outputDir !== "string" || outputDir.trim().length === 0) {
    throw new Error("outputDir must be a non-empty string");
  }
  if (typeof variant !== "string" || !VARIANT_PATTERN.test(variant)) {
    throw new Error(
      `Invalid variant "${variant}": must match /^[a-z0-9-]+$/i`
    );
  }

  const resolvedBundleDir = path.resolve(bundleDir);
  const resolvedOutputDir = path.resolve(outputDir);
  const discovered = [];

  for (const subdir of BUNDLE_SUBDIRS) {
    const subdirPath = path.join(resolvedBundleDir, subdir);
    if (!fs.existsSync(subdirPath)) {
      continue;
    }

    const stat = fs.statSync(subdirPath);
    if (!stat.isDirectory()) {
      continue;
    }

    const entries = fs
      .readdirSync(subdirPath, { withFileTypes: true })
      .sort((a, b) => a.name.localeCompare(b.name));

    for (const entry of entries) {
      if (!entry.isFile()) {
        continue;
      }

      const lowerName = entry.name.toLowerCase();
      const isInstaller = INSTALLER_EXTENSIONS.some((ext) =>
        lowerName.endsWith(ext)
      );
      if (!isInstaller) {
        continue;
      }

      const targetFilename = addVariantSuffix(entry.name, variant);
      discovered.push({
        source: path.join(subdirPath, entry.name),
        destination: path.join(resolvedOutputDir, targetFilename),
        filename: targetFilename,
      });
    }
  }

  if (discovered.length === 0) {
    throw new Error(
      `No installer assets found in ${resolvedBundleDir} (scanned: ${BUNDLE_SUBDIRS.join(", ")})`
    );
  }

  const seenNames = new Set();
  for (const item of discovered) {
    if (seenNames.has(item.filename)) {
      throw new Error(
        `Duplicate target asset filename detected: ${item.filename}`
      );
    }
    seenNames.add(item.filename);
  }

  fs.mkdirSync(resolvedOutputDir, { recursive: true });

  for (const item of discovered) {
    fs.copyFileSync(item.source, item.destination);
  }

  return discovered;
}

function parseCliArgs(argv) {
  let variant = "";
  let bundleDir = "src-tauri/target/release/bundle";
  let outputDir = "release-assets";

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--variant") {
      variant = argv[i + 1] ?? "";
      i += 1;
    } else if (arg.startsWith("--variant=")) {
      variant = arg.slice("--variant=".length);
    } else if (arg === "--bundle-dir") {
      bundleDir = argv[i + 1] ?? "";
      i += 1;
    } else if (arg.startsWith("--bundle-dir=")) {
      bundleDir = arg.slice("--bundle-dir=".length);
    } else if (arg === "--out-dir") {
      outputDir = argv[i + 1] ?? "";
      i += 1;
    } else if (arg.startsWith("--out-dir=")) {
      outputDir = arg.slice("--out-dir=".length);
    } else if (arg === "--help" || arg === "-h") {
      console.log(
        "Usage: node scripts/collect-release-assets.mjs --variant <lite|with-ytdlp> [--bundle-dir src-tauri/target/release/bundle] [--out-dir release-assets]"
      );
      process.exit(0);
    } else {
      throw new Error(`Unknown argument: ${arg}`);
    }
  }

  if (!variant) {
    throw new Error("Missing required argument: --variant <lite|with-ytdlp>");
  }

  return { variant, bundleDir, outputDir };
}

const isDirectExecution =
  Boolean(process.argv[1]) &&
  import.meta.url === pathToFileURL(path.resolve(process.argv[1])).href;

if (isDirectExecution) {
  try {
    const { variant, bundleDir, outputDir } = parseCliArgs(
      process.argv.slice(2)
    );
    const collected = collectBundleAssets({ bundleDir, outputDir, variant });
    for (const item of collected) {
      console.log(
        `[collect-release-assets] (${variant}) ${path.basename(item.source)} -> ${item.destination}`
      );
    }
    console.log(
      `[collect-release-assets] Collected ${collected.length} asset(s) for variant "${variant}"`
    );
  } catch (err) {
    console.error(`[collect-release-assets] ERROR: ${err.message}`);
    process.exit(1);
  }
}
