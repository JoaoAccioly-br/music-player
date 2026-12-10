import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { describe, it } from "node:test";

import {
  YT_DLP_RELEASE_BASE_URL,
  downloadYtDlp,
  fetchWithTrustedRedirects,
  getAssetInfoForPlatform,
  isTrustedDownloadUrl,
  parseSha256Sums,
} from "./download-yt-dlp.mjs";
import {
  addVariantSuffix,
  collectBundleAssets,
} from "./collect-release-assets.mjs";

describe("download-yt-dlp: getAssetInfoForPlatform", () => {
  it("resolves linux x64", () => {
    const info = getAssetInfoForPlatform("linux", "x64");
    assert.deepEqual(info, {
      assetName: "yt-dlp_linux",
      binaryName: "yt-dlp",
      downloadUrl: `${YT_DLP_RELEASE_BASE_URL}yt-dlp_linux`,
      sumsUrl: `${YT_DLP_RELEASE_BASE_URL}SHA2-256SUMS`,
    });
  });

  it("resolves linux arm64", () => {
    const info = getAssetInfoForPlatform("linux", "arm64");
    assert.deepEqual(info, {
      assetName: "yt-dlp_linux_aarch64",
      binaryName: "yt-dlp",
      downloadUrl: `${YT_DLP_RELEASE_BASE_URL}yt-dlp_linux_aarch64`,
      sumsUrl: `${YT_DLP_RELEASE_BASE_URL}SHA2-256SUMS`,
    });
  });

  it("resolves win32 x64", () => {
    const info = getAssetInfoForPlatform("win32", "x64");
    assert.deepEqual(info, {
      assetName: "yt-dlp.exe",
      binaryName: "yt-dlp.exe",
      downloadUrl: `${YT_DLP_RELEASE_BASE_URL}yt-dlp.exe`,
      sumsUrl: `${YT_DLP_RELEASE_BASE_URL}SHA2-256SUMS`,
    });
  });

  it("resolves darwin arm64", () => {
    const info = getAssetInfoForPlatform("darwin", "arm64");
    assert.deepEqual(info, {
      assetName: "yt-dlp_macos",
      binaryName: "yt-dlp",
      downloadUrl: `${YT_DLP_RELEASE_BASE_URL}yt-dlp_macos`,
      sumsUrl: `${YT_DLP_RELEASE_BASE_URL}SHA2-256SUMS`,
    });
  });

  it("throws on unsupported platforms", () => {
    assert.throws(
      () => getAssetInfoForPlatform("freebsd", "x64"),
      /Unsupported platform/
    );
    assert.throws(
      () => getAssetInfoForPlatform("aix", "ppc64"),
      /Unsupported platform/
    );
  });
});

describe("download-yt-dlp: parseSha256Sums", () => {
  const hashA =
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
  const hashB =
    "ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789";
  const hashC =
    "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

  const sampleSums = [
    "# Official yt-dlp SHA2-256SUMS",
    "",
    `${hashA}  yt-dlp.exe`,
    `${hashB}  *yt-dlp_linux`,
    `${hashC}  ./yt-dlp_macos`,
    `${hashA}  *./yt-dlp_linux_aarch64`,
    "deadbeef  yt-dlp_short_hash",
    "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz  yt-dlp_bad_chars",
    `${hashA}0  yt-dlp_too_long`,
  ].join("\r\n");

  it("parses standard entries, * binary markers, ./ prefixes, and normalizes to lowercase", () => {
    assert.equal(parseSha256Sums(sampleSums, "yt-dlp.exe"), hashA);
    assert.equal(
      parseSha256Sums(sampleSums, "yt-dlp_linux"),
      hashB.toLowerCase()
    );
    assert.equal(parseSha256Sums(sampleSums, "yt-dlp_macos"), hashC);
    assert.equal(parseSha256Sums(sampleSums, "yt-dlp_linux_aarch64"), hashA);
  });

  it("returns null for missing entries or invalid hashes", () => {
    assert.equal(parseSha256Sums(sampleSums, "nonexistent"), null);
    assert.equal(parseSha256Sums(sampleSums, "yt-dlp_short_hash"), null);
    assert.equal(parseSha256Sums(sampleSums, "yt-dlp_bad_chars"), null);
    assert.equal(parseSha256Sums(sampleSums, "yt-dlp_too_long"), null);
    assert.equal(parseSha256Sums("", "yt-dlp_linux"), null);
    assert.equal(parseSha256Sums(sampleSums, ""), null);
  });
});

describe("download-yt-dlp: isTrustedDownloadUrl", () => {
  it("accepts official HTTPS GitHub release hosts", () => {
    assert.equal(
      isTrustedDownloadUrl(
        "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux"
      ),
      true
    );
    assert.equal(
      isTrustedDownloadUrl("https://api.github.com/repos/yt-dlp/yt-dlp"),
      true
    );
    assert.equal(
      isTrustedDownloadUrl(
        "https://objects.githubusercontent.com/github-production-release-asset-2e65be/file"
      ),
      true
    );
    assert.equal(
      isTrustedDownloadUrl(
        "https://release-assets.githubusercontent.com/github-production-release-asset/file"
      ),
      true
    );
    assert.equal(
      isTrustedDownloadUrl(
        "https://github-releases.githubusercontent.com/12345/yt-dlp"
      ),
      true
    );
  });

  it("rejects HTTP, lookalike domains, unauthorized hosts, ports, credentials, and invalid URLs", () => {
    const rejected = [
      "http://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux",
      "https://github.com.evil.com/yt-dlp_linux",
      "https://evil-github.com/yt-dlp_linux",
      "https://notgithub.com/yt-dlp_linux",
      "https://raw.githubusercontent.com/yt-dlp/yt-dlp/master/yt-dlp",
      "https://evil.example.com/yt-dlp_linux",
      "https://user:pass@github.com/yt-dlp/yt-dlp",
      "https://github.com:8443/yt-dlp/yt-dlp",
      "file:///etc/passwd",
      "not a url",
      "",
    ];

    for (const url of rejected) {
      assert.equal(
        isTrustedDownloadUrl(url),
        false,
        `Expected URL to be rejected: ${url}`
      );
    }
  });
});

describe("download-yt-dlp: fetchWithTrustedRedirects & downloadYtDlp", () => {
  it("follows trusted redirects and rejects redirects to untrusted hosts", async () => {
    const payload = Buffer.from("verified-release-payload");
    const trustedFetch = async (url) => {
      if (url.startsWith("https://github.com/")) {
        return new Response(null, {
          status: 302,
          headers: {
            location: "https://objects.githubusercontent.com/asset/yt-dlp",
          },
        });
      }
      return new Response(payload, { status: 200 });
    };

    const result = await fetchWithTrustedRedirects(
      "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux",
      { fetchImpl: trustedFetch, maxBytes: 1024 }
    );
    assert.deepEqual(result, payload);

    const evilRedirectFetch = async () =>
      new Response(null, {
        status: 302,
        headers: { location: "https://github.com.evil.com/malware" },
      });

    await assert.rejects(
      () =>
        fetchWithTrustedRedirects(
          "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux",
          { fetchImpl: evilRedirectFetch }
        ),
      /untrusted URL/i
    );
  });

  it("enforces maxBytes limit and verifies SHA-256 atomically", async () => {
    const fakeBinary = Buffer.from("fake-yt-dlp-elf-binary-contents");
    const fakeHash = crypto
      .createHash("sha256")
      .update(fakeBinary)
      .digest("hex");
    const sumsBody = `${fakeHash}  yt-dlp_linux\n`;

    const mockFetch = async (url) => {
      if (url.endsWith("SHA2-256SUMS")) {
        return new Response(sumsBody, { status: 200 });
      }
      return new Response(fakeBinary, {
        status: 200,
        headers: { "content-length": String(fakeBinary.length) },
      });
    };

    await assert.rejects(
      () =>
        fetchWithTrustedRedirects(
          "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp_linux",
          { fetchImpl: mockFetch, maxBytes: 8 }
        ),
      /exceeds limit/i
    );

    const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "yt-dlp-dl-test-"));
    try {
      const res = await downloadYtDlp({
        outDir: tmpDir,
        platform: "linux",
        arch: "x64",
        minBytes: 10,
        fetchImpl: mockFetch,
      });

      assert.equal(res.binaryName, "yt-dlp");
      assert.equal(res.sha256, fakeHash);
      assert.equal(fs.existsSync(res.destPath), true);
      assert.equal(fs.existsSync(`${res.destPath}.part`), false);
      assert.deepEqual(fs.readFileSync(res.destPath), fakeBinary);

      if (process.platform !== "win32") {
        const mode = fs.statSync(res.destPath).mode & 0o777;
        assert.equal(mode, 0o755);
      }

      // Regression: corrupted payload fails SHA-256 verification and leaves no binary
      const corruptDir = path.join(tmpDir, "corrupt");
      const badFetch = async (url) => {
        if (url.endsWith("SHA2-256SUMS")) {
          return new Response(sumsBody, { status: 200 });
        }
        return new Response(Buffer.from("tampered-binary-bytes-here"), {
          status: 200,
        });
      };

      await assert.rejects(
        () =>
          downloadYtDlp({
            outDir: corruptDir,
            platform: "linux",
            arch: "x64",
            minBytes: 10,
            fetchImpl: badFetch,
          }),
        /SHA-256 mismatch/
      );
      assert.equal(fs.existsSync(path.join(corruptDir, "yt-dlp")), false);
    } finally {
      fs.rmSync(tmpDir, { recursive: true, force: true });
    }
  });
});

describe("collect-release-assets: addVariantSuffix", () => {
  it("inserts variant suffix before standard and compound extensions", () => {
    assert.equal(
      addVariantSuffix(
        "YouTube Music (Low-RAM)_0.1.2_amd64.AppImage",
        "with-ytdlp"
      ),
      "YouTube Music (Low-RAM)_0.1.2_amd64-with-ytdlp.AppImage"
    );
    assert.equal(
      addVariantSuffix("YouTube Music (Low-RAM)_0.1.2_x64-setup.exe", "lite"),
      "YouTube Music (Low-RAM)_0.1.2_x64-setup-lite.exe"
    );
    assert.equal(
      addVariantSuffix("app_0.1.2_aarch64.dmg", "with-ytdlp"),
      "app_0.1.2_aarch64-with-ytdlp.dmg"
    );
    assert.equal(
      addVariantSuffix("youtube-music_0.1.2_amd64.deb", "lite"),
      "youtube-music_0.1.2_amd64-lite.deb"
    );
    assert.equal(
      addVariantSuffix("youtube-music-0.1.2-1.x86_64.rpm", "with-ytdlp"),
      "youtube-music-0.1.2-1.x86_64-with-ytdlp.rpm"
    );
    assert.equal(
      addVariantSuffix("YouTube Music (Low-RAM)_0.1.2_x64_en-US.msi", "lite"),
      "YouTube Music (Low-RAM)_0.1.2_x64_en-US-lite.msi"
    );
    assert.equal(
      addVariantSuffix("app_0.1.2_amd64.tar.gz", "lite"),
      "app_0.1.2_amd64-lite.tar.gz"
    );
    assert.equal(
      addVariantSuffix("YouTube Music (Low-RAM).app.tar.gz", "with-ytdlp"),
      "YouTube Music (Low-RAM)-with-ytdlp.app.tar.gz"
    );
  });

  it("rejects invalid variant names and empty filenames", () => {
    for (const badVariant of ["", "with_ytdlp", "../evil", "lite v2", "a/b"]) {
      assert.throws(
        () => addVariantSuffix("app.AppImage", badVariant),
        /Invalid variant/
      );
    }

    assert.throws(() => addVariantSuffix("", "lite"), /non-empty string/);
  });
});

describe("collect-release-assets: collectBundleAssets", () => {
  it("collects lite and with-ytdlp installers into the same dir without collisions and ignores non-installers", () => {
    const tmpRoot = fs.mkdtempSync(path.join(os.tmpdir(), "collect-assets-"));
    try {
      const bundleDir = path.join(tmpRoot, "bundle");
      const outDir = path.join(tmpRoot, "release-assets");

      // Create realistic bundle subdirs + helper/non-installer files
      fs.mkdirSync(path.join(bundleDir, "appimage", "AppDir"), {
        recursive: true,
      });
      fs.mkdirSync(path.join(bundleDir, "deb"), { recursive: true });
      fs.mkdirSync(path.join(bundleDir, "rpm"), { recursive: true });
      fs.mkdirSync(path.join(bundleDir, "msi"), { recursive: true });
      fs.mkdirSync(path.join(bundleDir, "nsis"), { recursive: true });
      fs.mkdirSync(path.join(bundleDir, "dmg"), { recursive: true });
      fs.mkdirSync(path.join(bundleDir, "macos"), { recursive: true });

      fs.writeFileSync(
        path.join(
          bundleDir,
          "appimage",
          "YouTube Music (Low-RAM)_0.1.2_amd64.AppImage"
        ),
        "lite-appimage"
      );
      fs.writeFileSync(
        path.join(bundleDir, "appimage", "build_appimage.sh"),
        "#!/bin/sh"
      );
      fs.writeFileSync(
        path.join(bundleDir, "deb", "YouTube Music (Low-RAM)_0.1.2_amd64.deb"),
        "lite-deb"
      );
      fs.writeFileSync(
        path.join(bundleDir, "deb", "manifest.json"),
        "{}"
      );
      fs.writeFileSync(
        path.join(bundleDir, "rpm", "YouTube Music (Low-RAM)-0.1.2-1.x86_64.rpm"),
        "lite-rpm"
      );
      fs.writeFileSync(
        path.join(bundleDir, "msi", "YouTube Music (Low-RAM)_0.1.2_x64_en-US.msi"),
        "lite-msi"
      );
      fs.writeFileSync(
        path.join(bundleDir, "nsis", "YouTube Music (Low-RAM)_0.1.2_x64-setup.exe"),
        "lite-exe"
      );
      fs.writeFileSync(
        path.join(bundleDir, "nsis", "installer.nsi"),
        "; nsis script"
      );
      fs.writeFileSync(
        path.join(bundleDir, "dmg", "YouTube Music (Low-RAM)_0.1.2_aarch64.dmg"),
        "lite-dmg"
      );
      fs.writeFileSync(
        path.join(bundleDir, "dmg", "bundle_dmg.sh"),
        "#!/bin/sh"
      );
      fs.writeFileSync(
        path.join(bundleDir, "macos", "ignored.txt"),
        "ignored"
      );

      const liteResults = collectBundleAssets({
        bundleDir,
        outputDir: outDir,
        variant: "lite",
      });
      assert.equal(liteResults.length, 6);

      // Overwrite bundle files to simulate the second build pass (`with-ytdlp`)
      fs.writeFileSync(
        path.join(
          bundleDir,
          "appimage",
          "YouTube Music (Low-RAM)_0.1.2_amd64.AppImage"
        ),
        "bundled-appimage"
      );
      fs.writeFileSync(
        path.join(bundleDir, "deb", "YouTube Music (Low-RAM)_0.1.2_amd64.deb"),
        "bundled-deb"
      );
      fs.writeFileSync(
        path.join(bundleDir, "rpm", "YouTube Music (Low-RAM)-0.1.2-1.x86_64.rpm"),
        "bundled-rpm"
      );
      fs.writeFileSync(
        path.join(bundleDir, "msi", "YouTube Music (Low-RAM)_0.1.2_x64_en-US.msi"),
        "bundled-msi"
      );
      fs.writeFileSync(
        path.join(bundleDir, "nsis", "YouTube Music (Low-RAM)_0.1.2_x64-setup.exe"),
        "bundled-exe"
      );
      fs.writeFileSync(
        path.join(bundleDir, "dmg", "YouTube Music (Low-RAM)_0.1.2_aarch64.dmg"),
        "bundled-dmg"
      );

      const bundledResults = collectBundleAssets({
        bundleDir,
        outputDir: outDir,
        variant: "with-ytdlp",
      });
      assert.equal(bundledResults.length, 6);

      const allOutputFiles = fs.readdirSync(outDir).sort();
      assert.equal(allOutputFiles.length, 12);
      assert.ok(
        allOutputFiles.includes(
          "YouTube Music (Low-RAM)_0.1.2_amd64-lite.AppImage"
        )
      );
      assert.ok(
        allOutputFiles.includes(
          "YouTube Music (Low-RAM)_0.1.2_amd64-with-ytdlp.AppImage"
        )
      );
      assert.ok(
        allOutputFiles.includes(
          "YouTube Music (Low-RAM)_0.1.2_x64-setup-lite.exe"
        )
      );
      assert.ok(
        allOutputFiles.includes(
          "YouTube Music (Low-RAM)_0.1.2_x64-setup-with-ytdlp.exe"
        )
      );

      // Verify zero collision overwrote lite assets
      assert.equal(
        fs.readFileSync(
          path.join(
            outDir,
            "YouTube Music (Low-RAM)_0.1.2_amd64-lite.AppImage"
          ),
          "utf8"
        ),
        "lite-appimage"
      );
      assert.equal(
        fs.readFileSync(
          path.join(
            outDir,
            "YouTube Music (Low-RAM)_0.1.2_amd64-with-ytdlp.AppImage"
          ),
          "utf8"
        ),
        "bundled-appimage"
      );
    } finally {
      fs.rmSync(tmpRoot, { recursive: true, force: true });
    }
  });

  it("throws when bundle directory has no installer files", () => {
    const tmpRoot = fs.mkdtempSync(path.join(os.tmpdir(), "collect-empty-"));
    try {
      const emptyBundle = path.join(tmpRoot, "bundle");
      fs.mkdirSync(path.join(emptyBundle, "deb"), { recursive: true });
      fs.writeFileSync(path.join(emptyBundle, "deb", "notes.txt"), "not a deb");

      assert.throws(
        () =>
          collectBundleAssets({
            bundleDir: emptyBundle,
            outputDir: path.join(tmpRoot, "out"),
            variant: "lite",
          }),
        /No installer assets found/
      );
    } finally {
      fs.rmSync(tmpRoot, { recursive: true, force: true });
    }
  });
});
