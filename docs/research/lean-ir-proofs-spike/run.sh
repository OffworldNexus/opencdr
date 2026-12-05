#!/usr/bin/env bash
# Go/no-go spike for docs/research/lean-ir-proofs.md: Charon -> Aeneas -> Lean on the toy verifier.
#
# Pins (every clone is checked out to the exact commit; toolchains are isolated under $WORK):
#   Charon  e24d723784bbaf54f33165d3b50ef1fe056de168  (the commit Aeneas 7d2dc39 pins in charon-pin)
#   Aeneas  7d2dc3990a5947c7769da8ef5e16c028fc49b592
#   Rust    nightly-2026-11-25 (Charon's rust-toolchain at both commits)
#   Lean    leanprover/lean4:v4.36.0 (Aeneas backends/lean/lean-toolchain)
#   opam    2.5.0 (static binary), OCaml 5.3.0 switch
#   GMP     6.3.0, built with --with-pic (zarith needs a PIC libgmp to link); LGPL, build-time only
#
# Usage:  bash run.sh            # pinned pair (default)
#         CHARON_REV=1f8245f92152cbb2a2f61f45258d1e7a61624907 bash run.sh   # the HEAD pair used in the first spike
#
# Writes everything under $WORK (default: $HOME/.cache/opencdr-lean-spike). Nothing is installed system-wide.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="${WORK:-$HOME/.cache/opencdr-lean-spike}"
CHARON_REV="${CHARON_REV:-e24d723784bbaf54f33165d3b50ef1fe056de168}"
AENEAS_REV="${AENEAS_REV:-7d2dc3990a5947c7769da8ef5e16c028fc49b592}"
NIGHTLY="nightly-2026-11-25"
LEAN_TOOLCHAIN="leanprover/lean4:v4.36.0"
GMP_VERSION="6.3.0"

mkdir -p "$WORK"
export RUSTUP_HOME="$WORK/rustup" CARGO_HOME="$WORK/cargo" ELAN_HOME="$WORK/elan" OPAMROOT="$WORK/opam"
export OPAMYES=1 PATH="$WORK/bin:$HOME/.cargo/bin:$HOME/.elan/bin:$PATH"

log() { printf '\n== %s\n' "$*"; }

# 0. Tools that must already exist on the machine (not installed here): git, curl, rustup, a C compiler, make.
for t in git curl rustup cc make; do
  command -v "$t" >/dev/null || { echo "missing tool: $t"; exit 1; }
done

# 1. Rust nightly used by Charon (isolated RUSTUP_HOME; ~2 GB download).
log "rust $NIGHTLY"
rustup toolchain install "$NIGHTLY" --profile minimal -c rustc-dev -c llvm-tools -c rust-src

# 2. Elan (Lean toolchain manager) binary lives on the machine; the toolchain goes under $ELAN_HOME (~3 GB).
command -v elan >/dev/null || { echo "missing tool: elan (install elan, then rerun)"; exit 1; }
log "lean $LEAN_TOOLCHAIN"
elan toolchain install "$LEAN_TOOLCHAIN"

# 3. Charon at the pinned commit.
CHARON_DIR="$WORK/charon-$CHARON_REV"
log "charon $CHARON_REV"
if [ ! -d "$CHARON_DIR/.git" ]; then
  git init -q "$CHARON_DIR"
  git -C "$CHARON_DIR" remote add origin https://github.com/AeneasVerif/charon
  git -C "$CHARON_DIR" fetch -q --depth 1 origin "$CHARON_REV"
  git -C "$CHARON_DIR" checkout -q FETCH_HEAD
fi
git -C "$CHARON_DIR" submodule update --init --depth 1 -q
(cd "$CHARON_DIR/charon" && cargo build --release -q)
CHARON_BIN="$CHARON_DIR/charon/target/release/charon"

# 4. GMP (static, PIC) in $WORK/gmp, used only by zarith.
if [ ! -f "$WORK/gmp/lib/libgmp.a" ]; then
  log "gmp $GMP_VERSION (PIC, build-time only)"
  mkdir -p "$WORK/gmp-src" && cd "$WORK/gmp-src"
  curl -fsSL -o gmp.tar.xz "https://gmplib.org/download/gmp/gmp-$GMP_VERSION.tar.xz"
  tar -xf gmp.tar.xz && cd "gmp-$GMP_VERSION"
  ./configure --prefix="$WORK/gmp" --disable-shared --enable-static --with-pic >/dev/null
  make -j"$(nproc)" >/dev/null && make install >/dev/null
  cd "$HERE"
fi
export C_INCLUDE_PATH="$WORK/gmp/include" LIBRARY_PATH="$WORK/gmp/lib"

# 5. opam (static binary from the 2.5.0 release) and the OCaml 5.3.0 switch.
if [ ! -x "$WORK/bin/opam" ]; then
  log "opam 2.5.0"
  mkdir -p "$WORK/bin"
  curl -fsSL -o "$WORK/bin/opam" "https://github.com/ocaml/opam/releases/download/2.5.0/opam-2.5.0-x86_64-linux"
  chmod +x "$WORK/bin/opam"
fi
if [ ! -d "$WORK/opam/5.3.0" ]; then
  log "opam switch 5.3.0"
  opam init --bare --disable-sandboxing --no-setup -y
  opam switch create 5.3.0 --yes
fi
eval "$(opam env --switch=5.3.0)"

# 6. Aeneas at its pinned commit, with the pinned Charon as its ./charon.
AENEAS_DIR="$WORK/aeneas-$AENEAS_REV"
log "aeneas $AENEAS_REV"
if [ ! -d "$AENEAS_DIR/.git" ]; then
  git init -q "$AENEAS_DIR"
  git -C "$AENEAS_DIR" remote add origin https://github.com/AeneasVerif/aeneas
  git -C "$AENEAS_DIR" fetch -q --depth 1 origin "$AENEAS_REV"
  git -C "$AENEAS_DIR" checkout -q FETCH_HEAD
fi
# Aeneas's own pin must match the Charon we built; warn loudly if the user chose another Charon.
PIN="$(grep -v '^#' "$AENEAS_DIR/charon-pin" | tr -d '[:space:]')"
if [ "$PIN" != "$CHARON_REV" ]; then
  echo "WARNING: CHARON_REV=$CHARON_REV differs from charon-pin=$PIN; this run is NOT the pinned pair."
fi
ln -sfn "$CHARON_DIR" "$AENEAS_DIR/charon"
mkdir -p "$CHARON_DIR/bin" && cp "$CHARON_BIN" "$CHARON_DIR/bin/charon"
(cd "$AENEAS_DIR/src" && opam install --no-depexts --deps-only --with-test ./aeneas.opam)
opam install --no-depexts zarith ppx_deriving_hash
(cd "$AENEAS_DIR" && make build-dev)
AENEAS_BIN="$AENEAS_DIR/bin/aeneas"

# 7. Extract the toy verifier: Rust -> LLBC (Charon) -> Lean (Aeneas).
TOY="$WORK/rust-toy"
rm -rf "$TOY" && mkdir -p "$TOY" && cp -r "$HERE/rust-toy/." "$TOY/"
log "charon: rust -> llbc"
(cd "$TOY" && PATH="$CHARON_DIR/charon/target/release:$PATH" charon cargo --preset=aeneas)
TRANS="$WORK/translation"
rm -rf "$TRANS" && mkdir -p "$TRANS"
log "aeneas: llbc -> lean"
"$AENEAS_BIN" -backend lean -dest "$TRANS" "$TOY/toy_ir.llbc"

# 8. Lean project that imports the generated file against the Aeneas library (needs Mathlib: several GB on first fetch).
PROOF="$WORK/proof"
rm -rf "$PROOF" && mkdir -p "$PROOF/ToyProof"
cp "$TRANS/ToyIr.lean" "$PROOF/ToyProof/ToyIr.lean"
printf 'import ToyProof.ToyIr\n' > "$PROOF/ToyProof.lean"
echo "$LEAN_TOOLCHAIN" > "$PROOF/lean-toolchain"
cat > "$PROOF/lakefile.toml" <<EOF
name = "toy_proof"
version = "0.1.0"
defaultTargets = ["ToyProof"]

[[require]]
name = "aeneas"
path = "$AENEAS_DIR/backends/lean"

[[lean_lib]]
name = "ToyProof"
EOF
log "lake build (translation typechecks)"
(cd "$PROOF" && lake update && lake build)

# 9. Lean-only toy (no Mathlib): the bounded-work proof and native run.
LTOY="$WORK/lean-toy"
rm -rf "$LTOY" && mkdir -p "$LTOY" && cp -r "$HERE/lean-toy/." "$LTOY/"
log "lean-only toy: lake build + native run"
(cd "$LTOY" && lake build verify)
printf '\x02\x00\x00\x00\x01\x05\x02\x07' | "$LTOY/.lake/build/bin/verify" || true
printf '\x01\x00\x00\x00\x09\x80' | "$LTOY/.lake/build/bin/verify" || true

log "done. T1-T4 proofs over ToyIr.lean are NOT written yet: this is the go/no-go step (see README.md)."
