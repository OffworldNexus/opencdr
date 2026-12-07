# Images

Disarm a photo under a size and kind constraint, then see what each constraint does to it.

=== "CLI"

    ```console
    $ uv tool install opencdr
    $ opencdr disarm upload.bin -o clean.png --kind image --max-dimensions 2048x2048
    $ opencdr budget image 4000x3000
    ```

=== "Python"

    ```console
    $ uv add opencdr
    ```

    ```python
    from pathlib import Path
    from opencdr import Policy, disarm
    clean = disarm(Path("upload.bin").read_bytes(), Policy(kind="image", max_dimensions=(2048, 2048)))
    ```

=== "Node"

    ```console
    $ npm install opencdr
    ```

    ```js
    import { disarm } from "opencdr";
    import { readFile } from "node:fs/promises";
    const clean = await disarm(await readFile("upload.bin"), { kind: "image", maxDimensions: [2048, 2048] });
    ```

=== "Rust"

    ```console
    $ cargo add opencdr
    ```

    ```rust
    // inside fn main() -> Result<(), Box<dyn std::error::Error>>
    use opencdr::{disarm, Kind, Policy};
    let policy = Policy::builder().kind(Kind::Image).max_dimensions(2048, 2048).build()?;
    let clean = disarm(&std::fs::read("upload.bin")?, &policy)?;
    ```

!!! warning "Nothing is released yet"
    Commands and keys are the design target. Treat them as illustrative until the first release settles them. Until the gate passes, an explicit `--output-format webp` (`output_format = "webp"`) is `output-not-available`, and an image is written as PNG by default.

## How an image moves through OpenCDR

```mermaid
flowchart LR
  in["input bytes"] --> dec["decoder VM<br/>no capabilities"] --> ir["IR frames"] --> ver{{"verifier"}}
  ver --> enc["encoder VM<br/>no capabilities"] --> out["output: a fresh image"]
  ver -. "violation" .-> rej["Rejected(code)"]
```

The decoder is treated as compromised as soon as it reads the input, so everything it emits passes the verifier first, and the encoder sees only verified IR. OpenCDR decodes and rebuilds from a verified intermediate representation: the output depends only on the verified IR and your policy. It does not classify the picture or the file.

## Fit or reject

An image larger than the box is fitted by default: decoded at the target size, never enlarged, aspect ratio kept, and the result reports `fitted` (reported by the decoder, not verified). By default, a large image is stopped only by the memory, time and size limits (their generated defaults and what a size needs are on [Resources](../reference/resources.md)), never by its dimensions as such; a whole-frame input over the memory budget is `memory-exceeded`. `--max-pixels` bounds each page the same way. The box never exceeds the target's side limit: 16,383 for lossy WebP, 16,384 for lossless WebP, 65,535 otherwise. A larger `--max-dimensions` is fitted to that limit; an image over it is refused under `--oversize reject` with `dimensions-exceeded`, and a larger box cannot help there, so the change is `--oversize fit` or another `--output-format`. The result line and the `note[fitted]` line go to stderr. With `--oversize reject` the same photo exits `3` with `dimensions-exceeded`, and its `why:` line names the box ([Rejections](../reference/rejections.md) lists every code).

```console
$ opencdr disarm photo.png -o clean.png --kind image --max-dimensions 2048x2048
ok[disarmed]: wrote 2048x1536 png, 901,109 bytes, to the output file
note[fitted]: a page was fitted to its box; written at 2048x1536
note[output]: default output format: png (webp is not offered in this build)
```

## Kinds and formats

`kind` says what shape of result an alternative accepts. `image` is exactly one still image, written in the default output (PNG in this build, WebP once it is offered). `pages` is a paged document (multi-page TIFF output), each page fitted separately and written as multi-page TIFF. `animation` is one or more frames, each fitted to the box, written as animated WebP or PNG. A PDF or any other class never matches `kind = "image"`. Inputs are PNG, JPEG, GIF, WebP, BMP and baseline TIFF. `input_formats` narrows that set per alternative (`--input-formats png,jpeg`) and is checked before any decoding (`format-not-allowed`); in code it is `input_formats={"png","jpeg"}` in Python, `inputFormats: ["png","jpeg"]` in Node and `.input_formats(&[Format::Png, Format::Jpeg])` in Rust. A multi-page TIFF under `kind = "image"` is refused with `pages-not-allowed` (key `kind`); an animated GIF, WebP or APNG under `kind = "image"` is refused with `animation-not-allowed`. A kind mismatch is reported as soon as the header reveals the shape, before any pixel is decoded. A still under `kind = "animation"` is written as a one-frame WebP or PNG, and under `kind = "pages"` as a one-page TIFF. There is no frame or page cap: fuel, memory and the byte caps bound them. Until the in-house TIFF writer passes its trust gate, `kind = "pages"` is `output-not-available` with `allowed` empty.

!!! note "iPhone photos"
    iPhones save HEIC unless the phone is set to "Most Compatible" (Settings, Camera, Formats). OpenCDR does not decode HEIC, so such a file is refused with `unsupported-format`, checked first; send a JPEG or PNG.

## Alternatives in order

`disarm` takes one policy or a list of policies (a single policy is a list of one; Rust takes `&Policy` or `&[Policy]`). The first alternative that accepts the input wins, most specific first; fitting counts as accepting, and the result then reports `fitted`. `matched` names the winner by `position` and `name`. The example from the [policy page](../policy.md) is `photo` (`kind = "image"`, up to 2000×2000, in the default output), then `scan` (`kind = "pages"`, every page, as a multi-page TIFF, at most 4 MiB of output). The in-house TIFF writer has not passed its trust gate, so `scan` is `output-not-available` in this release.

```console
$ opencdr disarm upload.bin -o clean.png --kind image --max-dimensions 2000x2000 --name photo --or --kind pages --output-format tiff --max-output-bytes 4MiB --name scan
ok[disarmed]: wrote 2000x1500 png, 100,917 bytes, to the output file
note[matched]: alternative 1 (photo)
note[fitted]: a page was fitted to its box; written at 2000x1500
note[output]: default output format: png (webp is not offered in this build)
$ opencdr disarm bundle.tif -o clean --kind image --max-dimensions 2000x2000 --name photo --or --kind pages --output-format tiff --max-output-bytes 4MiB --name scan
error[no-alternative-accepted]: none of the 2 alternatives accepts this input
  1 photo: pages-not-allowed: the input has several pages, kind = image
    change: kind = "pages" with a multi-page output (TIFF, once its writer passes its gate)
  2 scan: output-not-available: output_format tiff is not available in this release
    change: none in this release: the in-house TIFF writer has not passed its trust gate
```

## Channels, colour and depth

By default the output keeps the source's alpha if it has one, else RGB, at 8 bits in sRGB. `--channels` takes `gray`, `gray-alpha`, `rgb` or `rgba`; `--bit-depth 16` and `--color-space display-p3` set depth and colour space. `--color-space display-p3` with PNG output is `output-not-available` naming `color_space` (change `--color-space srgb`), because PNG holds sRGB only in this build. A combination the output cannot hold is `output-not-available` naming the key: 16-bit depth with WebP, `gray` or `gray-alpha` channels with WebP. WebP and JPEG are not released in this build, so they are refused first under `output_format` with `change: --output-format png`. 16-bit PNG is offered, and its output decodes exactly in all four 16-bit layouts. TIFF waits for its writer's trust gate, so 16-bit TIFF does too. Where the source has alpha and the chosen channels have none (JPEG always), `--background #RRGGBB` (white by default) is composited in, and the result reports `background_applied` (reported by the decoder, not verified); `--background reject` refuses instead with `alpha-not-allowed`. The source colour accepted today is sRGB: a PNG `sRGB` chunk, a `cICP` naming sRGB, a `gAMA` of sRGB's curve with a `cHRM` that is sRGB-equivalent or absent, or no colour information at all (read as sRGB and reported as assumed). Any other colour description is `unsupported-color`, among them a Display P3, Adobe RGB (1998) or Rec.2020 `cICP` and any ICC profile: re-export as sRGB. Colour conversion is not in this release.

### HDR and tone mapping
PQ and HLG input is not supported in 0.1.x and is refused as `unsupported-color`: re-export as sRGB. A gain-map (Ultra HDR) JPEG is read as its SDR base image, and the gain map is dropped as opaque metadata. In 0.1.x `--tone-mapping` accepts only `none`, and any other value is a usage error:

```console
error[usage]: tone_mapping: reserved in 0.1.x (got "bt2408"); valid: none
```

## Metadata and orientation

`--metadata none` is the default: only pixels leave, and EXIF, XMP, IPTC, comments, GPS, thumbnails, text chunks and trailing data are dropped. `keep` writes into the file only the groups you name with `--metadata-groups` (`camera`, `lens`, `author`, `capture-time`, `exposure`, `gps`; those six groups carry 14 typed fields in all). `keep` and `external` without groups are a usage error, as are `metadata_groups` with `metadata = none`, an empty or repeated group. `external` is refused in this release: it is `output-not-available` with `--metadata none` as the change, on every host. No sidecar is written yet, so no field is returned beside the file. Once it ships, `external` returns the named groups' fields typed, in a sidecar (`--metadata-out fields.json`), beside a file that carries none; stdout carries only image bytes.

Every text field that survives is NFC UTF-8 with no control, bidi-override, invisible, private-use, unassigned or noncharacter code point; direction marks, isolates and joiners are allowed in their context. A field that fails is dropped, never rewritten, and the image is still written. This protects the machine reading the file, not a human reader: confusable or mixed-script text passes, so escape your own output. EXIF orientation is applied to the pixels, and the output carries no orientation tag, so no viewer rotates it again.

## Output format

In this release only PNG is written. The default output of an image is the first format this build offers that holds it: lossy WebP at quality 70 once its trust gate passes, PNG until then. `--output-format png` names PNG explicitly, and a request for WebP, JPEG or TIFF is `output-not-available` with `allowed` listing `png`. `--lossless` selects lossless WebP (`image-webp`), released with its encoder's trust gate; `--output-format jpeg` or `tiff` select those, each released with its gate. `jpeg` is baseline, still only, 8-bit `gray` or `rgb` with no alpha; `tiff` is the in-house writer's multi-page output. `--quality` (1 to 100) applies to lossy WebP (default 70) and JPEG (default 75, IJG scale); `--quality` set explicitly with `png`, `tiff` (the TIFF that `kind = "pages"` implies included) or `--lossless` is a usage error. `--lossless` with any output other than WebP (JPEG included) is a usage error too. Quality scales are encoder-specific: `Disarmed.encoder` names the encoder and its pinned version, and a version change alters the output bytes. The extension does not choose the format: in this build `-o clean.png` and `-o clean.webp` both write PNG.

!!! note "What this does not cover"
    Bugs in the verifier, the encoder, the WASM runtime or the host glue; a decoder that emits a convincing but wrong picture; and any format outside the safe subset, which is rejected.

## Where next

- [Policy](../policy.md): every key, its default, its values, and the alternatives.
- [Rejections](../reference/rejections.md): every code and exit status, with the change that fixes it.
- [Quickstart](../quickstart.md): the three commands from the shell and from each library.
- [Resources](../reference/resources.md): the memory and fuel each image size needs.
