#!/usr/bin/env sh
# Hüma kurulum betiği.
# Kullanım: curl -fsSL https://raw.githubusercontent.com/VastSea0/huma-lang/main/install.sh | sh
# İsteğe bağlı değişkenler:
#   HUMA_INSTALL_DIR  Kurulum dizini (varsayılan: $HOME/.local/bin)
#   HUMA_VERSION      Belirli sürüm etiketi (ör. v0.6.0; varsayılan: latest)

set -eu

REPO="VastSea0/huma-lang"
INSTALL_DIR="${HUMA_INSTALL_DIR:-$HOME/.local/bin}"
BINARY_NAME="huma"

if [ -n "${HUMA_VERSION:-}" ]; then
  BASE_URL="https://github.com/${REPO}/releases/download/${HUMA_VERSION}"
else
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
fi

info() { printf "[huma] %s\n" "$1"; }
error() { printf "[hata] %s\n" "$1" >&2; exit 1; }

need_cmd() {
  if ! command -v "$1" > /dev/null 2>&1; then
    error "Gerekli komut bulunamadı: $1"
  fi
}

need_cmd curl
need_cmd mktemp
need_cmd install
need_cmd awk

if command -v sha256sum > /dev/null 2>&1; then
  compute_sha256() { sha256sum "$1" | awk '{print $1}'; }
elif command -v shasum > /dev/null 2>&1; then
  compute_sha256() { shasum -a 256 "$1" | awk '{print $1}'; }
else
  error "SHA-256 doğrulaması için sha256sum veya shasum gereklidir."
fi

OS="$(uname -s)"
ARCH="$(uname -m)"

case "${OS}:${ARCH}" in
  Linux:x86_64|Linux:amd64)
    ASSET_NAME="huma-linux-x86_64"
    ;;
  Darwin:arm64|Darwin:aarch64)
    ASSET_NAME="huma-macos-arm64"
    ;;
  *)
    error "Bu platform için önceden derlenmiş ikili yok (${OS}/${ARCH}). Kaynaktan derleyin: cargo build --release --locked"
    ;;
esac

TMP_DIR="$(mktemp -d)"
cleanup() { rm -rf "$TMP_DIR"; }
trap cleanup EXIT

TMP_BIN="${TMP_DIR}/${ASSET_NAME}"
TMP_SUMS="${TMP_DIR}/SHA256SUMS"
TMP_SIG="${TMP_DIR}/SHA256SUMS.sig"

info "Platform: ${OS}/${ARCH} (${ASSET_NAME})"
info "Kaynak: ${BASE_URL}"

curl -fsSL -o "$TMP_SUMS" "${BASE_URL}/SHA256SUMS" || error "SHA256SUMS indirilemedi."
curl -fsSL -o "$TMP_SIG" "${BASE_URL}/SHA256SUMS.sig" || error "SHA256SUMS.sig indirilemedi."
curl -fsSL -o "$TMP_BIN" "${BASE_URL}/${ASSET_NAME}" || error "${ASSET_NAME} indirilemedi."

EXPECTED_SHA="$(awk -v name="$ASSET_NAME" '{
  file = $2
  sub(/^\*/, "", file)
  if (file == name) { print $1; exit }
}' "$TMP_SUMS")"

if [ -z "$EXPECTED_SHA" ]; then
  error "SHA256SUMS içinde ${ASSET_NAME} kaydı bulunamadı."
fi

ACTUAL_SHA="$(compute_sha256 "$TMP_BIN")"
if [ "$ACTUAL_SHA" != "$EXPECTED_SHA" ]; then
  error "SHA-256 doğrulaması başarısız (beklenen: ${EXPECTED_SHA}, gelen: ${ACTUAL_SHA})."
fi
info "SHA-256 özeti doğrulandı."

# İlk kurulum önyükleme notu: SHA256SUMS.sig Ed25519 imzası indirilen ikili ile
# doğrulanır ve doğrulanan anahtar kimliği ekrana yazılır. Tam bağımsız doğrulama
# için mevcut güvenilir bir huma ikilisi veya kaynaktan derleme tercih edin.
chmod +x "$TMP_BIN"
"$TMP_BIN" artifact verify "$TMP_SUMS" "$TMP_SIG" || error "Ed25519 sürüm imzası doğrulanamadı."

mkdir -p "$INSTALL_DIR"
TMP_TARGET="${INSTALL_DIR}/${BINARY_NAME}.tmp.$$"
install -m 755 "$TMP_BIN" "$TMP_TARGET"
mv -f "$TMP_TARGET" "${INSTALL_DIR}/${BINARY_NAME}"

info "Kuruldu: ${INSTALL_DIR}/${BINARY_NAME}"
"${INSTALL_DIR}/${BINARY_NAME}" --version || true

case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *)
    info "Uyarı: ${INSTALL_DIR} dizini PATH içinde görünmüyor."
    info "Kabuk yapılandırmanıza ekleyin: export PATH=\"${INSTALL_DIR}:\$PATH\""
    ;;
esac

printf "\nHızlı başlangıç:\n"
printf "  huma -e '\"Merhaba, Hüma!\"'\''ı yazdır'\n"
printf "  huma repl\n"
printf "  huma dosya.hb\n"
printf "Belgeler: https://github.com/%s#readme\n" "$REPO"
