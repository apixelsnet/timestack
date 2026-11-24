#!/usr/bin/env bash
# Writes the winget manifests for a release from its installer:
#   bash build/winget.sh <version> <TimeStack-<version>-setup.exe> <out folder>
# Submit them to microsoft/winget-pkgs (manifests/a/apixelsnet/TimeStack/<version>).
#
# Feature doc: docs/features/30-packaging-and-updates.md
set -euo pipefail
version=$1
setup=$2
out=$3/manifests/a/apixelsnet/TimeStack/$version
sha=$(sha256sum "$setup" | cut -d' ' -f1 | tr a-f A-F)
url="https://github.com/apixelsnet/timestack/releases/download/v$version/TimeStack-$version-setup.exe"
mkdir -p "$out"
cat > "$out/apixelsnet.TimeStack.yaml" <<EOF
PackageIdentifier: apixelsnet.TimeStack
PackageVersion: $version
DefaultLocale: en-US
ManifestType: version
ManifestVersion: 1.6.0
EOF
cat > "$out/apixelsnet.TimeStack.installer.yaml" <<EOF
PackageIdentifier: apixelsnet.TimeStack
PackageVersion: $version
InstallerType: nullsoft
Scope: user
InstallModes:
  - interactive
  - silent
UpgradeBehavior: install
Installers:
  - Architecture: x64
    InstallerUrl: $url
    InstallerSha256: $sha
ManifestType: installer
ManifestVersion: 1.6.0
EOF
cat > "$out/apixelsnet.TimeStack.locale.en-US.yaml" <<EOF
PackageIdentifier: apixelsnet.TimeStack
PackageVersion: $version
PackageLocale: en-US
Publisher: apixelsnet
PublisherUrl: https://github.com/apixelsnet
PackageName: TimeStack
PackageUrl: https://github.com/apixelsnet/timestack
License: Apache-2.0
LicenseUrl: https://github.com/apixelsnet/timestack/blob/main/LICENSE
ShortDescription: A Windows calendar with email, sorted into spaces.
Tags:
  - calendar
  - email
  - productivity
ReleaseNotesUrl: https://github.com/apixelsnet/timestack/blob/main/CHANGELOG.md
ManifestType: defaultLocale
ManifestVersion: 1.6.0
EOF
echo "$out"
