#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
[[ $(uname -sm) == 'Linux x86_64' ]]
version=$(python3 -c 'import json; print(json.load(open("nsh.json"))["version"])')
name=RimCong-$version-linux-x86_64
out=$PWD/dist
mkdir -p "$out" target
stage=$(mktemp -d "$PWD/target/packaging.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
bundle=$stage/$name
mkdir -p "$bundle/docs/licenses"
export CARGO_TARGET_DIR="$PWD/target"
cargo build --locked --release -p rimcong-desktop --features gui -p rimcong-cli
[[ $(target/release/rimcong --version) == "rimcong $version" ]]
install -m755 target/release/{rimcong,rimcong-desktop} "$bundle/"
cp packaging/linux/*.{desktop,svg} "$bundle/"
desktop-file-validate "$bundle"/*.desktop
cp README.md THIRD_PARTY_NOTICES.md LICENSE "$bundle/docs/"
cp docs/licenses/*.txt "$bundle/docs/licenses/"
python3 packaging/linux/notices.py "$bundle/docs/licenses"
tar -C "$stage" -czf "$out/$name.tar.gz" "$name"
rpmbuild -bb --define "_topdir $stage/rpm" --define "app_version $version" \
  --define "bundle $bundle" packaging/linux/rimcong.spec
rpmfile=$(find "$stage/rpm/RPMS" -type f -name 'rimcong-*.rpm' -print -quit)
if [[ -n ${RIMCONG_SIGN_KEY:-} ]]; then
  rpmsign --define "_openpgp_sign_id $RIMCONG_SIGN_KEY" --addsign "$rpmfile"
fi
cp "$rpmfile" "$out/"
(cd "$out" && sha256sum "$name.tar.gz" "$(basename "$rpmfile")" > SHA256SUMS)
