"""One publisher pin set for the qualified local guest experiment/profile.

HTTPS publisher metadata plus SHA-256 is not detached-signature or secure-boot
qualification. Public binary distribution only; no upstream implementation.
"""

from types import MappingProxyType

ALPINE_ASSETS = MappingProxyType({
    "alpine-virt-3.24.2-aarch64.iso": (
        93304832, "a57ba668b5f6b17a670fcf8e799d5d7fe43766ed086d6ce2927b0625bf43dbf6"),
    "alpine-minirootfs-3.24.2-aarch64.tar.gz": (
        4028030, "9bf70a7f18ea44094cbb5f70c58f9af129c8214745743db0e68e5502cc2ce773"),
})
CODEX_PACKAGE = "codex-package-aarch64-unknown-linux-musl.tar.gz"
CODEX_SIZE = 150934664
CODEX_DIGEST = "7f0fe42ff22ecfa3a47bc4a34f5b22c4218b431a4ec0aba51c7d98299f07900c"
ASSETS = MappingProxyType({**ALPINE_ASSETS, CODEX_PACKAGE: (CODEX_SIZE, CODEX_DIGEST)})
PROFILE_ID = "codex-0.160.0-alpine-3.24.2-darwin-arm64-hvf-v1"
