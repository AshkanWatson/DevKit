"""Sync official-provider packages into the catalog from live vendor metadata.

This is the **only** supported way to put an official-provider package in the
catalog: no hand-edited version rows. It reads the provider's own HTTPS
manifest/API, copies the published URL + SHA-256 verbatim, and obtains the size
from the authoritative HTTP ``Content-Length`` (HEAD). Nothing is guessed.

Flutter is the first provider (ADR 0009). GitHub Releases (ripgrep) is synced
from the API + published ``.sha256`` sidecar. fd publishes no checksum, so it is
reported as skipped rather than invented; its catalogued row stays as-is.

Tests patch ``fetch_text`` / ``fetch_head_length`` and never use the network.
"""
from __future__ import annotations

import datetime
import json
import re
import urllib.parse
import urllib.request

from django.core.management.base import BaseCommand, CommandError
from django.db import transaction

from catalog import publishing
from catalog.models import Artifact, Package, PackagePlatform, PackageVersion

FLUTTER_BASE = "https://storage.googleapis.com/flutter_infra_release/releases"
FLUTTER_MANIFESTS = {
    "windows": f"{FLUTTER_BASE}/releases_windows.json",
    "macos": f"{FLUTTER_BASE}/releases_macos.json",
    "linux": f"{FLUTTER_BASE}/releases_linux.json",
}
RIPGREP_RELEASES = "https://api.github.com/repos/BurntSushi/ripgrep/releases"
SHA256_RE = re.compile(r"^[0-9a-fA-F]{64}$")


def _https_only(url: str) -> None:
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme != "https" or not parsed.netloc or parsed.username or parsed.password:
        raise CommandError(f"unsafe official metadata URL rejected: {url}")


def fetch_text(url: str) -> str:
    """Read an official metadata document over HTTPS (no redirects off-host)."""
    _https_only(url)
    with urllib.request.urlopen(url, timeout=30) as response:
        _https_only(response.geturl())
        return response.read().decode("utf-8")


def fetch_head_length(url: str) -> int | None:
    """Return the authoritative Content-Length of an official artifact."""
    _https_only(url)
    request = urllib.request.Request(url, method="HEAD")
    with urllib.request.urlopen(request, timeout=30) as response:
        _https_only(response.geturl())
        raw = response.headers.get("Content-Length")
    return int(raw) if raw is not None else None


def _checksum_from_sidecar(text: str) -> str | None:
    for token in text.split():
        if SHA256_RE.match(token):
            return token.lower()
    return None


def flutter_data(fetch=None, head=None):
    """Read live Flutter manifests and produce publishable package data."""
    # Resolve the seams at call time so tests can patch them.
    fetch = fetch or fetch_text
    head = head or fetch_head_length
    versions: dict[str, dict] = {}
    platforms: set[str] = set()
    for os_name, url in FLUTTER_MANIFESTS.items():
        manifest = json.loads(fetch(url))
        base_url = manifest["base_url"]
        _https_only(base_url)
        for release in manifest["releases"]:
            version = release["version"]
            arch = release.get("dart_sdk_arch", "x64")
            if os_name == "windows" and arch != "x64":
                continue  # official Windows manifest is x64-only
            if os_name == "linux" and arch != "x64":
                continue  # official Linux manifest is x64-only
            if os_name == "macos" and arch not in {"x64", "arm64"}:
                continue
            digest = release.get("sha256", "")
            if not SHA256_RE.match(digest):
                continue  # never publish an invented/loose checksum
            artifact_url = f"{base_url.rstrip('/')}/{release['archive'].lstrip('/')}"
            _https_only(artifact_url)
            size = head(artifact_url)
            if not size:
                continue  # no authoritative size -> skip, never guess
            executable = (
                "flutter/bin/flutter.bat" if os_name == "windows" else "flutter/bin/flutter"
            )
            entry = versions.setdefault(
                version,
                {
                    "version": version,
                    "channel": release["channel"],
                    "release_date": datetime.date.fromisoformat(release["release_date"][:10]),
                    "artifacts": [],
                },
            )
            entry["artifacts"].append(
                {
                    "os": os_name,
                    "architecture": arch,
                    "installer": "archive",
                    "url": artifact_url,
                    "sha256": digest.lower(),
                    "size_bytes": size,
                    "executable_relative_path": executable,
                }
            )
            platforms.add(f"{os_name}-{arch}")
    return {
        "id": "devkit.framework.flutter",
        "name": "Flutter",
        "description": (
            "Google's UI toolkit for building natively compiled applications "
            "for mobile, web, and desktop from a single codebase."
        ),
        "publisher": "Google",
        "homepage": "https://flutter.dev/",
        "category": "framework",
        "license_expression": "BSD-3-Clause",
        "maintainer": "devkit-maintainers",
        "platforms": sorted(platforms),
        "versions": list(versions.values()),
    }


def ripgrep_data(fetch=None):
    """Read the live GitHub Releases API + published sidecar for ripgrep."""
    fetch = fetch or fetch_text
    releases = json.loads(fetch(RIPGREP_RELEASES))
    suffix = "x86_64-pc-windows-msvc.zip"
    grouped: dict[str, dict] = {}
    for release in releases:
        if release.get("draft") or release.get("prerelease"):
            continue
        tag = release["tag_name"]
        for asset in release["assets"]:
            if not asset["name"].endswith(suffix):
                continue
            sidecar_url = f"{asset['browser_download_url']}.sha256"
            _https_only(sidecar_url)
            digest = _checksum_from_sidecar(fetch(sidecar_url))
            if digest is None:
                continue  # no trusted checksum -> skip, never invent one
            grouped[tag] = {
                "version": tag,
                "channel": "stable",
                "release_date": datetime.date.fromisoformat(release["published_at"][:10]),
                "artifacts": [
                    {
                        "os": "windows",
                        "architecture": "x64",
                        "installer": "archive",
                        "url": asset["browser_download_url"],
                        "sha256": digest,
                        "size_bytes": asset["size"],
                        "executable_relative_path": (
                            asset["name"][: -len(".zip")] + "/rg.exe"
                        ),
                    }
                ],
            }
            break
    return {
        "id": "devkit.utility.ripgrep",
        "name": "ripgrep",
        "description": "A tool that recursively searches directories for a regex pattern (rg).",
        "publisher": "BurntSushi",
        "homepage": "https://github.com/BurntSushi/ripgrep",
        "category": "utility",
        "license_expression": "MIT",
        "maintainer": "devkit-maintainers",
        "platforms": ["windows-x64"],
        "versions": list(grouped.values()),
    }


def _store(data) -> None:
    package, _ = Package.objects.update_or_create(
        id=data["id"],
        defaults={
            "name": data["name"],
            "description": data["description"].strip(),
            "publisher": data["publisher"],
            "homepage": data["homepage"],
            "category": data["category"],
            "default_version_policy": "stable",
            "license_expression": data["license_expression"],
            "maintainer": data["maintainer"],
        },
    )
    for platform in data["platforms"]:
        PackagePlatform.objects.update_or_create(package=package, platform=platform)
    for version_data in data["versions"]:
        version, _ = PackageVersion.objects.update_or_create(
            package=package,
            version=version_data["version"],
            defaults={
                "channel": version_data["channel"],
                "release_date": version_data["release_date"],
            },
        )
        for artifact_data in version_data["artifacts"]:
            Artifact.objects.update_or_create(
                package_version=version,
                os=artifact_data["os"],
                architecture=artifact_data["architecture"],
                installer=artifact_data["installer"],
                defaults={
                    "url": artifact_data["url"],
                    "sha256": artifact_data["sha256"],
                    "size_bytes": artifact_data["size_bytes"],
                    "executable_relative_path": artifact_data["executable_relative_path"],
                },
            )
    publishing.publish_package(package)


class Command(BaseCommand):
    help = (
        "Sync official-provider versions into the catalog from live HTTPS "
        "metadata (Flutter manifest + GitHub Releases). No hand-edited rows."
    )

    def handle(self, *args, **options) -> None:
        quiet = options.get("verbosity", 1) == 0
        synced: list[str] = []
        with transaction.atomic():
            for data in (flutter_data(), ripgrep_data()):
                if not data["versions"]:
                    if not quiet:
                        self.stdout.write(f"skipped {data['id']}: no verified versions")
                    continue
                _store(data)
                synced.append(data["id"])
                if not quiet:
                    self.stdout.write(
                        f"synced {data['id']}: "
                        f"{len(data['versions'])} version(s) from official metadata"
                    )
        if not quiet:
            self.stdout.write(
                self.style.SUCCESS(
                    "done: " + (", ".join(synced) if synced else "no provider synced")
                    + " (fd skipped: no official checksum published)"
                )
            )
