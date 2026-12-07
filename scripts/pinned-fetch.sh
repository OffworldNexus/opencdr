#!/usr/bin/env bash
# fetch_pinned URL SHA256 DEST: the one fetch-and-verify of the recipe's pinned downloads (wasi-sdk, the elan installer,
# the C library tarballs). Sourced, never run: sourcing it defines this function and does nothing else. The sourcing
# script defines `die` (print a message to stderr and exit non-zero).
#
# DEST is downloaded only when it is absent: over HTTPS only, into a temporary directory beside it, moved into place
# only when complete. The SHA-256 of DEST is checked on every call, once per run and also on a cache hit; a mismatch is
# fatal, and the fix is to delete DEST and retry.
fetch_pinned() {
    local url="$1" sha="$2" dest="$3" partial
    if [ ! -f "$dest" ]; then
        mkdir -p "$(dirname "$dest")"
        partial="$(mktemp -d "$(dirname "$dest")/fetch.XXXXXX")"
        if ! curl -fsSL --proto '=https' --proto-redir '=https' --tlsv1.2 \
            -o "$partial/download" "$url"; then
            rm -rf "$partial"
            die "could not fetch $url"
        fi
        mv "$partial/download" "$dest"
        rmdir "$partial"
    fi
    echo "$sha  $dest" | sha256sum -c --status - ||
        die "$dest does not match the pinned SHA-256 $sha (delete it and retry)"
}
