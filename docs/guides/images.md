# Images

Disarm a photo under a size and kind constraint, then see what each constraint does to it.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm upload.bin -o clean.webp --allow image --max-dimensions 2048x2048
    $ opencdr budget image 4000x3000
    ```

=== "Python"

    ```console
    $ uv add opencdr
    ```

    ```python
    from pathlib import Path
    from opencdr import Policy, disarm
    clean = disarm(Path("upload.bin").read_bytes(), Policy(allow={"image"}, max_dimensions=(2048, 2048)))
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const clean = await disarm(await readFile("upload.bin"), { allow: ["image"], maxDimensions: [2048, 2048] });
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    use opencdr::{disarm, Kind, Policy};
    let policy = Policy::new().allow(Kind::Image).max_dimensions(2048, 2048);
    let clean = disarm(&std::fs::read("upload.bin")?, &policy)?;
    ```

!!! warning "Nothing is released yet"
    Commands and keys are the design target. Treat them as illustrative until the first release settles them.

## How an image moves through OpenCDR

```mermaid
flowchart LR
  in["input bytes"] --> dec["decoder VM<br/>no capabilities"] --> ir["IR frames"] --> ver{{"verifier"}}
  ver --> enc["encoder VM<br/>no capabilities"] --> out["output: a fresh image"]
  ver -. "violation" .-> rej["Rejected(code)"]
```

The decoder is treated as compromised as soon as it reads the input, so everything it emits passes the verifier first, and the encoder sees only verified IR. OpenCDR decodes and rebuilds from a verified intermediate representation: the output depends only on the verified IR and your policy. It does not classify the picture or the file.

## Fit or reject

An image larger than the box is fitted by default: decoded at the target size, never enlarged, aspect ratio kept, and the result reports `fitted`. A large image is stopped only by the memory, time and size limits, never by its dimensions as such; a whole-frame input over the memory budget is `memory-exceeded`. `--max-pixels` follows the same choice for still images.

```console
$ opencdr disarm photo.png -o clean.webp --allow image --max-dimensions 2048x2048
note[fitted]: image is 4000x3000, written at 2048x1536
$ opencdr disarm photo.png -o clean.webp --allow image --max-dimensions 2048x2048 --oversize reject
error[dimensions-exceeded]: image is 4000x3000, the policy allows at most 2048x2048
  change: --oversize fit or a larger --max-dimensions
```

The `note[fitted]` line goes to stderr and its wording is illustrative. The first run exits `0`; with `--oversize reject` the second exits `3`.

## Kinds, animation and pages

Inputs are PNG, JPEG, GIF, WebP, BMP and baseline TIFF. A kind missing from `--allow` is refused before any decoding (`kind-not-allowed`); a format outside the safe subset is `unsupported-input`.

Animated GIF, WebP or APNG is refused unless you pass `--animation keep` (`animation-not-allowed`). Kept, every frame is fitted to the box; under `--oversize reject` an oversize frame is `dimensions-exceeded`. There is no frame cap and no pixel cap on the whole animation: fuel, `--max-output-bytes` and `--max-ir-bytes` bound it.

A multi-page TIFF yields its first page by default. `--pages all` fits each page separately into a multi-page TIFF (`--output-format tiff`); with any other output it is `output-not-available` naming `pages`.

## Channels, colour and depth

By default the output is 8-bit sRGB and keeps transparency only when the source has some. `--channels` (`gray`, `gray-alpha`, `rgb`, `rgba`), `--color-space display-p3` and `--bit-depth 16` set the rest. WebP is 8-bit; PNG and TIFF hold 16. A combination the output cannot hold is `output-not-available` naming the key, never a silent change. Where the output has no alpha, transparent pixels are composited on `--background` (white by default), and the result says so.

## Metadata and orientation

`--metadata none` is the default: only pixels leave, and EXIF, XMP, IPTC, comments, GPS, thumbnails, text chunks and trailing data are dropped. `keep` writes 14 allow-listed fields into the file: camera make and model, lens, artist, copyright, description, capture time and UTC offset, exposure time, f-number, ISO, focal length, GPS position and altitude. `external` returns the same fields typed, in a sidecar (`--metadata-out fields.json`), beside a file that carries none; stdout carries only image bytes.

Every text field that survives is NFC UTF-8 with no control, bidi-override, invisible, private-use, unassigned or noncharacter code point; direction marks, isolates and joiners are allowed in their context. A field that fails is dropped, never rewritten, and the image is still written. This protects the machine reading the file, not a human reader: confusable or mixed-script text passes, so escape your own output.

EXIF orientation is applied to the pixels, and the output carries no orientation tag, so no viewer rotates it again. No key turns that off.

## Output format

The output is lossy WebP at quality 70 by default. `--lossless` selects lossless WebP; `--output-format png` or `tiff` selects those. `--quality` (1 to 100) applies to lossy WebP only: with `png`, `tiff` or `--lossless` it is a usage error that names the conflict. The extension does not choose the format: `-o clean.png` still writes WebP unless `--output-format png` is set. The result's `encoder` field names the encoder and its version.

!!! note "What this does not cover"
    Bugs in the verifier, the encoder, the WASM runtime or the host glue; a decoder that emits a convincing but wrong picture; and any format outside the safe subset, which is rejected.

## Where next

- [Policy](../policy.md): every key, its default, its values and its rejection code.
- [Quickstart](../quickstart.md): the three commands from the shell and from each library.
- [Resources](../reference/resources.md): the memory and fuel each image size needs.
