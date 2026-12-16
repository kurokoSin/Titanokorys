#!/usr/bin/env bash
# 公式の ONNX Runtime(GitHub の microsoft/onnxruntime のリリース)を取ってきて SHA-256 を確かめ、
# ライブラリと LICENSE・ThirdPartyNotices を置く。Windows 版は fetch_onnxruntime.ps1(同じ版・同じ考え方)。
# 使い方: app/scripts/fetch_onnxruntime.sh [保存先フォルダ]   (既定: app/src-tauri/resources/onnxruntime)
# 対応: Linux x64 のみ(macOS は、アプリがライブラリの名前を決める所の対応がまだ無い)。
set -euo pipefail

ORT_VERSION="1.32.0"
# 公式の tgz の SHA-256。空のままでは取らずに止まる(確かめずに入れないため)。
# メンテナが、リリースのページの値(または最初の CI で取ったファイルの sha256sum)をここに書く。
ORT_SHA256_LINUX_X64="bb169b7e374731730d2ae406fb39de7be4b315f413a9132efe896261c31bb503"

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="${1:-$ROOT/src-tauri/resources/onnxruntime}"

if [[ -z "$ORT_SHA256_LINUX_X64" ]]; then
  echo "error: ORT_SHA256_LINUX_X64 が空です。リリースの SHA-256 を書いてから実行してください(確かめずには入れません)" >&2
  exit 1
fi

asset="onnxruntime-linux-x64-${ORT_VERSION}.tgz"
url="https://github.com/microsoft/onnxruntime/releases/download/v${ORT_VERSION}/${asset}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

echo "get   $asset"
curl -fL --retry 3 --output "$work/$asset" "$url"
if ! echo "${ORT_SHA256_LINUX_X64}  $work/$asset" | sha256sum --check --status; then
  echo "error: $asset の SHA-256 が合いません" >&2
  exit 1
fi

# SHA-256 が合ってから展開する
tar -xzf "$work/$asset" -C "$work"
src="$work/onnxruntime-linux-x64-${ORT_VERSION}"
mkdir -p "$DEST"
# アプリはライブラリを libonnxruntime.so という名前で読む(ocr_paths)。実体の版付きファイルを、その名前で置く
install -m 0644 "$src/lib/libonnxruntime.so.${ORT_VERSION}" "$DEST/libonnxruntime.so"
install -m 0644 "$src/LICENSE" "$DEST/LICENSE"
install -m 0644 "$src/ThirdPartyNotices.txt" "$DEST/ThirdPartyNotices.txt"
echo "ok    $DEST/libonnxruntime.so (ONNX Runtime $ORT_VERSION)"
