#!/usr/bin/env bash
# OCR のモデルを取ってきて SHA-256 を確かめる(rapidocr-core 0.3.1 の ppocrv6-small と同じもの)。
# 既に置いてあって SHA-256 が合うファイルは取り直さない。
# 使い方: app/scripts/fetch_ocr_models.sh [保存先フォルダ]   (既定: app/models。配布版は app/src-tauri/resources/models)
# 保存先には、モデルのライセンス(Apache-2.0)の文を LICENSE として置く。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="${1:-$ROOT/models}"
mkdir -p "$DEST"
install -m 0644 "$ROOT/licenses/PaddleOCR-models.txt" "$DEST/LICENSE"

# 出典: rapidocr-core-0.3.1/src/model.rs(PPOCRV6_SMALL と PPOCRV4_CLS_PARAMS、PPOCRV6_DICT)
MODELS=(
  "PP-OCRv6_det_small.onnx|https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.9.0/onnx/PP-OCRv6/det/PP-OCRv6_det_small.onnx|090f04abcd9d9a7498bc4ebf677e4cb9bdce1fe4197ddb7e529f1ef44e1ff94f"
  "PP-OCRv6_rec_small.onnx|https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.9.0/onnx/PP-OCRv6/rec/PP-OCRv6_rec_small.onnx|6f327246b50388f3c176ae304bd95767ea6dc0c9ae92153ef8cbe210b3c14884"
  "ch_ppocr_mobile_v2.0_cls_mobile.onnx|https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/v3.9.0/onnx/PP-OCRv4/cls/ch_ppocr_mobile_v2.0_cls_mobile.onnx|e47acedf663230f8863ff1ab0e64dd2d82b838fceb5957146dab185a89d6215c"
  "ppocrv6_dict.txt|https://www.modelscope.cn/models/RapidAI/RapidOCR/resolve/master/paddle/PP-OCRv6/rec/PP-OCRv6_rec_small/ppocrv6_dict.txt|b5f2bfe2bdd9448429e3e82b51c789775d9b42f2403d082b00662eb77e401c5d"
)

sha_ok() {
  local file="$1" want="$2" got
  got="$(sha256sum "$file" | cut -d' ' -f1)"
  [[ "$got" == "$want" ]]
}

status=0
for entry in "${MODELS[@]}"; do
  IFS='|' read -r name url want <<<"$entry"
  path="$DEST/$name"
  if [[ -f "$path" ]] && sha_ok "$path" "$want"; then
    echo "skip  $name(取得済み・SHA-256 一致)"
    continue
  fi
  tmp="$(mktemp "$DEST/.$name.XXXXXX")"
  echo "get   $name"
  if curl -fL --retry 3 --output "$tmp" "$url" && sha_ok "$tmp" "$want"; then
    mv -f "$tmp" "$path"
    echo "ok    $name"
  else
    rm -f "$tmp"
    echo "error $name の取得、または SHA-256 の確認に失敗しました" >&2
    status=1
  fi
done
exit "$status"
