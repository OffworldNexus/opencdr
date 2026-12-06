---
status: Accepted (amended by #128, #152, #126, #189, #209 and #228; strategist, 2026-12-06)
owner: architect
issue: "#9 (tasks #21, #22, #23); amendments #128 (owner answers on #125, #116), #152 (identify prefix, camera RAW), #126 (policy kinds), #189 (colour: owner decisions #139, #195), #209 (encoder trust gate) and #228 (the pinned ICC allow-list)"
---
# Images: guest ABI, IR v1 and resource model

The technical design behind [ADR-0001](../decisions/ADR-0001-guest-abi.md) (guest ABI), [ADR-0002](../decisions/ADR-0002-image-ir.md) (image IR) and [ADR-0003](../decisions/ADR-0003-resource-model.md) (resource model), as amended by #128: developer-chosen pixel layouts (channels × 8 or 16 bit), pages, ordered policy alternatives, animation without a pixel total, and HEIC/HEIF/AVIF refused by name (with vendor-magic camera RAW, JPEG 2000 and SVG since #152, recognised by signature, best effort); by #126 (owner decision): one required `kind` per alternative and an optional `input_formats`, replacing the `allow`, `pages` and `animation` keys; by #189 (owner decisions #139, #195): tone mapping on by default, source colour accepted by a closed `cICP` table and an exact-match ICC allow-list, the integer colour pipeline, and the colour report (no IR change); and by #228: that allow-list is the pinned list of research #201, not four profiles. The ADRs record the decisions; this page carries the byte layouts, the rules and the plan. Owner decisions are cited as **OD-n** (numbering of the epic #9 brief) or by issue (#125, #116); open owner questions as **Q-n** (§11). The Lean spec and proofs are ADR-0004 (accepted on PR #130; the file lands with #86).

## 1. Developer experience target

The policy a user types for "images no bigger than 2048×2048, no PDFs, EXIF off":

```console
$ opencdr disarm upload.bin -o clean.webp --kind image --max-dimensions 2048x2048
$ opencdr disarm - --kind image < upload.bin > clean.webp           # a pipe: `-` (or no input path) is stdin
$ opencdr disarm anim.gif -o clean.webp --kind image                # exit 3
error[animation-not-allowed]: the input is animated; kind = image accepts one still image
  change: --kind animation
```

Output goes to `-o FILE`, or to stdout when `-o` is absent or `-o -`; if stdout is then a terminal, the CLI writes nothing and exits `2` with `error[usage]` naming `-o FILE`, so binary never reaches a TTY.

=== "Python"

    ```python
    from opencdr import Policy, disarm
    result = disarm(data, Policy(kind="image", max_dimensions=(2048, 2048)))
    if result.status == "rejected": print(result.code, result.key, result.limit)
    ```

=== "Node"

    ```js
    const result = await disarm(data, { kind: "image", maxDimensions: [2048, 2048] });
    if (result.status === "rejected") console.log(result.code, result.key, result.limit);
    ```

=== "Rust"

    ```rust
    let policy = Policy::builder().kind(Kind::Image).max_dimensions(2048, 2048).build()?; // UsageError
    match disarm(&data, &policy) {
        Ok(d) => std::fs::write("clean.webp", d.bytes)?,
        Err(r) => eprintln!("{} {:?} {:?}", r.code, r.key, r.limit),
    }
    ```

EXIF is off because `metadata` defaults to `none`; PDFs are refused (`unknown-format` in M1, which has no PDF row; from M2 `kind-not-allowed`, since `kind = "image"` accepts exactly one still image and a PDF is read only as `pages`). A 4000×3000 photo comes out 2048×1536 (`oversize` defaults to `fit`, OD-6), and the result says so. A multi-page TIFF is refused (`pages-not-allowed`), never cut to its first page.

**Kinds** (#126, owner decision). `kind` is required in every alternative and names the **shape of result** it accepts: `image`, exactly one still image; `pages`, a paged document of one or more pages, each fitted separately, written to a multi-page output (TIFF in M1, PDF in M2); `animation`, one or more frames, each fitted to the box, written to an animated output (animated WebP or APNG). The set is closed and grows by ADR (`audio`, `video`, `font`…). A still fits all three kinds and goes to the first alternative that can hold it, so order alternatives from the most specific kind to the least. A kind/shape mismatch is refused as soon as the header reveals the shape, before any pixel is decoded. `input_formats` optionally narrows the formats an alternative accepts (default: every format this build decodes for that kind; in M1 `png`, `jpeg`, `gif`, `webp`, `bmp`, `tiff` for all three kinds): a format not listed is refused right after identification, before any decoder runs, so its parser never sees the input.

**Alternatives** (#125). A policy is an ordered list of acceptable outcomes; a single policy is a list of one. "Photos up to 2000×2000 as WebP; otherwise every page of a TIFF scan as a multi-page TIFF under 4 MiB":

```console
$ opencdr disarm upload.bin -o clean --kind image --max-dimensions 2000x2000 --name photo \
    --or --kind pages --input-formats tiff --max-output-bytes 4MiB --name scan
note[matched]: alternative 1 (photo)
$ opencdr disarm photo.heic -o clean --kind image                   # exit 3
error[unsupported-format]: the input is heic, which OpenCDR recognises but does not decode
  change: for new photos, Settings > Camera > Formats > Most Compatible captures JPEG; an existing HEIC must be exported as JPEG or PNG; no OpenCDR setting changes this
$ opencdr disarm photo.dng -o clean --kind image                    # exit 3
error[unsupported-format]: the input is camera RAW (input_format raw), which OpenCDR recognises but does not decode
  change: send a JPEG or PNG export of the photo; RAW files are not accepted in any format; no OpenCDR setting changes this
```

The `scan` alternative works once TIFF output has passed its trust gate (ADR-0002 decision 7); until then it refuses with `output-not-available`. The HEIC, HEIF and AVIF `change:` lines carry the iPhone route: for new photos, Settings > Camera > Formats > Most Compatible captures JPEG; an existing HEIC must be exported as JPEG or PNG.

```toml
# policy.toml: top-level keys alone are a list of one; [[alternative]] tables make a longer list
[[alternative]]
name = "photo"
kind = "image"
max_dimensions = "2000x2000"

[[alternative]]
name = "scan"
kind = "pages"                 # output_format defaults to "tiff" for pages
input_formats = ["tiff"]
max_output_bytes = "4MiB"
```

The same keys on the hosts: Python `Policy(kind="pages", input_formats={"tiff"})`, Node `{ kind: "pages", inputFormats: ["tiff"] }`, Rust `.kind(Kind::Pages).input_formats([Format::Tiff])` with `Kind::{Image, Pages, Animation}`. Python and Node pass a list (`disarm(data, [photo, scan])`), Rust a slice (`disarm(&data, &[photo, scan])`; `&Policy` is a list of one). The first alternative whose run ends `Disarmed` wins; each run is a separate pipeline with that alternative's own limits (ADR-0001 decision 11, ADR-0003 decision 11). A list holds 1 to 8 alternatives (owner decision Q10). Effective names (explicit, or the default: the 1-based position as text) are unique within a list. On the CLI, `--or` starts the next alternative; flags before the first `--or` form alternative 1. With `--policy`, `--or` is a usage error; a flag overrides that key in the file's single policy, or in every alternative of a longer file, where `--name` is a usage error. A file with both top-level keys and `[[alternative]]` tables is a usage error.

**Colour** (#189, ADR-0002 decision 3). The target is a setting (`color_space`, default `srgb`); the input's colour description never is. HDR input reaches an SDR target through the default mapping with no key at all, and every result carries the decoder's account of what it did (unverified; only the output's `color_space` is checked):

```console
$ opencdr disarm hdr-pq.png -o clean.webp --kind image
note[color]: decoder reports rec2100-pq to srgb, tone mapped with bt2408, gamut mapped with desaturate
$ opencdr disarm hdr-pq.png -o clean.webp --kind image --tone-mapping none          # exit 3
error[output-not-available]: HDR input to an SDR target needs tone mapping; tone_mapping = none refuses it
  key: tone_mapping  allowed: [bt2408, reinhard, clip]
  change: remove --tone-mapping none (the default is bt2408), or --tone-mapping reinhard or clip
$ opencdr disarm odd-profile.jpg -o clean.webp --kind image                         # exit 3
error[unsupported-color]: the input declares a colour description OpenCDR does not convert
  change: re-export as sRGB or Display P3
```

Python reads `result.source_color_space` (`"srgb"`, or `None` when pages differ), `result.source_color_assumed` (`True` for an untagged input read as sRGB), `result.tone_mapping_applied` (`"bt2408"` or `None`) and `result.gamut_mapping_applied` (`"desaturate"` or `None`); Node the same in camelCase (`null` when absent); Rust `Option<ColorSpace>`, `bool`, `Option<ToneMapping>` and `Option<GamutMapping>` (a result never holds `ToneMapping::None`, which only means "refuse" in a policy). The CLI prints one `note[color]` line on stderr unless the source declared exactly the target and nothing was applied (each clause only when its field is set; `assumed` and `pages differ` are said); the libraries print nothing. The source peak (1000 nits) and SDR white (100 nits) are fixed constants, documented, not keys. An embedded ICC profile is accepted only when its length and SHA-256 equal one of the pinned allow-list's 23 entries (sRGB, Display P3, Adobe RGB (1998) and Rec.2020 profiles; the mobile sRGB and Display P3 entries are those the skcms repository documents as embedded by Android and iOS camera applications). OpenCDR matches a profile's bytes, never its name, and parses no ICC profile, so a photo tagged sRGB is still refused as `unsupported-color` when its profile is not on the list: the 3,144-byte HP/Microsoft profile (`sRGB IEC61966-2.1`) has no pinned hash yet (Q14, §11). Such a photo goes through once its embedded profile is removed (it then reads as sRGB, reported as `source_color_assumed`; only right when the photo really is sRGB) or once it is re-exported with a listed profile; a re-export that keeps the same profile is refused again.

**Usage errors versus rejections.** Anything wrong with the policy itself (an unknown key or value, an alternative without `kind` (the error names `image`, `pages`, `animation`), an empty `input_formats` or one naming a format this build does not decode for that kind, a malformed size, `--or` with `--policy`, duplicate names, more than 8 alternatives, `quality` or `lossless` set explicitly with an output they do not apply to, `quality` with `lossless = true`, `max_output_bytes` above 4 GiB with a TIFF output (Q16), `metadata = "keep"` or `"external"` without `metadata_groups`, `metadata_groups` with `metadata = "none"`, an empty or repeated group, `--metadata external` without `--metadata-out FILE` or the reverse) is a usage error: CLI exit `2`; Python and Node raise one typed `UsageError` (`code: "usage"`, `key`, `valid`), and in Rust every builder chain ends in `.build()`, which returns `Result<Policy, UsageError>` (as do the parsers), so `disarm` only ever sees a valid policy; same vocabulary as `Rejected`, before any input is read. The criterion: a key that has no meaning for the chosen output (`quality` with PNG), or a combination of keys invalid whatever the output (a colour space whose minimum depth exceeds `bit_depth`, once such a row is enabled), is a usage error; a value the chosen output cannot carry (`bit_depth = 16` or `channels = "gray"` with WebP, or a `kind` it cannot hold, such as `kind = "pages"` with WebP) is a rejection, `output-not-available` (owner, #125), so that in a list it is one alternative's reason and not a failure of the whole list. One stated exception, Q16: the TIFF size ceiling is known at policy load, so a `max_output_bytes` above 4 GiB with a TIFF output is a usage error, while a value between the ceiling and 4 GiB is clipped to the ceiling, not rejected; a `max_dimensions` above a target's side limit stays a fit into the smaller box, never an error (Q15). `valid` lists in usage errors name only enabled values; reserved ones are reported as "reserved until enabled by an ADR".

**The result** is the same shape on every host: Rust `Result<Disarmed, Rejected>`, Python and Node a tagged object (`status: "disarmed" | "rejected"`), never a bare exception or a message string; only a usage error raises (below).

| Type | Fields |
|---|---|
| `Disarmed` | `bytes`, `format`, `encoder` (id and version, e.g. `webp-lossy 0.2.0`), `pages` (one `{width, height, frames}` per page, from the verified headers), `matched` (`position`, 1-based, and `name`), `fitted` and `background_applied` (bools reported by the decoder, not verified: they describe what an honest decoder did), `color_space` (the output's, from the verified headers), `source_color_space`, `source_color_assumed`, `tone_mapping_applied` and `gamut_mapping_applied` (the decoder's own account, unverified, #189: ADR-0002 decision 3; absent values are `None`/`null`), `metadata` (typed fields, only with `metadata = "external"`) |
| `Rejected` | `code` (stable), `key` (the setting that changes it, or none), `limit` (its scalar value, or none), `allowed` (for `output-not-available`: the values that would succeed, i.e. `output_format` values for every key but `tone_mapping`, and `tone_mapping` values for it; else empty), `input_format` (on every rejection after identification: the format named by the identify guest, e.g. `heic`, or `raw` when the TIFF decoder's status `11` refuses it; else none), `reasons` (empty, except for `no-alternative-accepted`: one `{position, name, code, key, limit, allowed}` per alternative in order) |

**Policy keys** (OD-12, #125): identical on the CLI, in `policy.toml`, Python (`snake_case`), Node (`camelCase`) and Rust (builder methods), parsed once in Rust (`Policy::from_pairs` in `opencdr-policy`; `Policy::from_toml` and `Alternatives::from_toml` in `opencdr-policy-file`, §4.9); bindings never translate key by key. Flags override the file; an unknown key or value is `error[usage]`, exit `2`, naming the valid ones. A key conflicts with another only when both are set explicitly, and the `output_format` a `kind` implies counts as explicit (`quality` or `lossless` with `kind = "pages"` is a usage error); other defaults never conflict.

| Key | CLI flag | Default | Values | Rejection it can cause |
|---|---|---|---|---|
| `name` | `--name` | the 1-based position, as text | text, unique in the list (effective names) | none |
| `kind` | `--kind` | none: required in every alternative (usage error naming the valid kinds) | `image` (exactly one still image), `pages` (one or more pages, each fitted separately; multi-page output), `animation` (one or more frames, each fitted to the box; animated output); later kinds by ADR | `kind-not-allowed`, `pages-not-allowed`, `animation-not-allowed` (`key: kind`); `output-not-available` (`key: output_format`) when the output cannot hold the kind |
| `input_formats` | `--input-formats` | every format this build decodes for the kind (M1: all six, for every kind) | a non-empty set of `png`, `jpeg`, `gif`, `webp`, `bmp`, `tiff` (CLI: comma-separated) | `format-not-allowed` |
| `max_dimensions` | `--max-dimensions` | generated | `WxH`, the box each page is fitted to; never more than the target's maximum side (16,383 lossy WebP, 16,384 lossless WebP; 65,535 otherwise; #209, Q15) | `dimensions-exceeded` (only with `oversize = "reject"`) |
| `max_pixels` | `--max-pixels` | generated | output pixels of one page (every frame of a page has its size) | `pixels-exceeded` (only with `oversize = "reject"`) |
| `oversize` | `--oversize` | `fit` | `fit`, `reject` | `dimensions-exceeded`, `pixels-exceeded` |
| `channels` | `--channels` | `auto` | `auto` (the source's alpha if any and the target holds alpha, else RGB: with `jpeg` always RGB, alpha composited onto `background`), `gray`, `gray-alpha`, `rgb`, `rgba` | `output-not-available` (`gray`, `gray-alpha` with WebP; `rgba`, `gray-alpha` with JPEG) |
| `bit_depth` | `--bit-depth` | `8` | `8`, `16` (the reserved HDR and wide-gamut rows will need `16`) | `output-not-available` (16 with WebP or JPEG; with PNG or TIFF until its 16-bit decode test passes, ADR-0002 decision 7) |
| `color_space` | `--color-space` | `srgb` | `srgb`, `display-p3` (enabled); reserved until an ADR enables them: `adobe-rgb` (no `cICP` code; needs an ICC-writing target), `rec2020`, `rec2100-pq`, `rec2100-hlg`, `linear-srgb`, `linear-rec2020` (16-bit PNG only); a reserved name is a usage error naming the enabled ones | `output-not-available` when the target cannot carry it (none in M1: every target carries both enabled rows) |
| `tone_mapping` | `--tone-mapping` | `bt2408` | `bt2408`, `reinhard`, `clip`, `none` (refuses; it never skips the mapping); applies only to an HDR (PQ or HLG) source with an SDR target, every M1 target; ignored for an SDR source | `output-not-available` (`key: tone_mapping`, `allowed: [bt2408, reinhard, clip]`) under `none` for an HDR source with an SDR target |
| `background` | `--background` | `#ffffff` | `#RRGGBB`, used when `channels` has no alpha and the source declares alpha; `reject` refuses instead (owner decision Q8) | `alpha-not-allowed` |
| `metadata` | `--metadata` | `none` | `none`, `keep`, `external` (`keep` and `external` need `metadata_groups`; CLI: `external` requires `--metadata-out fields.json`, and `--metadata-out` requires `external`; stdout never carries metadata) | none |
| `metadata_groups` | `--metadata-groups` | empty; `keep` and `external` need a list (without one, usage error `key: metadata_groups`, `valid: camera, lens, author, capture-time, exposure, gps`); with `metadata = "none"`, a `metadata_groups` list is a usage error | a comma list, each group once: `camera` (make, model), `lens` (model), `author` (artist, copyright, description), `capture-time` (time, UTC offset), `exposure` (exposure time, f-number, ISO, focal length), `gps` (position, altitude); Python `metadata_groups={"camera", "gps"}`, Node `metadataGroups: ["camera", "gps"]`, Rust `.metadata_groups([MetaGroup::Camera, MetaGroup::Gps])`; `keep` writes only the named groups: the groups choose which metadata fields the verifier admits and the encoder writes | none; a decoder field outside the admitted fields is `invalid-ir` |
| `output_format` | `--output-format` | by kind: `image` → `webp` (lossy), `pages` → `tiff`, `animation` → `webp` (animated) | `webp`, `png`, `jpeg` (#189; still, 8-bit `gray` or `rgb`, after its trust gate), `tiff` | `output-not-available` (also when it cannot hold the kind: `webp`, `png` or `jpeg` for `pages`, `tiff` or `jpeg` for `animation`; any target whose encoder has not passed its trust gate, ADR-0002 decision 7, `allowed` empty) |
| `quality` | `--quality` | `70` for lossy WebP, `75` for JPEG (IJG scale) | `1`–`100`; lossy WebP and JPEG; scales are encoder-specific, so `Disarmed.encoder` names the encoder | usage error if set explicitly with `png`, `tiff` or `lossless` |
| `lossless` | `--lossless` | `false` | WebP only | usage error if set explicitly with `png`, `jpeg` or `tiff` |
| `max_input_bytes` | `--max-input-bytes` | generated | size with unit | `input-bytes-exceeded` |
| `max_ir_bytes` | `--max-ir-bytes` | generated | size with unit; bounds pages and frames too | `ir-bytes-exceeded` |
| `max_output_bytes` | `--max-output-bytes` | generated | size with unit; with a TIFF output (explicit, or implied by `kind = "pages"`) a value above 4 GiB is a usage error naming the key and the maximum, and a TIFF target applies at most 4 GiB − 1 MiB, 4,293,918,720 (classic TIFF; #209, Q16 decided) | `output-bytes-exceeded` (at the ceiling the reason says "classic TIFF ceiling", `limit` is the applied value, and the change is another `--output-format`) |
| `max_memory` | `--max-memory` | generated, **per VM** | size with unit | `memory-exceeded` |
| `max_fuel` | `--max-fuel` | generated, per VM | CPU units, not seconds | `fuel-exceeded` |
| `max_time` | `--max-time` | generated | wall-clock backstop per attempt | `time-exceeded` |

There is no `max_frames`, no `max_pages` and no pixel total over frames or pages (OD-7, #125): fuel, `max_ir_bytes` and `max_output_bytes` bound them. Defaults are generated from the resource model (§6), never typed in. A process needs at most `4 × max_memory + max_input_bytes + max_output_bytes + 8 + 524_288` bytes per document in flight, with the largest alternative's values (four VMs: identify, decoder, verifier, encoder; the verifier and identify VMs are far smaller; attempts run one after another). `opencdr budget image 4000x3000 [--format jpeg] [--policy policy.toml]` (every input format when `--format` is absent) prints per-VM memory, fuel, IR bytes and a measured seconds estimate from the same model as the generated page `docs/reference/resources.md`, per alternative and the worst-case sum.

**Rejections** say what, why and what to change, never input bytes or wasmtime's error text:

| Code | Means | `change:` line |
|---|---|---|
| `kind-not-allowed` | the identified format cannot be read as the alternative's `kind` (`key: kind`; none in M1, where every decodable format is a raster image; in M2, a PDF under `kind = "image"`) | `--kind <a kind that format can be read as>`, e.g. `--kind pages` |
| `format-not-allowed` | the identified format is not in `input_formats` (`key: input_formats`), checked right after identification, before any decoder | add it: `--input-formats <list>,<format>` |
| `unknown-format` | the identify guest matched no format it knows | the supported list |
| `unsupported-format` | recognised, but OpenCDR has no decoder for it (HEIC, HEIF, AVIF, JPEG 2000, SVG, recognised by signature, best effort); `input_format` names it | for HEIC, HEIF and AVIF, the iPhone route: for new photos, Settings > Camera > Formats > Most Compatible captures JPEG; an existing HEIC must be exported as JPEG or PNG; for JPEG 2000 and SVG, a format this build decodes (`png`, `jpeg`, `gif`, `webp`, `bmp`, `tiff`); no OpenCDR setting changes this |
| `unsupported-format` | camera RAW, recognised by vendor magic (CR2, CRW, CR3, ORF, RW2, RAF, MRW, X3F) or by the TIFF decoder's status `11` (`input_format: raw`, §4.3) | a JPEG or PNG export of the photo; RAW files are not accepted in any format; no OpenCDR setting changes this |
| `unsupported-input` | a supported format using a feature outside the safe subset (e.g. JPEG-in-TIFF) | send baseline TIFF (uncompressed, LZW or Deflate), not JPEG-in-TIFF or another TIFF feature |
| `unsupported-color` | the input declares a colour description outside the accepted set: an ICC profile not on the allow-list, a `cICP` tuple outside the accept table (unknown code, narrow range, or `2` in one field), other `gAMA`/`cHRM` (ADR-0002 decision 3, #195); no `key`, fixed text, never profile bytes | re-export as sRGB or Display P3 |
| `malformed-input` | recognised format, broken structure | none: the file is broken |
| `memory-type-refused` (owner decision, #217) | a guest module declares a memory the host does not admit (shared, 64-bit or module-defined), refused at instantiation on every host before it runs; not caused by the input bytes; no `key`, ends the document as `Rejected` | none; report the OpenCDR version |
| `dimensions-exceeded`, `pixels-exceeded` | a page over the cap under `oversize = "reject"`; `limit` is the side that applied, and the reason names its source when it is a target's side limit ("lossy WebP side limit") | `--oversize fit`, or a larger `--max-dimensions` (`--max-pixels` for `pixels-exceeded`) when no target side limit applied; when one did, `--oversize fit` or another `--output-format`, never a larger box |
| `pages-not-allowed` | multi-page input and `kind` is not `pages` (`key: kind`), found from the header | `--kind pages` with a multi-page output (its default is TIFF, once the TIFF writer passes its gate) |
| `animation-not-allowed` | animated input and `kind` is not `animation` (`key: kind`), found from the header | `--kind animation` |
| `alpha-not-allowed` (owner decision Q8) | the source declares alpha, `channels` has none, `background = "reject"` | `--background #RRGGBB` or `--channels rgba` |
| `*-bytes-exceeded`, `memory-exceeded`, `fuel-exceeded`, `time-exceeded` | a resource cap | the key and a larger value |
| `output-not-available` | the target cannot hold the request; `key` names it (`bit_depth`, `channels`, `color_space`, `tone_mapping`, `output_format`; `output_format` also when it cannot hold the `kind`) and `allowed` lists the `output_format` values enabled in this build that can (empty when none is, e.g. TIFF before its trust gate); for `key: tone_mapping` (HDR source, SDR target, `tone_mapping = "none"`), `allowed` lists the `tone_mapping` values that would succeed, default first: `[bt2408, reinhard, clip]` | the key, or one of the `allowed` values; with `allowed` empty: none in this release |
| `no-alternative-accepted` | every alternative of a list of two or more refused | one `reasons` line per alternative, each with its own change |
| `invalid-ir` | the verifier refused the decoder's output | report the input's format and size |
| `internal-error` | a fault in the encoder or host core | report the input's format and size |

CLI exits: `0` disarmed, `2` usage, `3` rejected (every code but `internal-error`), `4` internal-error. `--version`, `help`, `NO_COLOR` and per-stream TTY rules as in the charter.

## 2. Goals and non-goals

Goals: the smallest guest ABI that runs one set of WASM modules on all hosts (OD-2); an IR that holds only what WebP, PNG, JPEG and TIFF output need, in the layout the developer chose; decode at target size (OD-6), page by page; ordered alternatives without the verifier knowing them; a verifier contract a pure-Lean implementation can meet (OD-3, ADR-0004); resource formulas the measurement test can hold to. Non-goals: decoding HEIC, HEIF, AVIF, vendor-magic camera RAW (CR2, CRW, CR3, ORF, RW2, RAF, MRW, X3F), JPEG 2000 or SVG (recognised by signature, best effort, and refused, §4.3), or TIFF-based camera RAW such as DNG or NEF (refused by the TIFF decoder from its RAW markers in IFD0 or its 8 SubIFDs, best effort, §4.3), PDF and fonts (reserved, §4.8), content integrity, detecting anything.

## 3. Requirements

- **R1** Every guest imports at most `opencdr.read` and `opencdr.write`, exactly as §4.2; the host refuses any module with another import, a shared or 64-bit memory, or a memory the module defines itself, more than one memory, or a start function.
- **R2** Every import argument is a `u64`; the host checks every range in `u64` without overflow before any write, copy, fuel debit or cursor change, and refuses with `-1`.
- **R3** After a refusal the document's outcome is fixed and the instance is poisoned.
- **R4** The identify guest names the format; the host refuses `unknown-format`, `unsupported-format` (HEIC, HEIF, AVIF, vendor-magic camera RAW, JPEG 2000, SVG, recognised by signature, best effort, naming the format; §4.3 lists what is not recognised), `kind-not-allowed` or `format-not-allowed`, in that order, before any decoder is instantiated; no decoder of a format outside the alternative's `input_formats` is ever instantiated, whatever the identify guest returns; the TIFF decoder refuses TIFF-based camera RAW as `unsupported-format` (`raw`) before any IR.
- **R5** Every frame crosses the verifier before the encoder can read it; the encoder reads the host's copy, never decoder memory.
- **R6** The IR v1 frame set and rules are exactly §4.4–§4.7.
- **R7** Each page's output dimensions never exceed `max_dimensions`, and each page's `width × height` never exceeds `max_pixels`; both are verifier rules. There is no total over frames or pages.
- **R8** Resampling is integer-only; outcome and output bytes are identical on Rust, Python, Node and the CLI, and across runs.
- **R9** Metadata text satisfies §4.7 on every output path (file and typed return).
- **R10** Every VM (identify, decoder, verifier, encoder) runs under its memory cap, fuel budget and the document deadline; each exhaustion is its own typed rejection, identical in shape on every host.
- **R11** Every format ships a resource model (§6) holding `measured <= model <= 1.25 × measured`.
- **R12** No input byte, metadata value, file name or runtime error text appears in a rejection.
- **R13** A multi-page or animated input is either written whole (every page, every frame) or refused with a typed rejection; no page or frame is ever dropped. More than one page reaches the encoder only under `kind = "pages"`, more than one frame per page only under `kind = "animation"` (verifier rules, from the derived flags); an output that cannot hold the kind is refused before any decoder runs.
- **R14** The output layout (channels × depth) and colour space are exactly the policy's (`channels = auto`: the alpha twin is also accepted; a verifier rule); a request the target cannot represent is `output-not-available` naming the key and the values that would succeed; every colour-description read, match and conversion runs in the decoder VM, and the host never parses a profile. An unknown `tone_mapping` or a reserved `color_space` is a usage error naming the valid values, before any input is read. Honest decoder (samples are opaque to the verifier): an HDR source with an SDR target is tone mapped with the policy's `tone_mapping` (default `bt2408`), or under `none` refused as `output-not-available` (`key: tone_mapping`, `allowed: [bt2408, reinhard, clip]`) (ADR-0002 decision 3).
- **R17** Every `Disarmed` reports `color_space` (from the verified headers; the only wall-checked colour field), and the decoder-reported `source_color_space`, `source_color_assumed`, `tone_mapping_applied` and `gamut_mapping_applied`, with the same names and values on every host; the host refuses a report that contradicts the policy (`invalid-ir`). The report's source field is its own enumeration, not the IR colour-space code space. Conversion and tone mapping are integer-only; for an honest decoder, output is byte-identical on every host and within 1 code at 8 bits of the double-precision reference on the pinned grids.
- **R18** Honest decoder: a source is accepted only through the closed `cICP` table, the pinned ICC allow-list (a listed length, then the SHA-256 of the bytes read, hashed once; #228), an `sRGB` declaration, sRGB-like `gAMA`/`cHRM`, or no colour information (read as sRGB, `source_color_assumed`); anything else is `unsupported-color` before any IR. Whatever the decoder: the rejection text is fixed with no input byte, and the output carries no ICC structure, profile name or input-chosen colour description (the encoder writes a constant generated from the verified code). No profile is copied whole, inflated or read past the longest listed length (60,960 B today).
- **R15** A list of alternatives runs each attempt as a separate pipeline with its own limits and verifier parameters; the first `Disarmed` wins and names its alternative; otherwise one `no-alternative-accepted` lists one reason per alternative. The outcome is identical on every host and across runs.
- **R16** No encoder allocates from a declared page or frame count; a lying count of 2³²−1 ends as `ir-bytes-exceeded` at the cap (or `invalid-ir` if the stream stops with the count unmet), with encoder memory independent of the declared count and no output released.

## 4. Architecture

### 4.1 Pipeline, lockstep and composition root

```mermaid
sequenceDiagram
  participant H as host core
  participant I as identify VM
  participant D as decoder VM
  participant V as verifier VM
  participant E as encoder VM
  H->>I: opencdr_identify(input_len)
  I-->>H: format id (or 0)
  Note over H: format table → kind? input_formats?
  H->>D: opencdr_decode(input_len, box, max_pixels, options)
  loop one frame at a time (lockstep)
    D->>H: write(ptr, len)
    H->>V: window = params | state | frame prefix; opencdr_verify_step(len)
    V-->>H: 0 and the next state
    H->>E: resumes E's pending read with this frame
    E->>H: write(output bytes) … then read(next offset)
    H-->>D: write returns len
  end
  H->>V: opencdr_verify_end()
  H-->>H: Disarmed iff all four conditions of §4.2 hold
```

**Alternatives** (ADR-0001 decision 11). The diagram is one attempt. `Host::disarm(&self, input, &Alternatives)` walks the list in order; for alternative `i` it first looks for a refusal it already knows, in this order: `input-bytes-exceeded`; from the identify run (the format id is computed once, lazily and policy-free, then mapped per alternative by one pure function in `opencdr-policy`: `unknown-format`, `unsupported-format`, `kind-not-allowed`, `format-not-allowed`); from the policy alone, after the identification refusals so a recognised-unsupported input is named in every reason (`output-not-available` for `bit_depth`, `channels`, or an `output_format` that cannot hold the `kind`); or from a refusal status an earlier attempt's decoder returned (status `5` animated: every later alternative whose `kind` is not `animation` is skipped as `animation-not-allowed`; status `7` multi-page: every later one whose `kind` is not `pages`, as `pages-not-allowed`; status `11` camera RAW is policy-free and fixed by the file, so every later alternative is skipped as `unsupported-format`, whatever its `kind`; status `12`, an unsupported colour description, likewise skips every later alternative as `unsupported-color`, #189). Otherwise it runs the attempt above with alternative `i`'s `VerifierParams`, decoder options and budgets, and drops every VM before the next attempt. The first `Disarmed` returns with `matched`; after the last refusal the host returns that refusal (list of one) or `no-alternative-accepted` with every reason in order. Facts never come from guest memory, only from status codes, and they only skip; only a status the attempt's own flags exclude is a skip source (`5` or `7` with its bit set is `invalid-ir`). A compromised decoder can therefore discard later alternatives of the other kinds (with `11` or `12`, every later one) and steer the choice among the developer's own alternatives, never relax one.

**Lockstep.** Exactly one VM runs at any time. The decoder's `write` returns only after the encoder has consumed that frame and asked for the next one (or returned). The order of every event is therefore fixed by the data, so the outcome and the first failure are deterministic, and the host holds exactly one frame: the verifier's input and the encoder's window are the same host copy. Decoder and encoder each run to completion on their own stack; lockstep is implemented with two threads and rendezvous handoffs, or with wasmtime fibers (observable behaviour identical; the implementer chooses).

**Close rule.** A guard on each side closes the handoff on every exit (return, trap, refusal, poison). The first failure is the outcome; the other side is woken and its result discarded. If the decoder returns `0` without `End`, the host records **peer closed before End** (`invalid-ir`; a non-zero decoder status, or a failure recorded earlier, keeps its own code) and the encoder's pending `read` traps without being classified (it never sees `0`, which would encode a truncated stream). If the encoder ends first, its own status or record is the outcome (`output-not-available`, `output-bytes-exceeded`, `internal-error`) and the decoder's next `write` returns `-1` and poisons without adding a record. Every wait is bounded by the document deadline (`max_time`), which also covers host-side blocking that the epoch cannot interrupt.

**Composition root.** `opencdr_host::Host::new(HostConfig)` is the only constructor: it builds the wasmtime `Engine` (§6.1), compiles the hash-pinned modules once, runs the load check, and starts the epoch ticker thread, joined in `Drop`. `Host::disarm(&self, input, &Alternatives)` (a `&Policy` converts to a list of one) creates fresh stores, instances and host buffers per attempt. The Rust crate and CLI call it directly; the Node addon holds a `Host` in a class instance and runs `disarm` off the JS thread; the Python extension holds it in a `#[pyclass]` and releases the GIL (Q1). The convenience `disarm(data, policy)` on every host constructs a `Host` for that call and drops it (documented cost: module compilation); services construct one `Host` and reuse it. Nothing is created at import: no `OnceLock`, no static engine, no import-time ticker. Only the CLI `main` and binding constructors read the environment.

### 4.2 Guest ABI v1

Module `opencdr`; `u64` arguments are `i64` reinterpreted as unsigned.

| Import | Signature | Decoder | Encoder | Identify |
|---|---|---|---|---|
| `read(offset, ptr, len)` | `(i64, i64, i64) -> i64` | input bytes at `offset` | the verified IR stream at `offset` | input bytes, only `[0, 256)` |
| `write(ptr, len)` | `(i64, i64) -> i64` | exactly one IR frame | output bytes, appended | not imported |

| Export | Signature | Role |
|---|---|---|
| `memory` | one 32-bit, non-shared memory | every guest |
| `opencdr_identify(input_len)` | `(i64) -> i32` | identify: a format id, `0` = unknown |
| `opencdr_decode(input_len, max_width, max_height, max_pixels, options)` | `(i64, i32, i32, i64, i64) -> i32` | decoder status |
| `opencdr_encode(quality, options)` | `(i32, i64) -> i32` | encoder status |

**Guest contract.**

| Call | Returns | Notes |
|---|---|---|
| `read` | bytes copied, `0 <= n <= len`; short counts are normal; `0` = end of input (decoder, identify) or end of the IR stream after `End` (encoder) | the guest owns the buffer at `ptr`; nothing is allocated for it by the host |
| `write` | `len` on success | decoder: one complete frame per call; encoder: any chunk |
| either | `-1` = refused | the guest should return at once; the outcome is already fixed and later imports trap |
| decoder status | `0` done; `1` malformed-input; `2` unsupported-input; `3` dimensions-exceeded; `4` pixels-exceeded; `5` animated input refused; `6` internal-error (unknown option bit); `7` multi-page input refused; `8` alpha refused (`background = "reject"`); `9` done, background applied; `10` HDR source with an SDR target under `tone_mapping = "none"`; `11` camera RAW refused (valid from the TIFF decoder only, §4.3); `12` unsupported colour description (#189); success with a colour report: the low byte `0` or `9`, plus the report word below | `5`, `7`, `10` and `12` are returned after the pre-scan and before any IR (`5` and `7` only when the alternative's `kind` is not `animation`, or not `pages`); `12` comes after `1` and `11` and before `2`–`10`, as it does not depend on the policy |
| encoder status | `0` done; `1` output-not-available; `2` the target's own size ceiling would be passed (#209; TIFF only: a page's planned offsets go past 4 GiB − 1 MiB before the host has seen those bytes); `6` internal-error | the host maps `2` to `output-bytes-exceeded` (`key: max_output_bytes`, `limit` = the value applied), and to `internal-error` for any target other than TIFF |
| identify | a format id from the generated table, else `0` | the host refuses an id outside the table as `unknown-format`, a row without a decoder as `unsupported-format` |

`options` (decoder): bits 0–15 are exactly the verifier's `flags` below (bit 0 animation permitted, bits 1–2 metadata `0` none, `1` keep, `2` external; bit 3 pages permitted; bit 4 alpha optional; bits 8–15 layout code), one encoding owned by `opencdr-ir`; bits 16–31 colour-space code (as wide as `VerifierParams.color_space`); bit 32 oversize reject; bit 33 background reject; bits 34–36 the tone-mapping code (#189: `0` none, `1` bt2408, `2` reinhard, `3` clip; `4`–`7` are unknown, status `6`); bits 37–39 zero; bits 40–63 the background colour `0xRRGGBB` (16-bit layouts use `v × 257`).

**Colour report word** (#189, ADR-0002 decision 3): a successful decoder returns `base | source << 8 | mapping << 16 | gamut << 20`, with `base` `0` or `9`; `source` is the report's own `SourceColour` enumeration (in `opencdr-colour`, with the mapping and gamut codes, so decoders and the status table in `opencdr-policy` share one encoding), not the IR colour-space code space: `0` no colour information (sRGB, `source_color_assumed`), `1` sRGB, `2` Display P3, `3` Adobe RGB, `4` Rec.2020, `5` Rec.2100 PQ, `6` Rec.2100 HLG, `255` pages differ (`source_color_space` absent); `mapping` the tone-mapping code applied (`0` none); `gamut` `0` none, `1` `desaturate` changed at least one sample; bits 24–31 zero, the sign bit included (a negative status is `internal-error`). A plain `0` therefore means "done, no colour information, nothing converted". The host checks the word after the verifier's `End` and before building the result, with the status table: an unassigned value in any field is `internal-error`; a report that contradicts the policy is `invalid-ir`: `mapping` neither `0` nor the policy's code, `mapping ≠ 0` with an SDR `source` (`0`–`4`), `mapping = 0` with an HDR `source` (`5`, `6`) and an SDR target, or `gamut ≠ 0` when the source row equals the target row (`0` counts as sRGB). Under `255` only the first rule applies. The report is otherwise the decoder's own account. "Permitted" is derived from the alternative's `kind` (#126): bit 3 exactly when `kind = "pages"`, bit 0 exactly when `kind = "animation"`; precheck (a) has already refused an `output_format` that cannot hold the kind (the capability table of ADR-0002 decision 6), so a decoder never emits what the encoder cannot hold. One constructor in `opencdr-policy` checks that pairing and builds both the flags and the decoder options from a validated alternative, so no path yields `VerifierParams` for an unchecked pair. A decoder that finds a multi-page input without bit 3, or an animated input without bit 0, returns `7` or `5` after its pre-scan, before any IR.

**Status-to-code table** (one table in `opencdr-policy`, used by every host): `1` `malformed-input`; `2` `unsupported-input`; `3` `dimensions-exceeded` (`key: max_dimensions`); `4` `pixels-exceeded` (`key: max_pixels`); `5` `animation-not-allowed` (`key: kind`), but `invalid-ir` when the attempt's flag bit 0 is set; `6` `internal-error`; `7` `pages-not-allowed` (`key: kind`), but `invalid-ir` when flag bit 3 is set; `8` `alpha-not-allowed` (`key: background`, owner decision Q8); `10` `output-not-available` (`key: tone_mapping`, `allowed: [bt2408, reinhard, clip]`), but `invalid-ir` when the attempt's tone-mapping code is not `0`; `11` `unsupported-format` (`input_format: raw`; distinct from `2`) from the TIFF decoder, `internal-error` from any other decoder; `12` `unsupported-color` (no `key`; policy-free, so like `11` it skips every later alternative); a low byte `0` or `9` with a valid report word is success (`9` sets `background_applied`; the word fills the colour report); any other value is `internal-error`. **Wall-enforced versus decoder courtesies**: layout, colour space, page and frame permissions (from `kind`), sides and per-page pixels are verifier rules, true even of a compromised decoder (`input_formats` is a host rule on the identify result: it picks which decoder may run, true even of a compromised identify guest, and does not constrain a decoder that runs); `oversize = "reject"`, `background = "reject"`, `tone_mapping` (which mapping, or `none`), source colour acceptance, and the `fitted`, `background_applied`, `source_color_space`, `tone_mapping_applied` and `gamut_mapping_applied` reports hold only for an honest decoder, since samples are opaque to the verifier. Encoder: bit 0 lossless; bit 1 write metadata. Every other bit is zero.

**The checked import**, one implementation in the host core, in this order:

1. Ranges in `u64`, checked arithmetic: `ptr + len <= memory.len()`, re-reading the memory length at this call (never cached across a call or a `memory.grow`); a zero `len` with `ptr > memory.len()` is refused. `read` also checks `offset + len` without overflow; an `offset >= input_len` (decoder, identify) copies nothing and returns `0`.
2. Role caps: identify `offset + len <= 256`; decoder `write`: `len >= 8`, `len <= max_ir_frame_bytes`, cumulative `<= max_ir_bytes`; encoder `write`: cumulative `<= max_output_bytes`; encoder `read`: `offset` inside the current frame window.
3. Fuel debit from the caller's store: `fuel_per_import_call + fuel_per_import_byte × n`, saturating, with `fuel_per_import_call > 0` so empty calls are not free; too little fuel traps (`fuel-exceeded`).
4. Copy into, or out of, one host buffer. For decoder `write`: the verifier reads the first `min(len, 4096)` bytes of that buffer, and the encoder reads the same buffer; decoder memory is never read twice.
5. Return the count.

A refusal in step 1 or 2 records the typed reason, returns `-1`, sets the store's fuel to `0` (the guest traps at its next fuel check), and poisons the instance: every later import traps and no export is called again (OD-10). A guest that returns status `0` after a refusal is still `Rejected`.

**Disarmed** iff the decoder returned `0` or `9`, the encoder returned `0`, `opencdr_verify_end` returned `0`, and no refusal was recorded. Otherwise the outcome is the first recorded failure in lockstep (data) order; at one point of that order, the host's own records (fuel trap, epoch trap, limiter refused growth, import refusal), then the verifier's code (`invalid-ir`), then the guest status. A trap with no host record maps to `malformed-input` (identify, decoder), `invalid-ir` (verifier: an input-triggered trap is not a fault of trusted code) or `internal-error` (encoder). The host never reads a code from guest memory and never forwards a runtime error's text.

**Encoder read window.** The encoder reads the verified IR as one byte stream by absolute offset. The current frame is `[s, e)`: `offset < s` is refused (no rewind); `offset == e` blocks for the next accepted frame (lockstep handoff); reads are clipped at `e`; `0` after `End`.

**Verifier module** (OD-3; any language, pure Lean preferred). Zero imports; one memory whose minimum equals its maximum (`<= 1 MiB`); no state between calls: it is a pure step function, and the host round-trips its state record.

| Export | Signature | Meaning |
|---|---|---|
| `opencdr_window()` | `() -> i32` | offset of the window `params (24) | state (64) | frame (4096)`; the host checks it fits the memory once per instance |
| `opencdr_verify_step(frame_len)` | `(i64) -> i32` | reads params, state and `min(frame_len, 4096)` frame bytes, never beyond; on `0` writes the next state |
| `opencdr_verify_end()` | `() -> i32` | `0` iff the state is complete (`End` seen, every declared count met) |

`VerifierParams` v1 (24 bytes, owned by `opencdr-ir`, one per attempt): `ir_version u16`, `kind u16`, `max_width u32`, `max_height u32`, `color_space u16`, `flags u16`, `max_pixels u64` (per page: `width × height <= max_pixels`, no total). `flags`: bit 0 animation permitted; bits 1–2 metadata mode; bit 3 pages permitted; bit 4 alpha optional (`channels = "auto"`: the layout's alpha twin, code + 1, is also accepted; valid only with layout `1` RGB8 or `5` RGB16); bits 5–7 zero; bits 8–15 the policy's layout code (`1..=8`). Every step re-checks them (`ir_version = 1`, sides `<= 65_535`, layout code in the table, bit 4 only with an RGB layout, unknown bits zero). The initial state is 64 zero bytes; the host never interprets it. Text rules need no state across calls, because a `Meta` frame is always seen whole. State v1 (40 bytes used, the rest zero):

| Field | Type | Field | Type |
|---|---|---|---|
| `phase` (expect Begin, first ImageHeader, Meta, FrameStart, Rows, later ImageHeader or End; done) | `u8` | `layout` (the first header's, which every later header repeats) | `u8` |
| `last_meta_field` | `u16` | `width`, `height` (current page) | `u32` each |
| `frame_count`, `frames_done` (current page) | `u32` each | `meta_count`, `meta_done` | `u32` each |
| `rows_done` (current frame) | `u32` | `page_count`, `pages_done` | `u32` each |

Only a literal `0` accepts; any other code or an unrecorded trap is `invalid-ir`; fuel and deadline exhaustion of the verifier store are host records (`fuel-exceeded`, `time-exceeded`) like any VM's. The verifier gets a fresh instance per document, a constant fuel budget per call and the document deadline. Every quantity the verifier converts to an unbounded integer is below 2³¹ (sides, band bytes, text lengths); totals stay `u64` and are only compared (`lean-ir-proofs.md`, wasm32 bignum trap). Per-call heap use must return to its starting point; that relies on runtime frees the Lean spike did not measure, so a 2²⁰-frame stress test asserting a constant high-water mark is a slice-1 gate.

**Load check** (in `Host::new`): imports equal the role's set; exports present with these signatures; one memory, not shared, 32-bit; at most one table; no start function; the engine refuses every proposal not enabled in §6.1; the verifier and identify modules contain no bulk-memory or table-bulk instruction (ADR-0003); the check records every other module's bulk-instruction inventory for the resource page. Modules are hash-pinned in a table compiled into the host core (role, format, sha256, ABI version).

### 4.3 Identification, decoders and C-backed guests

**Identify guest** (`opencdr-guest-identify`, `no_std` on `wasm32`, built for `wasm32-unknown-unknown` with `-C target-cpu=mvp` (no bulk-memory instruction), one fixed 256 KiB memory (minimum equal to maximum), 16 KiB stack; `#![deny(unsafe_code)]`, not `forbid`, with one carve-out module, `entry.rs`, that holds the `read` import, the `#[unsafe(no_mangle)]` export and the `no_std` panic handler): reads at most 256 bytes in one forward pass with fixed work, matches signatures, returns a format id. The host maps ids through the generated format table in `opencdr-policy`, whose row gives each format its decoder (or none) and the kinds it can be read as (M1: every decodable raster format as `image`, `pages` and `animation`, since a still is one page of one frame; M2: PDF as `pages` only). For each alternative, in order: `0` or an id outside the table is `unknown-format`; a row without a decoder is `unsupported-format`; a row that cannot be read as the alternative's `kind` is `kind-not-allowed`; a format outside its `input_formats` is `format-not-allowed`; all before any decoder exists. The host applies these to the returned id, so **no decoder of a format outside `input_formats` ever runs**, even under a compromised identify guest. Each decoder module links only its own format's parser and no format-sniffing dispatcher (a `cargo tree` edge gate of slice 1), so a developer who drops `tiff` ensures that no parser for that format runs in OpenCDR. A compromised identify guest can only route the input to the decoder of another listed format; that decoder is in Z1 anyway and refuses or emits harmless IR. Short magic numbers (BMP, TIFF) only cause refusals downstream. The verifier re-checks the IR kind in `Begin` (`1`, the image IR, under every M1 policy kind).

**Recognised without a decoder** (#116, #152). The format table has six formats with kind `image` and no decoder recognised by prefix rule, by signature, best effort, through seven rules: HEIC, HEIF, AVIF, vendor-magic camera RAW (CR2, CRW, CR3, ORF, RW2, RAF, MRW, X3F), JPEG 2000 and SVG; one more id, `raw`, is reported by the TIFF decoder, not by a prefix rule. Recognition only names the refusal and is never trusted for anything else. A miss is `unknown-format`, also a refusal, so it changes only the code. A TIFF-based RAW without a vendor magic is not a miss: it is routed as TIFF, and the TIFF decoder refuses it by name (below). The identify guest applies three groups to the prefix `b[0..n)`, `n <= 256`, in this order, and the first match wins, so a polyglot always routes the same way: **(1)** offset-0 magic numbers: PNG, JPEG `FF D8 FF`, GIF, WebP (`RIFF` at 0 and `WEBP` at 8, 12 bytes; another RIFF form such as `WAVE` is not WebP), BMP `BM`, the JPEG 2000 and RAW magics below, and TIFF `II*\0`/`MM\0*`. They are pairwise disjoint except CR2 and TIFF (a CR2 is a TIFF with `CR 02` at 8), so only that pair is order-sensitive: CR2 is tested before TIFF; **(2)** an ISOBMFF `ftyp` box at offset 4 (big-endian size `>= 16` at 0), whose major brand (offset 8) and compatible brands (offset 16 up to the box end or byte 256) are read as a set; **(3)** the SVG prologue rule, only when nothing binary matched.

| `input_format` | Group | Rule over the prefix (bytes in hex or ASCII) |
|---|---|---|
| `jpeg2000` | 1 | JP2 signature box `00 00 00 0C 6A 50 20 20 0D 0A 87 0A` at 0 (JP2, JPX, JPM, JPH), or a raw codestream, SOC then SIZ, `FF 4F FF 51` at 0 |
| `cr2`, `crw`, `orf`, `rw2`, `raf`, `mrw`, `x3f` | 1 | `cr2`: `49 49 2A 00` with `43 52 02` at 8 (before TIFF); `crw`: `49 49 1A 00 00 00` with `HEAPCCDR` at 6; `orf`: `49 49 52 4F`, `49 49 53 52` or `4D 4D 4F 52`; `rw2`: `49 49 55 00`; `raf`: `FUJIFILMCCD-RAW` at 0; `mrw`: `00 4D 52 4D`; `x3f`: `FOVb` |
| `avif` | 2 | `avif` or `avis` among the brands |
| `heic` | 2 | else `heic`, `heix`, `heim`, `heis`, `hevc` or `hevx` |
| `cr3` | 2 | else `crx ` |
| `heif` | 2 | else `mif1` or `msf1` |
| `svg` | 3 | the prologue rule below |
| `raw` | none | not a prefix rule: reported by the TIFF decoder's status `11` (below) |

A JP2 file has `jP  ` at offset 4, never `ftyp`, so JPEG 2000 and the ISOBMFF rows cannot both match; a `jp2 ` brand in an `ftyp` at offset 4 matches nothing. **TIFF-based RAW without a vendor magic** (DNG, NEF, NRW, ARW, SR2, PEF, SRW, 3FR, ERF, IIQ and others) opens with a plain TIFF header and keeps its distinguishing tags (`DNGVersion`, maker notes) at offsets a prefix cannot promise, so it is routed as TIFF, not missed. The TIFF decoder's pre-scan recognises its RAW markers in IFD0 or its first 8 SubIFDs, best effort, and returns status `11`, which the host maps to `unsupported-format` with `input_format = raw` (one id, because the family is not known from a prefix and a status carries no name). A RAW whose markers lie beyond that reach is read as an ordinary TIFF (`Disarmed` or `unsupported-input`). No RAW parser runs (Q12).

**SVG prologue rule** (best-effort naming; no XML parsing: a bounded token scan, one forward pass over the prefix). From offset 0: skip one UTF-8 BOM `EF BB BF`; then repeatedly skip XML whitespace (space, tab, CR, LF), `<?xml` followed by whitespace or `?` through the first `?>` (so `<?xml-stylesheet` is not skipped and decides as "anything else"), and `<!--` through the first `-->`. The next token decides: `<svg` followed by whitespace, `>`, `/` or `:` → `svg`; `<!DOCTYPE`, whitespace, then `svg` followed by whitespace, `>` or `[` → `svg` (a doctype names the root element first); anything else, or the prefix ending first (inside a declaration or comment included) → no match. Bytes compare exactly and case-sensitively, as XML names do; no entity, attribute or namespace is read. Within 256 bytes this names a bare `<svg …>`, an `<?xml …?>` declaration followed by `<svg` or `<!DOCTYPE svg`, and the usual editor generator comment; an SVG whose prologue exceeds the 256-byte prefix (a long licence comment, many processing instructions), UTF-16 text and gzip-compressed SVGZ are `unknown-format` (Q13). HTML and other XML never match.

The host refuses every prefix match as `unsupported-format` with `input_format` from the table (and `raw` after status `11`, below), before `kind-not-allowed` and `format-not-allowed` (no `kind` or `input_formats` value makes it decodable, and `input_formats` cannot name it) and before any decoder; never as `unknown-format`. No HEIF, AV1, JPEG 2000 or RAW parser runs, and no XML parsing happens (a bounded token scan only), so no parser for those formats runs in OpenCDR. The code differs from `unsupported-input`, which a decoder returns for a supported format using a feature outside its safe subset.

**One decoder module per format**: PNG, JPEG, GIF, WebP, BMP, TIFF. Decoders count pages and frames in a pre-scan over positional reads before emitting the first `ImageHeader`: GIF blocks, APNG `acTL` cross-checked against `fcTL` chunks, WebP `ANMF` chunks, the TIFF IFD chain (count, and whether any page declares alpha, for `channels = "auto"`; an IFD loop or an offset outside the input is `malformed-input`). **Camera RAW in TIFF** (#152, Q12): the TIFF pre-scan reads the entry headers of each IFD of the chain and of the IFDs named by IFD0's `SubIFDs` (tag 330, its first 8 offsets, no pixel data), and returns status `11` before any IR, after `1` (a malformed IFD chain stays `malformed-input`) and before `2`–`10`, when one has `DNGVersion` (tag 50706), a `PhotometricInterpretation` of 32803 (CFA) or 34892 (LinearRaw), or a `Compression` among the vendor RAW codes 32767, 32769, 32770, 32772, 34713, 65000 and 65535. None of these is in the TIFF subset (baseline, LZW, Deflate), so the rule only names a refusal; it admits nothing, and a lying decoder can only refuse with it. The pre-scan keeps a count and two cursors (Floyd cycle detection, so an IFD loop is `malformed-input` in constant memory), not a list, and is part of `fuel_decode`. Pages are then decoded and emitted in order, each fitted on its own.

**C-backed guest layout** (libjpeg-turbo, libwebp; OD-4):

```mermaid
flowchart TB
  subgraph mod["decoder module: one .wasm, no import beyond the ABI"]
    glue["Rust glue (cdylib, no_std + alloc)<br/>exports · fit · resampling · colour · IR writer"]
    alloc["one heap: Rust allocator behind C malloc / calloc / realloc / free"]
    c["C codec static library (wasi-sdk pinned, -mno-bulk-memory, no SIMD, no threads, no EH)"]
    stubs["stubs: stdio fails, getenv = NULL, no clock"]
    glue --> c --> alloc
    c --> stubs
  end
  mod -- "read / write only" --> host["host"]
```

- C `malloc` stores the size in a 16-byte header and returns 16-byte-aligned memory; `calloc` and `realloc` use `checked_mul` and `checked_add` and return `NULL` on overflow; `malloc(0)` returns a unique minimal block. Growth goes through `memory.grow` under the store limit; codec-internal caps stay unlimited (libjpeg `max_memory_to_use = 0`), so the host can attribute `memory-exceeded`.
- Header checks before allocation in the glue (libwebp has no dimension check: `WebPGetFeatures` first).
- libjpeg's `error_exit` executes `unreachable`; the host maps the trap.
- Stack first in the link (`--stack-first`), so a stack overflow traps instead of corrupting the heap.
- Each guest's only `unsafe` is its single carve-out module (`ffi.rs`, or `entry.rs` in the identify guest), with `// SAFETY:` proofs. CI fails the build unless the module has exactly the role's imports, one memory, no start function, and no SIMD, atomics or exception instruction. Bulk-memory instructions are avoided where the toolchain allows (`-mno-bulk-memory`, glue-provided `memcpy`/`memset` instead of wasi-libc's); otherwise the memory cap bounds them (ADR-0003).

### 4.4 IR v1 wire format

Little-endian, every field and every 16-bit sample. Each frame is `tag u32`, `body_len u32` (with `8 + body_len` = the `write` length), then the body. Counts are declared before what they count: the document's (`page_count`, `meta_count`) in the first `ImageHeader`, each page's (`frame_count`, and through `height` its bands) in its own.

```text
stream    = Begin FirstPage Page{page_count − 1} End
FirstPage = ImageHeader Meta{meta_count} Frame{frame_count}
Page      = ImageHeader Frame{frame_count}
Frame     = FrameStart Rows{ceil(height / band_rows)}
band_rows = max(1, floor(BAND_BYTES / (width × C)))        width, height and frame_count of the current page
```

| Tag | Frame | Body | Rules |
|---|---|---|---|
| `0x0001` | `Begin` | `magic u32 = "OCIR"`, `ir_version u16 = 1`, `kind u16 = 1` (image) | first, once; kind = expected IR kind (`1` under every M1 policy `kind`; not the policy key) |
| `0x0101` | `ImageHeader` | `width u32`, `height u32`, `layout u16`, `color_space u16`, `frame_count u32`, `loop_count u32`, `meta_count u32`, `page_count u32` (28 bytes) | one per page, below |
| `0x0102` | `Meta` | `field u16` + the field's value (§4.6) | only after the first header; fields strictly ascending, each once |
| `0x0103` | `FrameStart` | `delay_ms u32` | `0` when the page has one frame, else `<= 655_350` |
| `0x0104` | `Rows` | `band_rows_i × width × C` sample bytes, nothing else | length derived; any byte is a valid sample |
| `0x0002` | `End` | empty | last, after the last page's last band |

`ImageHeader`, on every page: `1 <= width <= max_width <= 65_535`, same for height, `width × height <= max_pixels` (`u64`); these are the page's **fitted, oriented output** dimensions. `layout` equals the params' layout code, or under flag bit 4 its alpha twin (code + 1), and every later header repeats the first header's `layout`. `color_space` equals the params' (a code `Profile.colorSpaces` enables, whose minimum depth the layout meets; M1 enables `1` sRGB and `2` Display P3, ADR-0002 decision 3). `frame_count >= 1`, `> 1` only with flag bit 0. `loop_count = 0` when `frame_count = 1`, else `<= 65_535` (`0` = forever). First header only: `page_count >= 1`, `> 1` only with flag bit 3; `meta_count = 0` when metadata is `none`, else `<= 14`. Every later header: `page_count = 0`, `meta_count = 0`. Counts are `u32` and only counted against; the IR-byte total is the host's (`max_ir_bytes`, checked before each copy).

| `layout` | 1 RGB8 | 2 RGBA8 | 3 GRAY8 | 4 GRAYA8 | 5 RGB16 | 6 RGBA16 | 7 GRAY16 | 8 GRAYA16 |
|---|---|---|---|---|---|---|---|---|
| `C` | 3 | 4 | 1 | 2 | 6 | 8 | 2 | 4 |

Constants: `BAND_BYTES = 524_288` (2¹⁹, ADR-0004 decision 8); `CONTROL_WINDOW = 4096` (every frame other than `Rows` is at most this long and is seen whole); `max_ir_frame_bytes = 8 + BAND_BYTES = 524_296`. Every band holds at least one row because `65_535 × C <= 524_280 <= BAND_BYTES` for every layout, a kernel-checked fact of the spec (`Profile.layoutsFit`). Band height is derived, so one picture has exactly one IR encoding, and a `Rows` length is a multiple of the sample size.

**Rows are judged by header and length.** The verifier accepts a `Rows` frame from its tag and its length against the derived band size; its samples carry no grammar, so the verifier never parses them (at most the first 4096 bytes sit in its window). This is sound because the host passes the encoder the very buffer whose length the verifier judged, and takes the length from the import argument.

**Colour space** (OD-8): a row of the closed, generated `ColorSpace` table in `opencdr-ir` (enabled: `1` sRGB, `2` Display P3; `3`–`8` reserved, ADR-0002 decision 3), never an ICC profile or a string. The decoder reads the source's colour description, accepts it through the closed `cICP` table or the ICC allow-list, and converts with the in-repo integer colour module (`opencdr-colour`; #189, §4.5); the encoder writes a description generated in-repo from the row (ADR-0002 decision 6). #189 changes no frame, field or code. HEIC/AVIF need new rows (wide gamut, PQ/HLG) and auxiliary-image frames (alpha planes, gain maps): IR changes by ADR, never format-specific frames.

**Animation and pages** (OD-7, #125): the decoder composes disposal and blending on its canvas and emits full canvases at the page's fitted size; the encoder never composes. Every frame is fitted to the box once per page; there is no shared or total pixel budget. A page is a sequence of frames with its own size: a multi-page TIFF is N pages of one frame each, an animated GIF one page of N frames. M1 targets never combine the two (TIFF holds pages, WebP and PNG hold animation), but the grammar does not forbid it. Encoders never allocate from `page_count` or `frame_count`; the encoder still returns `output-not-available` if it meets what it cannot write.

### 4.5 Decode at target size, resampling and conversions

The decoder reads each page's header and EXIF orientation, fits the page's oriented size, and declares it in that page's `ImageHeader` before any of its rows (OD-6). Fit (integer only; its primitive is in `opencdr-core`, applied by `opencdr-pixels`): never upscale; if `w × bh >= h × bw` then `out_w = bw`, `out_h = max(1, (h × bw + w / 2) / w)`, else symmetrically; then the largest `out_w` (binary search, same rounding) whose area fits `max_pixels`. Under `oversize = "reject"` the decoder returns status `3` or `4` if any page is over; a courtesy, since the verifier bounds every page either way.

Scaling happens while decoding: libjpeg-turbo DCT scaling to the smallest `M/8 >= target`, libwebp scaled output, then one integer area-average resampler streaming input rows into `out_w` accumulators (exact rational coverage, alpha-weighted, round half up; `u64`, widened where a 16-bit sum at the largest input can exceed it, by a bound proved in `opencdr-pixels`). Orientations 3–8 (1 and 2 stream row by row) need the fitted page before the first row: `C × P` in the decoder (§6).

**Conversions to the policy's layout** (#125), after resampling, per output row, integer-only: depth `8 → 16` as `v × 257`, `16 → 8` as `(v × 255 + 32_767) / 65_535`; gray → RGB by replication; RGB → gray as luma from the `ColorSpace` row's integer weights (sum `65_536`, round half up); alpha added as the maximum value; alpha removed by compositing on `background`, `(a × v + (max − a) × bg + max / 2) / max` in the encoded values, the result reporting `background_applied` (decoder status `9`). Under `background = "reject"` a source that declares alpha with a policy layout without alpha is status `8`, decided from the header before any IR. `channels = "auto"` resolves per document in the pre-scan: the alpha twin if any page declares alpha, else RGB. **Colour** (#189; ADR-0002 decision 3 is normative: accepted sources, tables, operators and the error budget). The pre-scan reads every page's colour description and returns status `12` before any IR when one is not accepted. When the source row equals the target row nothing is converted. An SDR source is converted per output pixel after resampling in encoded values (source transfer, Q14 matrix, `desaturate` gamut mapping, target transfer), before the conversions above. An HDR source (PQ or HLG) with an SDR target is tone mapped per input pixel (EOTF, luminance, the policy's mapping on luminance, RGB scaled by the luminance ratio), resampled **in linear light**, then matrixed, gamut mapped and encoded per output pixel; under `tone_mapping = "none"` the decoder returns status `10` before any IR. Every page records what it did into the document's report word (§4.2). A source "declares alpha" when its format says so (an alpha channel, `tRNS`, a GIF transparent index, TIFF `ExtraSamples`), whatever the pixel values, so the decision needs no full scan.

### 4.6 Metadata frames

Opt-in only; the decoder parses the allow-listed directories (`opencdr-metadata`) and converts legacy charsets to UTF-8 (OD-9). Keys are ids from this closed table in `opencdr-ir`, never input strings; numbers stay numbers.

| Id | Field | Type and range |
|---|---|---|
| 1 | `camera_make` | text, `<= 64` bytes |
| 2 | `camera_model` | text, `<= 64` |
| 3 | `lens_model` | text, `<= 64` |
| 4 | `artist` | text, `<= 256` |
| 5 | `copyright` | text, `<= 256` |
| 6 | `description` | text, `<= 1024` |
| 7 | `capture_time` | `year u16` 1–9999, `month u8`, `day u8` (valid for the month), `hour u8` 0–23, `minute u8` 0–59, `second u8` 0–59 |
| 8 | `capture_utc_offset` | `i16` minutes, −720 to 840, multiple of 15 |
| 9 | `exposure_time` | rational `u32/u32`, both `>= 1`, reduced |
| 10 | `f_number` | rational, as 9 |
| 11 | `iso` | `u32`, 1 to 16,777,215 |
| 12 | `focal_length` | rational, as 9 |
| 13 | `gps_position` | `lat_e7 i32` ±900,000,000, `lon_e7 i32` ±1,800,000,000 |
| 14 | `gps_altitude_mm` | `i32`, ±1,000,000,000 |

Text is `byte_len u16` (1 to the cap) then the bytes. A reduced rational has `gcd(num, den) = 1`. **The verifier refuses the whole stream (`invalid-ir`) when any field fails**; it never drops or repairs one. An honest decoder runs each value through the same `opencdr-ir` predicate before emitting it and **drops** a field that fails (never repairs it), so a quirky EXIF string loses that field, not the document. Metadata belongs to the document and comes from the first page. `keep` writes the fields of the named `metadata_groups` (§1) into the output (WebP `EXIF`, PNG `eXIf`, TIFF tags in the first IFD, generated from typed values by `opencdr-metadata`); `external` returns the same groups' fields typed beside a clean file, from the same verified frames.

### 4.7 The metadata text predicate (OD-9)

Pinned to one Unicode version (the research pinned 18.0.0) and generated by a `uv` script into committed literal range tables in `opencdr-ir`, each UCD file's SHA-256 recorded, cross-checked by an independent library (U2 method of `lean-ir-proofs.md`).

1. **UTF-8**: shortest form; no surrogates; nothing above U+10FFFF; no truncated sequence.
2. **Allowed code points**: assigned; General Category not `Cs`, `Co`, `Cn`; not `Noncharacter_Code_Point`; `NFC_Quick_Check = Yes`, or `Maybe` when it cannot compose (rule 3); except the context set of rule 4.
3. **NFC** (ADR-0004 decision 9): canonical ordering holds (adjacent `a, b` with `ccc(b) != 0` have `ccc(a) <= ccc(b)`), and a `Maybe` code point `C` passes only when it cannot compose: with `ccc(C) = 0`, no primary composite exists for (previous code point, `C`), Hangul arithmetic included; with `ccc(C) > 0`, the field has no starter before `C` or its last starter `S` has no canonical decomposition, and either (`S`, `C`) has no primary composite or a mark between them already has the class of `C`. This is exact for NFC and refuses the rare doubtful case, without running normalisation.
4. **Context set**: LRM, RLM, ALM anywhere (Q4 default). LRI, RLI, FSI each open an isolate closed by a PDI in the same string, depth `<= 4`; a stray PDI or an open isolate is refused. ZWJ only directly after a virama (`ccc = 9`). ZWNJ after a virama, or between joining contexts per RFC 5892 Appendix A.1 (`(L|D) T* ZWNJ T* (R|D)`, pinned `DerivedJoiningType.txt`). Variation selectors: only U+FE0E and U+FE0F, directly after a base listed in the pinned `emoji-variation-sequences.txt`; every other selector (VS1–VS14, U+E0100–E01EF, Mongolian FVS) is refused. LRE, RLE, LRO, RLO and PDF are refused.
5. **Hard deny**, whatever the tables say: every `Cc`, `Cf`, `Zl`, `Zp` and `Default_Ignorable_Code_Point` of the pinned UCD outside the context set, surrogates, noncharacters. With rule 4, every accepted text leaves the bidi explicit-embedding state around it unchanged (ADR-0004 theorem T5).
6. **Length**: declared before the bytes, `>= 1`, `<=` the field's cap.

Rejected alternative: the U2 list of `lean-ir-proofs.md` (no marks, no spaces other than U+0020, no bidi controls at all): simpler to prove, but it refuses the paired isolates and joiners OD-9 allows and most Indic text. Mixed-script and confusable text passes (#61); the guarantee protects the machine, not a reader.

### 4.8 Reserved, not implemented (OD-13)

Recorded so M2 extends IR v1 without relaxing it. Each item is a future ADR.

- **Nested content.** An embedded stream (a PDF's image or font) leaves the parent decoder through a host-routed channel that never feeds an encoder, and runs its own identify → decoder → verifier → encoder pass in fresh VMs. The parent IR names a child by position only (the k-th child frame is the k-th child run), with the child's kind and its own limits carved from the parent's; never bytes, offsets or ids. Depth and count are fixed constants. The parent encoder receives the child's verified result, never its input bytes.
- **Fonts and glyphs.** Fixed-width outline frames: a font header (`glyph_count`, `units_per_em`) declared first, then per glyph an advance, a contour count and a point count before fixed-width points. No font name, hinting program or table blob.
- **Text-to-glyph map (`ToUnicode`).** One entry per glyph in glyph order (position, not id), each a bounded count of `u32` scalars under the §4.7 code-point rules. No strings in the pixel path.

### 4.9 Crates and dependency edges

| Crate | Owns | Depends on |
|---|---|---|
| `opencdr-core` | the `no_std` vocabulary the policy and the guests share, `forbid(unsafe)`: format ids, the read loop and address conversion, status codes, and the integer fit and EXIF orientation primitives (the one owner: `opencdr-pixels` applies them) | nothing |
| `opencdr-ir` | frames, constants, `VerifierParams` and its `flags` encoding (shared with the decoder options), `Layout`, `ColorSpace` (wire-level rows only; unchanged by #189), `MetaField`, predicate tables, the Rust reference verifier | nothing |
| `opencdr-colour` (#189) | the pure source-acceptance function over carrier fields (`cICP` tuples, ICC allow-list by length and SHA-256: a checked-in `(length, sha256, row)` constant array and the read-cap constant, generated by a stdlib tool in `tools/` from the `admit` entries of the pinned list, which the colour epic moves from research #201's `profiles.toml` into this crate's data, with a test that regenerates and diffs it; #228; `sRGB`, `gAMA`/`cHRM`), the generated transfer, tone-mapping and matrix tables, `desaturate`, and each enabled row's generated output description (`cICP` bytes, ICC profile constant) for the encoders; no I/O, integer-only | `opencdr-ir`, `sha2` |
| `opencdr-policy-file` | `Policy::from_toml` and `Alternatives::from_toml` over the `toml` crate (MIT OR Apache-2.0), host side only, never in a guest | `opencdr-policy`, `toml` |
| `opencdr-policy` | `Policy`, `Alternatives` (1 to 8, unique effective names), `UsageError`, `from_pairs` (the bindings' dict and object form), the status-to-code table, `Limits`, codes, the closed policy `Kind` enum (a different type from the IR's `kind u16`, which names the IR family), the input format table (with its decoder-less rows and the kinds each format reads as) and the output capability table with the default output per kind, resource models, defaults; the pure mapping from an identified format id to each alternative's identification refusal; the pure mapping from one `Policy` and a target to `VerifierParams` and decoder options (with `channels = "auto"` resolved against the target's alpha capability, #189); the status table's decoding of the colour report word | `opencdr-core`, `opencdr-ir`, `opencdr-colour` (codes and the ICC read-cap constant `L_max` only, never the entry table; #228) |
| `opencdr-guest` | ABI wrappers, IR writer and stream reader; `#![deny(unsafe_code)]` with one carve-out module, `ffi.rs` (the `opencdr` imports) | `opencdr-core`, `opencdr-ir` |
| `opencdr-zlib` (#209) | one zlib stream (per PNG image or frame, per TIFF strip) over `miniz_oxide` 0.9.1 and `adler2` 2.0.1, level 6, `forbid(unsafe_code)`; used by the PNG and TIFF encoders only | `miniz_oxide`, `adler2` |
| `opencdr-pixels` | applies the fit and orientation primitives of `opencdr-core`; owns the resampler (in encoded values, and in linear light for HDR sources), channel, depth and alpha conversion; calls `opencdr-colour` for colour | `opencdr-core`, `opencdr-ir`, `opencdr-colour` |
| `opencdr-metadata` | allow-list readers (decoders) and EXIF/`eXIf` writers (encoders) | `opencdr-ir` |
| guests: `opencdr-guest-identify`, `opencdr-dec-*`, `opencdr-enc-*`, `opencdr-test-guests` | one module each | `opencdr-guest`, `opencdr-ir`, and `opencdr-pixels` / `opencdr-metadata` / `opencdr-colour` as needed (encoders: `opencdr-colour` for output descriptions only); `opencdr-guest-identify` depends on `opencdr-core` alone; never a host crate, never each other |
| `opencdr-verifier` | the shipped verifier module (Lean, ADR-0004) | `opencdr-ir` tables only |
| `opencdr-host`, `opencdr` (public crate), `opencdr-cli`, Node and Python bindings | engine, load check, pump, the alternatives loop and its facts, results | `opencdr-policy`, `opencdr-ir` |

`cargo tree` edges are a slice-1 gate. The identify guest's normal dependency is `opencdr-core` alone; its `opencdr-policy` dev-dependency serves one test that checks every id it returns against the format table. This shape supersedes `ir-contract` rule 9's "the verifier lives in `opencdr-ir`": the shipped verifier is the module; the Rust reference in `opencdr-ir` keeps `forbid(unsafe)`, the fuzz target and the ≥ 85 % mutation gate, and is the differential oracle. The Lean module's gate is `make proofs` (ADR-0004 decision 6). The alternatives loop is a function of `Host` taking `&Alternatives`; the per-attempt mapping lives in `opencdr-policy`, so no binding re-implements it.

## 5. Security

**If the decoder is fully compromised, the worst thing the encoder can be asked to write is** a sequence of pages, each a picture in exactly the policy's layout (under `channels = "auto"`, possibly its alpha twin) and colour space, at most `max_dimensions` (never wider or taller than the target's maximum side, #209) and `max_pixels` per page, with arbitrary sample values; more than one page only when the attempt's `kind` is `pages` (and so its target is multi-page); more than one frame per page only when its `kind` is `animation` (and so its target animates), with delays up to 655 s and loop counts up to 65,535; as many pages and frames as `max_ir_bytes` lets through the host's checked import; and, only when the caller opted into metadata, at most 14 typed fields from a fixed table whose numbers are range-checked and whose text satisfies the pinned predicate of §4.7. The encoder reads only bytes the verifier either checked or classified as samples of a band whose length it derived, from the host's single copy, and never sizes memory from a declared count. A compromised identify guest can only route the input to the decoder of another format in the attempt's `input_formats` or to a refusal; a compromised decoder can also refuse, burn its own memory, fuel and time, make one refused import call, or, by refusing, steer which of the developer's own alternatives applies: a lying refusal status can discard later alternatives of the other kinds (no more than returning that status in each of them would), and never loosens an alternative's parameters (the one that runs is verified under its own). Policy keys hold at two strengths (§4.2): the verifier enforces layout, colour space, page and frame permissions, sides and per-page pixels; `oversize`, `background = "reject"` and `tone_mapping` are honest-decoder courtesies, and `fitted`, `background_applied` and the colour report (`source_color_space`, `tone_mapping_applied`, `gamut_mapping_applied`) are decoder reports. Colour work (#189) adds nothing to this bound: a compromised decoder that mis-reads a profile, skips or swaps the tone mapping or lies in its report writes wrong colours inside the policy's layout and colour space, which it could already do with any sample values; the report it returns can only contradict the policy at the price of `invalid-ir`, and the output's colour description is a constant the encoder generates from the verified colour-space code.

**Trust boundaries.** Z1: identify and decoder VMs. Z2: the verifier module plus the host's checked imports. Z3: the encoder VM (memory-safe Rust, OD-4). H: host core and wasmtime.

**Impossible in the output** (no frame can carry them): input-chosen EXIF, MakerNote, XMP (XXE), IPTC, ICC, comment, `tEXt`/`iTXt`/`zTXt` and thumbnail structure (the encoder writes only EXIF and colour descriptions it generates from typed values); trailing data, foreign chunks and appended archives (GIFAR, PNG+ZIP, JPEG+HTML as separate structures); input-chosen Huffman tables, chunk layouts or LZW codes; bidi embeddings and overrides in metadata (Trojan Source, CVE-2021-42574, for overrides); default-ignorable and format characters other than the context set of §4.7; a layout or depth the policy did not ask for (a 16-bit RGBA stream when 8-bit gray was requested, 8× the samples, is `invalid-ir`); a second page or frame the policy did not allow; a colour space other than the policy's, or any reserved or unassigned colour-space code, or a free-form colour description; any reach of HEIF, HEVC, AV1, JPEG 2000, camera RAW or XML parser code (no such parser ships; inputs recognised by signature, best effort, as HEIC, HEIF, AVIF, JPEG 2000, SVG or vendor-magic RAW are refused after identification, so the libheif, dav1d, OpenJPEG, JasPer and LibRaw classes and SVG script and XXE have no parser to hit; a TIFF-based RAW such as DNG or NEF reaches only the TIFF decoder's pre-scan, which refuses it from its RAW markers, and an unrecognised SVG is `unknown-format`); likewise any reach of the decoder of a format the developer left out of every alternative's `input_formats` (the host checks the identify result before instantiating a decoder); any reach of ICC-parsing code (#189: no ICC parser ships; a profile is matched by length and SHA-256 as it streams, so the lcms2 tag-parsing, qcms, iccDEV and Windows-CMM classes, e.g. CVE-2009-0733, CVE-2013-7455, CVE-2016-10165 (lcms2), CVE-2018-12366 (qcms), CVE-2005-1219 (Windows CMM), as listed by research #121 §4.3, have no parser to hit); an ICC structure, profile name or input-chosen colour description in the output (the encoder writes a generated constant; pixel samples remain arbitrary under a compromised decoder); any input byte in a colour error (its text is fixed per code).

**Bounded, not impossible**: decompression bombs (the 28-byte VP8L file decoding to 2 GiB, PNG zlib bombs, TIFF `StripByteCounts` 2³¹−1) end as `memory-exceeded` or `fuel-exceeded`; pixel floods and lying headers (65535², 16383²) end the same way or are fitted; decoder memory-corruption CVEs (libwebp CVE-2023-4863, libjpeg-turbo CVE-2020-35538 and CVE-2023-2804, giflib CVE-2018-11490 class) are contained by the decoder VM and reduced to some valid IR or a rejection; endless frames and pages, and lying counts up to 2³²−1, by `max_ir_bytes` before each copy and by fuel (TIFF IFD loops and 100,000-page chains end as `malformed-input`, `fuel-exceeded` or `ir-bytes-exceeded`); N alternatives multiply the worst-case CPU and time by N, which the developer chooses; colour carriers that lie (an `iCCP` inflating past the longest listed length, APP2 sequence or count lies, WebP `ICCP` or TIFF 34675 size lies, a `cICP` duplicate) end at the counted length cap (`unsupported-color` for an off-list or over-cap profile, `malformed-input` for a container lie) without any allocation sized from a declared length, and the tone-mapping arithmetic is checked (status `6`, never a trap); since #209, a page beyond a whole-picture encoder's pixel budget (lossy or lossless WebP) ends as `memory-exceeded`, a TIFF over the classic ceiling as `output-bytes-exceeded`, and the encoder classes that the gate found (a width truncated with no error, a short buffer that panics, per-strip Deflate written raw, 16-bit samples byte-swapped) are refused before the crate is called or excluded by the encoder choice, each of which will carry a corpus entry or a story test as evidence (§8; none exists yet).

**Not covered** (documented): bugs in the verifier, the encoder, wasmtime or the host core; a convincing but wrong picture, wrong colours included, and a false but coherent colour report (#189); decoder-chosen byte patterns surviving inside the encoded pixel stream (stored or weakly compressed deflate blocks can carry them, so callers serve output with its real content type and `nosniff`); blank, confusable and context characters in opted-in metadata; downstream viewers' bugs on valid but unusual output (e.g. 65535×1, or a TIFF or APNG with millions of pages or frames, bounded only by `max_output_bytes` and `max_ir_bytes` since #125 removed the caps). Memory-safe encoders remove the memory-corruption class of CVE-2023-1999, not logic errors; well-formed output is a test obligation (round-trip with an independent decoder, encoder fuzzing from valid IR).

**Encoder trust gate** (Z3 is where a bug writes attacker-influenced bytes; ADR-0002 decision 7 as amended by #209). Every encoder ships only when it passes its row of the gate. The gate's conditions are the acceptance conditions of the encoder tasks: C1–C17 of the #123 note for `webp-lossy`, `image-webp` (lossless only), the RIFF muxer, the in-house PNG and APNG writer and `jpeg-encoder`, and TC1–TC10, GO-1 and GO-2 of the #147 note for the in-house TIFF writer. What #209 settles:

- **One Deflate tree, without `flate2`.** The PNG and TIFF writers are in-house and share `opencdr-zlib` over `miniz_oxide` 0.9.1 and `adler2` 2.0.1, which declare `forbid(unsafe_code)` in their source (the geiger gate and C16's symbol check, neither run yet, confirm it on the artefact). `png` is a decoder dependency only.
- **No lossy fallback**: `image-webp` lossy, which wrote widths above 16,383 truncated with no error, is withdrawn.
- **Guards**: in the encoder guest, a guard that fires ends as status `6`, never a trap.
- **Generated bytes only**: each output holds only its structure, the generated colour description and, under `keep`, the generated EXIF.

The gates not yet run (the geiger inventory, fuzzing, wasmtime identity, allocation failure, big-endian identity) are gates to pass, not claims. TIFF output, the only multi-page target, is not available until the TIFF writer passes its gate.

**Open hostile-argument probes** (not claimed covered, OD-10): shared memory, memory64, a stale buffer after `memory.grow`, zero length with `ptr` beyond memory, and the verifier called inside the decoder's import under fuel and epoch. The load check and §4.2 address each by construction; each probe must still run on every host.

## 6. Resource model

Formulas, tags and caps are in [ADR-0003](../decisions/ADR-0003-resource-model.md). Changes against `image-resources-draft.md`: pages and frames are bounded by fuel, `max_ir_bytes` and `max_output_bytes`, not by `max_frames` or a pixel total (#125; `frames × canvas` stays on the generated page as a formula, not a limit); `C` is bytes per pixel of eight layouts (1 to 8); memory terms are the largest page's, totals sum over pages and frames; the host buffer is one constant frame (`8 + BAND_BYTES`), not `r × W × C`; the verifier's memory is a constant; decoders gain the resampler term `k_acc × W`, the orientation term `C × P` and a colour-conversion term; WebP decode uses libwebp (OD-4); **the default lossy WebP encoder moves from `band` to `frame (out)`**, because the pure-Rust encoders take the whole picture. The draft's open items resolve as: D1 whole-frame variants accepted under the memory budget, stated as pixel budgets; D2 lossy default; D3 native fuel on every host; D4 positional reads; D5 non-interlaced still GIF streams; D6 measured; D7 PNG target (TIFF added by #128); D8 no `max_frames`, and since #128 no pixel total either; D9 epoch backstop. **Colour (#189)**: the implementing epic replaces ADR-0003's `c_cms + k_cms × W_in` row with the colour terms of ADR-0003 decision 3 (terms and their names: ADR-0003 decision 3, colour rows `c_col`, `k_lin`, `k_hdr`, `k_hq`, `f_col`, `c_sha`, `f_sha`; features `sigma_p`, `eta_p`, `L_p`); the colour path ships only with the measurement test that holds these terms (documented = enforced = measured). **Encoders (#209)**: ADR-0003's encoder rows carry the trust gate's reference figures. Lossy WebP is about 7.3 B/px working and lossless WebP about 7 to 8 B/px, both whole-picture, so both are output-pixel budgets. PNG holds three rows plus its Deflate state. JPEG baseline holds one MCU row, bounded by width; optimised and progressive JPEG are not offered. The TIFF writer compresses strips per band, but because the encoder's `write` cannot seek it holds the largest page's compressed strips until that page ends. That is a documented `frame (out)` exception, and a seek import was rejected (ADR-0002). The measurement test replaces every reference.

### 6.1 Engine configuration (identical on every host)

`consume_fuel(true)` with `operator_cost` weights from the measurement; `epoch_interruption(true)` (backstop, OD-11); `StoreLimits`: `memory_size = max_memory` (verifier and identify: their fixed sizes), `table_elements = 65_536`, one instance, one memory, one table; NaN canonicalisation on; threads, memory64, multi-memory, SIMD, relaxed SIMD, exceptions, GC, tail calls and the component model off; WASI absent from the build (OD-2). Bulk memory and reference types stay enabled for Rust `std` guests. The wasmtime version is pinned exactly and identical on every host, because fuel counts depend on it.

## 7. Alternatives considered

- **A richer IR** (ICC passthrough, sub-rectangle animation frames, palettes): each adds bytes or rules the outputs do not need, and each is a field a compromised decoder could fill. 16-bit layouts are in since #128 because the developer can ask for them and PNG and TIFF hold them; they stay closed rows, chosen by the policy and checked equal.
- **Pages as frames of one animation, or a first-page default**: the owner refused silent drops and keeps pages distinct from animation (#125).
- **Selecting alternatives inside the verifier or the decoder**: either would let the compromised zone choose the policy (ADR-0001 decision 11).
- **A verifier-side IR-byte total**: rejected in ADR-0002; the host's checked import is the one total.
- **A native verifier per host**: three implementations; `guest-abi.md` F10 shows naive hosts diverge on 20 trivial cases (OD-3).
- **A stateful verifier instance across calls**: needs mutable state in Lean (`IO.Ref` is outside the verifier subset) or glue-held heap objects; a pure step function with a host-held state record is simpler to prove and keeps memory constant.
- **Pipelined decoder and encoder** (one-slot channel, both running): faster on one document, but the first failure depends on scheduling and the host holds two or three frames. Lockstep is deterministic; parallelism comes from running documents side by side.
- **Host-side magic sniff**: the host would interpret the document (OD-14).
- **Decoder reports the kind, no identify step**: every allowed decoder would have to see the input first.
- **Encoder as a push-driven state machine**: guest-global state across calls.
- **Buffering all IR, then encoding**: O(IR bytes) host memory.

## 8. Lab-first validation plan

- **Hostile guest** (`opencdr-test-guests`), every host, allowed and hostile path in each test, zero input bytes in rejection text:
  - ABI: the 20 F10 cases with `u64` arguments; `len` near 2⁶⁴; `offset + len` overflow; `write` with `len = 0` and `len = 8` (`Rows`); a refusal followed by more calls (trap); a refusal on the last import followed by status `0` (still `Rejected`); the decoder never writes (`invalid-ir`); the decoder returns `0` without `End` (`invalid-ir`); the encoder returns `output-not-available` while the decoder still writes (`output-not-available`); the verifier store runs out of fuel (`fuel-exceeded`); the open probes of §5; a module importing `environ_get`, `fd_write` or `clock_time_get` (refused at load, one test each).
  - Verifier: unknown tag, wrong version, repeated `Begin`, counts that do not multiply out, `width × height` over `max_pixels` and its `u64` product at 65,535², band length off by one, a 16-bit band of odd length, `Rows` before `FrameStart`, `Meta` out of order or repeated, `Meta` after a later header, each text rule broken (whole stream `invalid-ir`), trailing frame after `End`, missing `End`, a control frame over 4096 bytes, each `u32` field set to 2³¹ and 2³²−1 (no trap, `invalid-ir`), a dirty window tail, a verifier store out of fuel, 2²⁰ control frames (constant high-water mark). Layout and pages, each with its allowed twin: layout `6` (RGBA16) when params say `3` (GRAY8); the alpha twin without flag bit 4; flag bit 4 with a non-RGB layout code; a later page changing `layout` or `color_space`; `page_count = 0`; `page_count = 2` without flag bit 3; a later header with `page_count` or `meta_count` non-zero; one page fewer or one more than declared; two pages of different widths with each page's band length derived from its own width; `frame_count = 2` without flag bit 0; `loop_count` non-zero on a one-frame page.
  - Declared counts (R16): `page_count` and `frame_count` of 2³²−1 over 1×1 pages, the stream continued past the cap (`ir-bytes-exceeded` at exactly `max_ir_bytes`) and stopped early (`invalid-ir`); the encoder's memory high-water mark equal to a one-frame document's.
  - Alternatives (R15): a refusal by alternative 1 then `Disarmed` by 2 (`matched.position` = 2); three refusals (`no-alternative-accepted`, three reasons in order, each code and key); a multi-page input whose first refusal skips a later alternative of `kind = "animation"` without a decoder run (decoder instantiation count asserted); a static `bit_depth = 16` with WebP, and `kind = "pages"` with WebP or `kind = "animation"` with TIFF (`key: output_format`), refused without a decoder, and a HEIC under such an alternative reported as `unsupported-format`; `format-not-allowed` with zero decoder instantiations, including a hostile identify guest that returns a format outside `input_formats` for a file of a listed format, and one that returns a listed format for a file of an unlisted one (only the listed format's decoder runs); a still under `kind = "pages"` (one-page TIFF) and under `kind = "animation"` (a still WebP or PNG, ADR-0002 decision 6); status `5` under `kind = "animation"` and `7` under `kind = "pages"` (`invalid-ir`, no later alternative skipped); status `11` from the TIFF decoder skipping every later alternative as `unsupported-format` (`input_format: raw`), whatever its `kind`; `kind = "pages"` with WebP cannot produce a `VerifierParams` (only the validating constructor builds one). `kind-not-allowed` has no M1 trigger (every decodable M1 format reads as all three kinds); its tests and corpus entries arrive with M2's PDF row and it is outside the M1 coverage-ledger count; per-attempt budgets (alternative 1 exhausts fuel, alternative 2 still has its own); a decoder returning `7` on a still input (selection only, output still verified).
    - Since review round 2: `color_space` different from params, and a reserved code (`3`–`8`) in params and in a header (`invalid-ir`); once a 16-bit-minimum row is enabled, that row with an 8-bit layout in params (refused by `Params.ok`); an unknown option bit (status `6`); status `9` on an opaque input (only the `background_applied` report lies; output still verified); unassigned statuses `13` and `255` (`internal-error`); status `11` from a non-TIFF decoder (`internal-error`); `channels = "auto"` with RGBA emitted for an opaque source (accepted: the twin is allowed); attempt 1 writes partial output and is refused, and attempt 2's bytes contain none of it; the `matched` and `reasons` positions on every host.
  - Conversions: exhaustive `8 → 16 → 8` and `16 → 8` over all 65,536 values against the formulas of §4.5, on every host.
  - Colour (#189), each test named by its story id, allowed and hostile path each: COL-1 a reserved and an unknown `color_space` (usage error, exit 2, the enabled names listed, no input read); COL-5 an unknown `tone_mapping` (usage error naming the four values) and `none` on a PQ source (`output-not-available`, `allowed: [bt2408, reinhard, clip]`); COL-6 every report field present and equal on the CLI, Rust, Python and Node; COL-7 a length-equal, hash-different profile, a declared listed length whose bytes end one short or run one over, and a declared length off the list (each `unsupported-color`, the last with no byte hashed), and each allow-list entry passing the lcms2 admission oracle (relative colorimetric with black-point compensation, never perceptual; 1 code where every channel is at least 16/255, 2 below; bytes of an entry with no stated licence fetched and hash-checked at test time, never committed, a failed fetch failing the gate); COL-6/COL-7 the report word's coherence cases (a mapping other than the policy's, a mapping for an SDR source, none for an HDR source with an SDR target, gamut mapping with equal rows: `invalid-ir`; an unassigned field value or a non-zero bit 24–31: `internal-error`; a plain `0`: `source_color_assumed`, nothing applied); status `10` under a non-zero tone-mapping code (`invalid-ir`); status `12` skipping every later alternative (zero decoder instantiations after it); tone-mapping option code `4` (status `6`); COL-8 the double-precision reference within 1 code at 8 bits on the PQ 12- and 16-bit, HLG and sRGB ↔ Display P3 grids and on `reinhard`, `clip` and `desaturate`; a fixed gradient through each mapping hashing equal on native, wasmtime and V8; `Y = 0` with out-of-range neighbours (no division); the generated ICC profiles round-tripped through the lcms2 oracle; COL-9 a wide HDR picture at the memory and fuel caps (typed rejection, host serves the next file).
  - JPEG output (#189, IMG-8 and IMG-12 as revised): `bit_depth = 16` (`key: bit_depth`, `allowed`: `png` and `tiff` once each passes its 16-bit decode test, #209), `channels = rgba` (`allowed: [webp, png]`) and `gray-alpha` (`allowed: [png]`) refused from the policy alone with zero decoder runs; `kind = "animation"` or `"pages"` with `jpeg` (`key: output_format`); `jpeg` before its trust gate (`allowed` empty); `channels = "auto"` with an alpha source (flag bit 4 unset, `background_applied`) and under `background = "reject"` (`alpha-not-allowed`); a hostile decoder emitting the alpha twin to a JPEG attempt (`invalid-ir`); `gray` JPEG; Display P3 JPEG carrying the generated APP2 profile and an sRGB JPEG carrying none; `quality` with `lossless` or `png` (usage error) and with `jpeg` (accepted); an IR-fed `jpeg-encoder` fuzz target; round-trip through an independent reader.
  - Encoder gate (#209; the acceptance conditions of the encoder tasks, story-bound, allowed and hostile path each):
    - **Guards** (IMG-8, CVE-1): a hostile guest's 16,384- and 65,535-wide pages under a lossy WebP attempt are `invalid-ir` (the effective box), and a 16,383-wide page is `Disarmed` and decodes at 16,383. The verifier stops the other guard cases before the encoder, so they are focused encoder-surface tests (`TESTING_PLAN.md` §8): wrong length or quality returns status `6`, never a trap.
    - **Independent decode** (IMG-1, IMG-5, IMG-9): Pillow (libwebp, libjpeg-turbo, libpng); an exact 16-bit decode of all four PNG layouts by a reader that keeps 16 bits; tifffile and libtiff for every TIFF layout, uncompressed and Deflate, one and several pages, a multi-strip page and a 5,000-page chain; APNG and animated WebP frame counts, durations and pixels, including odd sizes and alpha frames.
    - **Allow-lists** (IMG-4): the chunk, marker and tag allow-list differential, including the generated colour description and the `keep` EXIF.
    - **Identity** (IMG-8): byte identity on native, wasmtime, wasmtime-py and V8, and a big-endian TIFF run.
    - **Memory and ceiling** (RES-1, RES-2, RES-3): an allocation failure in each encoder (`memory-exceeded`; a single request above 2³¹ − 1 bytes, which the limiter never records, is typed as ADR-0002 decision 7's C11 decides); the TIFF Deflate page buffer and its pixel budget; the TIFF ceiling (`output-bytes-exceeded`, `key: max_output_bytes`, the limit applied), both through the host's count and through encoder status `2` for a large incompressible page whose IFD would point past 4 GiB while the host's count is still low; encoder status `2` from a non-TIFF encoder is `internal-error`.
    - **Absences**: no `flate2` or `png` symbol in the encoder artefact.
  - Determinism: a guest that fails on both sides of one frame, 1,000 runs, identical outcome; the alternatives cases on every host.
- **Corpus** (via `cve-lab`, inert, with each decoder's slice): CVE-2023-4863; the 28-byte VP8L bomb; 16383² and 65535² headers per format; progressive JPEG coefficient planes at 65500² and scan-script bombs; PNG zlib bomb (16384² grey), Adam7, palette index out of range; TIFF `StripByteCounts` 2³¹−1, strip, tile and IFD offsets and IFD loops; BMP RLE deltas, negative heights, bitfield masks; giflib CVE-2018-11490 class; GIF and APNG frame rectangles outside the canvas; animated WebP `ANMF` geometry; 100,000 one-pixel GIF frames; animated input without opt-in; orientations 5–8 at the pixel budget; polyglots PNG+ZIP and JPEG+HTML; pixels carrying ZIP and HTML markers (expect a valid file decoding to the same pixels); malicious ICC profile (`unsupported-color`, never parsed); EXIF text overlong UTF-8, non-NFC, bidi overrides, an isolate left open, isolate depth 5, ZWJ without a virama, a variation selector after the wrong base (expect `Disarmed`, field dropped). Since #128 (keys as amended by #126): a multi-page TIFF under `kind = "image"` and `kind = "animation"` (`pages-not-allowed`, `key: kind`, no pixel decoded) and under `kind = "pages"` (every page present, each fitted); a TIFF under `input_formats` without `tiff` (`format-not-allowed`, no decoder instantiated); an IFD chain of 100,000 pages, an IFD loop, and many IFDs sharing one large strip (`fuel-exceeded`, `memory-exceeded` or `ir-bytes-exceeded`, host healthy); a PNG declaring a PQ or HLG transfer (`Disarmed`, tone mapped with `bt2408` and reported; under `tone_mapping = "none"`, `output-not-available` with `key: tone_mapping`); since #189 the carrier rows of research #121 §4.4 (an `iCCP` inflating past the cap, JPEG APP2 sequence and count lies, WebP `ICCP`, TIFF 34675 and GIF `ICCRGBG1012` size lies, an `iCCP` method other than 0, `cICP` of length 5, duplicated or after `IDAT`, a canary in the `desc` tag of an off-list profile, BMP `PROFILE_LINKED`), each `unsupported-color` or `malformed-input` with no profile byte read past the cap, held, echoed or written; a priority conflict (`cICP` with `iCCP` and `sRGB`: `cICP` decides, the others unread); `mDCV` and `cLLI` of `0` and `0xFFFFFFFF` (ignored); a reserved and a narrow-range `cICP` (`unsupported-color`); an ISOBMFF `ftyp` at offset 4 behind a BMP or TIFF magic (routed by the offset-0 magic); an animated GIF under `kind = "image"` and `kind = "pages"` (`animation-not-allowed`, `key: kind`); inert HEIC, HEIF and AVIF `ftyp` headers, including AVIF and HEIC brands behind a `mif1` major brand (`unsupported-format` naming each, no decoder instantiated); inert JP2, raw-codestream, CR2, CRW, CR3, ORF, RW2, RAF, MRW and X3F headers and SVG prologues (BOM, declaration, comment, doctype; `unsupported-format` naming each), a CR2-versus-TIFF precedence case (`cr2`), a DNG-like TIFF (`DNGVersion` in IFD0) and a NEF-like TIFF (a CFA SubIFD under a vendor compression), each `unsupported-format` with `input_format: raw` and no IR; a RAW marker only in a ninth SubIFD (`Disarmed` or `unsupported-input`, never `raw`); a `<?xml-stylesheet` prologue and an SVG prologue longer than 256 bytes (`unknown-format`); a 16-bit PNG kept at 16 bit and reduced to 8; an alpha PNG under `channels = "rgb"` (`background_applied`) and under `background = "reject"`.
- **Encoder corpus evidence** (#209; required, written by `cve-lab` as follow-ups, not part of #209). Each entry is inert and comes out `Rejected` or `Disarmed`:
  - CVE-2023-1999 class: lossless WebP geometry at the width and band edges.
  - WebP width truncation (16,385×1, 20,000×1) and the 65,535-wide overflow.
  - TIFF encoder classes from the #147 note: raw strips under the Deflate tag, a short buffer, a 4 GiB offset, a zero side, a 5,000-page chain, an extra tag.

  The APNG declared frame count's encoder side is a guard test, and its decoder entry is already `cve-lab`'s.
- **Fuzz**: the verifier (stream and step, with random params including every flag and layout), identify (with the JPEG 2000 and RAW magic rows, the ISOBMFF brand rows and the SVG prologue rule), every decoder, every encoder fed by valid IR in every layout and page shape it accepts (`fuzz/encode_<name>`, including the in-house PNG and TIFF writers and `opencdr-zlib`), and the pinned upstream fuzz suites of `image-webp`, `jpeg-encoder` and `webp-lossy`.
- **Conformance**: the Lean and Rust verifiers differential-tested (OD-3), plus `make proofs` (ADR-0004 decision 6); cross-host byte identity on the image ladder, in every layout; the resource measurement (§6), including the band terms flat when `N` doubles.

**`TESTING_PLAN.md` stories** (pure stories, human-gated): the proposal awaiting the owner on #127 (`TESTING_PLAN.md` §2, IMG-1 to IMG-15) carries this design, including the kinds and accepted input formats of #126; it replaces the list this section held before #126.

## 9. Vertical implementation slices

Each is blocked on the `TESTING_PLAN.md` validation above, ships with its decoders' corpus entries and fuzz targets, and is verified with `make fast-check`.

1. **Walking skeleton: PNG in, PNG out, Rust host and CLI.** `opencdr-ir` with the **whole** v1 grammar (pages and all eight layouts), `Meta` rules and predicate tables included (the accepted set never changes under `ir_version = 1`); the verifier module behind §4.2's exports (until #87 lands, the Rust reference built `no_std` for `wasm32-unknown-unknown` with `-C target-cpu=mvp`, so it has no bulk memory and passes the same load check); `opencdr-policy` (with `Alternatives` parsing, `kind` and `input_formats`, and the output capability table), `opencdr-guest`, `opencdr-pixels` (fit, resampler, orientation, channel, depth and alpha conversion); identify guest with the six no-decoder formats and their seven rules (HEIC, HEIF, AVIF, vendor-magic camera RAW, JPEG 2000, SVG; §4.3); PNG decoder and encoder at 8 and 16 bit (the encoder is the in-house writer over `opencdr-zlib`, with no `flate2`; 16-bit output only once its exact decode test passes; ADR-0002 decision 7); `opencdr-host` (lockstep, close rule, load check, the alternatives loop); CLI with pipes, `--or`, `--name` and exit codes; hostile guest; `cargo tree` edge gate (including: each decoder module links only its own format's parser). Defaults provisional until slice 2's budgets. Stories IMG-1 (PNG), IMG-2, IMG-3, IMG-6, IMG-9 (PNG), IMG-10, IMG-11, IMG-12, IMG-13, WALL-1–4, HOST-3, RES-3, CVE-3 (verifier).
2. **Default output and the C-backed decoders.** WebP encoders (`webp-lossy` for lossy, with no fallback, and `image-webp` for lossless, each behind its row of the encoder trust gate), JPEG and WebP decoders (C-backed, toolchain and import gate), colour conversion (planned as its own colour epic by #189, its first code task blocked by the `kind:human` licence and patent review: `opencdr-colour`, source acceptance, the ICC allow-list, the generator, tone mapping, the report word, generated output profiles, colour resource terms; stories COL-1, COL-2, COL-4 to COL-9 for the enabled rows; COL-3 not in this release: it lands with the ADR enabling rows 5 and 6), the `jpeg-encoder` JPEG output behind its trust gate, resource models and `make budgets` with generated defaults (per alternative and summed), the coverage ledger. Stories IMG-1, IMG-8, IMG-9, IMG-12 (WebP refusals), RES-1, RES-2, RES-4, CVE-1 and CVE-2 for these formats.
3. **GIF, BMP, TIFF, pages, animation and metadata.** The three Rust decoders, page and frame pre-scans, canvas composition, every TIFF page, TIFF output through the in-house writer behind its trust gate (#208), APNG and animated WebP output (the in-house RIFF muxer over the still encoders), `opencdr-metadata` readers and writers, `external` metadata. Stories IMG-1, IMG-4, IMG-5, IMG-7, CVE-1 for these formats.
4. **Three hosts.** Python extension and Node addon over `Host`, deny tests, cross-host byte identity, hash-pinned modules, THIRD-PARTY notices. Stories HOST-1, HOST-2, DX-1, DX-2.

## 10. Review resolution

| Finding | Resolution |
|---|---|
| arch B1, sec 3: deadlock on early exit | §4.1 close rule: guards close the handoff on every exit, encoder `read` without `End` traps, waits bounded by the deadline |
| arch B2: outcome depends on scheduling | lockstep (§4.1): one VM runs at a time, first failure in data order; 1,000-run test (§8) |
| arch 3, sec 3: two or three frames in the host | lockstep makes the verifier's input and the encoder's window one host copy; step 4 of §4.2 forbids a second read of decoder memory |
| arch B4: stateful verifier not shown implementable | the verifier is a pure step function; the host round-trips a 64-byte state; fresh instance per document; 2²⁰-frame stress test |
| arch 5: verifier traps reported as `internal-error` | a non-resource verifier trap is `invalid-ir`; hostile `u32` ≥ 2³¹ cases added |
| arch 6, sec 6: predicate gaps | §4.7 states its relation to U2 as a rejected alternative, adds the ZWNJ joining branch, names the selector ranges and files, states the `NFC_QC = Maybe` exclusion; decoders drop failing fields; artifact check is a gate |
| arch 7: frame count unknown up front | counting pre-scan in animated decoders, charged to `fuel_decode`; Q3 since answered (#128) |
| arch 8: table ownership cycle, metadata writers | §4.9: `opencdr-ir` owns the shared tables; `opencdr-metadata` writes (the crate's name in the code, #223); `ir-contract` rule 9 superseded as stated |
| arch 9: composition root | `Host::new` (§4.1) |
| arch 10, 11: slice order and size | the full grammar is in slice 1; corpus and fuzz travel with each decoder; WALL and HOST-3 in slice 1; CVE-2 in slice 2. Splitting slice 2 further was declined: the brief asks for 3–4 slices; slice 2 stays one gate with two decoders |
| arch 12: `ir_bytes` constant, encoder class change | superseded by #128: `24 + M + Σ_p (36 + …)`; §6 states the class change |
| sec 1, 7; DX 2: overclaims | §5 rewritten: input-chosen structure impossible, decoder-chosen byte patterns in pixels and context characters not covered, CVE-2023-4863 moved to bounded, CVE-2023-1999 limited to memory corruption |
| sec 2: verifier store limits, acceptance rule, dirty window, params | §4.2 verifier paragraph |
| sec 4: checked-import gaps | §4.2 steps 1–3 and refusal paragraph (fuel set to 0, non-zero per-call debit, saturating arithmetic) |
| sec 5: per-op cap left open | ADR-0003: the verifier and identify modules carry no bulk instruction (load check); C-backed modules avoid them where the toolchain allows; every other module is bounded by the memory cap, with the worst latency on the generated page; Q6 for a tighter cap |
| sec 8: identify trust | §4.3 says "per kind, while identify is honest"; R10 names every VM |
| sec 9: C guest `unsafe` boundary | §4.3 allocator, overflow, stack-first and CI rules |
| sec 10: encoder dependency trust | §5 encoder trust gate |
| sec 11, arch 2: test gaps | §8 lists |
| DX B1: no typed result | §1 result table and per-host branches; `fitted` and `encoder` fields |
| DX 3, 4: CLI craft and messages | §1 pipe example, `--metadata-out`, exit codes, per-code `change:` table, code definitions |
| DX 5: `quality` default vs `png` | only explicit settings conflict |
| DX 6: memory naming and `budget` | per-VM wording, process total formula, `opencdr budget` specified |
| DX 7: guest contract | §4.2 guest contract table; ADR-0001 no longer says "one function" |
| DX 8: `policy.toml` | sample and parsing rules in §1 |
| DX 9: owner questions inside ADRs | moved to §11; ADRs mark the affected decisions "pending Q-n" with the default |
| DX 10: diary and missing colour term | dispositions and the crate snapshot moved here (§6, §11); colour term added to ADR-0003 |
| DX 11: published pages contradict the design | follow-ups for `policy.md`, `guides/images.md`, `reference/resources.md` (outside this task's paths) |
| DX 12: fallback encoder changes output | `Disarmed.encoder`; a fallback is a documented output change |
| re-check arch N1: verifier fuel classified twice | verifier fuel and deadline are host records like any VM's |
| re-check arch N2: closed handoff untyped | "peer closed before End" → `invalid-ir`; an encoder that ends first keeps its outcome; both in §8 |
| re-check arch N3: 64-byte state unspecified | state v1 table (40 bytes since #128); the heap claim is a slice-1 stress gate |
| re-check arch N4: import-time default `Host` | convenience `disarm()` builds a `Host` per call; nothing at import |
| re-check DX: MAJORs 3–12 unconfirmed | each mapped in this table; the CLI sidecar beyond `--metadata-out` and the published pages are follow-ups |

**Amendment #128.** The review-sec bound gaps raised against the owner answers on #125, each closed by a rule, its enforcement point and its test:

| Gap | Rule | Enforced in | Test (§8) |
|---|---|---|---|
| a. `frame_count` unbounded once the pixel total is gone | the host's cumulative `max_ir_bytes` before every copy is the one bound on declared page and frame counts; encoders never allocate from a declared count; the verifier only counts against them (`u32`). A verifier-side total was rejected (ADR-0002 rejected alternatives; ADR-0004 decision 3) | checked import (ADR-0001 decision 4); every encoder and the guest stream reader | declared counts 2³²−1, stream past the cap and stopped early; encoder high-water mark |
| b. params carry no layout or page permission | `flags` bits 8–15 = the policy's layout code, bit 4 = alpha twin allowed (`auto` only), bit 3 = pages permitted, bit 0 = animation permitted; each permission is policy ∧ target capability | verifier, every `ImageHeader`; decoder options share the encoding | layout `6` under params `3`; twin without bit 4; `page_count = 2` without bit 3 |
| c. band bound for 16-bit layouts | `BAND_BYTES = 524_288 >= 65_535 × 8`; `band_rows >= 1` is a kernel-checked fact; 16-bit samples little-endian, lengths a multiple of the sample size by derivation | spec (`layoutsFit`), verifier band length, checked import `8 + BAND_BYTES` | widest RGBA16 page; odd 16-bit band |
| d. one size for all frames, no pages | one `ImageHeader` per page with its own size, frame and loop counts; `page_count` in the first header, `0` later; per-page `band_rows`; layout and metadata per document | verifier grammar (§4.4) | page-count, later-header and two-width cases |
| e. text failure semantics | the verifier refuses the whole stream; only honest decoders drop a field | verifier `Meta` step | each text rule broken in a hostile stream (`invalid-ir`) and in an inert file (`Disarmed`, field dropped) |

Reviews of the amendment draft (review-sec, review-arch, review-dx), and the owner's colour-space update:

| Finding | Resolution |
|---|---|
| sec 1: no encoder memory term per page or frame | ADR-0003: `k_pg × N` (TIFF), `k_fr × F` (animated WebP), linear in what was read; R16 test asserts it |
| sec 2: alternatives multiply CPU, no cap on N | at most 8 alternatives, usage error beyond (owner decision Q10); worst case stated in ADR-0003 decision 11 |
| sec 3, dx 3: result fields without a verified source; page 1 only | `Disarmed.pages` is one `{width, height, frames}` per page read from verified headers (`host_result`, ADR-0003); `fitted` and `background_applied` are labelled decoder reports; status `9` lie test |
| sec 4: strict keys only decoder-enforced | §4.2 and §5 list wall-enforced keys versus honest-decoder courtesies |
| sec 5, arch 3: skip invariant overstated | ADR-0001 decision 11 and ADR-0003 decision 11: a skip never changes the winner; skipped reasons are derived |
| sec 6: stale buffers across attempts | host buffers fresh per attempt (ADR-0001 decision 11); test in §8 |
| sec 7: `auto` sizing | `C` at the alpha twin (ADR-0003 decision 1) |
| sec 8: polyglot routing | offset-0 magics before ISOBMFF (§4.3); polyglot corpus entry |
| sec 9: IFD loops in O(1) | Floyd cycle detection in the pre-scan |
| sec 10, 11, 12 | shared-strip corpus entry; huge page and frame counts under "not covered"; concrete TIFF gate checks (ADR-0002 decision 7) |
| arch 1: stale text predicate | §4.7 and ADR-0002 decision 5 rewritten to ADR-0004 decision 9 |
| arch 2: Lean delta not listed; version | ADR-0002 decision 8 lists the delta and says this amendment defines v1 before T1/T2/T4 are proved |
| arch 4: TOML parser in `opencdr-policy` | `opencdr-policy-file` leaf crate over `toml`; `opencdr-policy` keeps `from_pairs` and no parser dependency |
| arch 5: slice-1 verifier versus load check | the Rust reference is built `no_std`, without bulk memory, until #87 |
| arch 6: dangling ADR-0004 links | plain references "(PR #130, lands with #86)" |
| arch 7: colour-space option width | options bits 16–31 |
| arch 8, 9, 10, 12, 13 | stale §10 rows marked; `&Alternatives` everywhere; precheck (a) relabelled; one status-to-code table; added tests; R13–R16 after R12; TIFF example marked "after the trust gate" |
| arch 11: Q9 settled | narrowed: the developer chooses one layout (#125); `auto` on pages that differ is one layout per document (owner decision Q9) |
| dx 1: 1-based `index` | renamed `position` on `matched` and `reasons` |
| dx 2: `reasons` only on one code | present on every `Rejected`, empty unless `no-alternative-accepted` |
| dx 4, 5, 6, 7, 8: TTY, sidecar, `--or` with `--policy`, construction errors, effective names | §1: `-` is stdin, stdout on a TTY is a usage error; `external` ⇔ `--metadata-out fields.json`; `--or` with `--policy` is a usage error; typed `UsageError`; effective names unique |
| dx 9, 10, 11, 12, 13 | `allowed` list beside a scalar `limit`; usage-error versus rejection rule in §1; `unsupported-format` change line has no iPhone path (superseded: the §1 HEIC, HEIF and AVIF `change:` line carries it); `budget --format` optional; `input_format` on every rejection after identification |
| re-check sec 1–4: skip overclaim, tone mapping as a wall property, depth pair enforcement, bit history | "for an honest decoder" wording in ADR-0001 and ADR-0003 decision 11; tone mapping labelled a decoder courtesy; `Params.ok` checks the depth pair (in `SafeIR_v1`); bit history clarified |
| re-check dx 1–6: Rust builder errors, empty remedies, disabled targets, reserved pairs, usage criterion, Q11 default | `.build()?` returns `UsageError`; `allowed` lists only enabled targets and an empty list has its own change line; reserved pairs and the criterion in §1; Q11 states its default |
| owner: more colour spaces, HDR | ADR-0002 decision 3: closed `ColorSpace` table, codes 1–2 enabled, 3–8 reserved, minimum depth per row, `output-not-available` naming `color_space`. The reserved `tone_mapping` (`none` refuses) and "no conversion math" are superseded by #189 (row below) |
| owner (#139, #195) and conductor, via #189: colour | ADR-0002 decisions 3, 6, 7: `tone_mapping` `bt2408` (default), `reinhard`, `clip`, `none` (refuse; `allowed` = the mappings); sources by closed `cICP` tuples, the ICC allow-list (length, SHA-256), `sRGB`, sRGB-like `gAMA`/`cHRM` or none (read as sRGB, `source_color_assumed`), else `unsupported-color` (status `12`); own integer engine, linear-light HDR resampling, `desaturate`, 1-code budget; report word in the success status (§4.2); generated output profiles; HDR rows only as 16-bit PNG with `cICP`; and (owner clarification on #3) `output_format = "jpeg"` behind the `jpeg-encoder` trust gate. IR, `VerifierParams`, `SafeIR_v1`, `Profile.colorSpaces` and `proofs/` unchanged |

Reviews of the #189 draft (review-sec, review-arch, review-dx), resolved in one pass:

| Finding | Resolution |
|---|---|
| dx B1: "reserved `cICP`" contradicted the PQ/HLG accept rows | "a `cICP` tuple outside the accept table (unknown code, narrow range, `2` in one field)" in ADR-0002 decision 3 and §1 |
| arch B1: COL-3 silently undelivered | stated in ADR-0002 decision 3 and slice 2: COL-3 lands with the ADR enabling rows 5 and 6; owner confirmation requested |
| sec 1: "no input profile byte in the output" overclaimed | narrowed to no ICC structure, profile name or input-chosen colour description; samples stay arbitrary (§5, R18, ADR decision 3) |
| sec 2: R14, R17, R18 read as wall rules | each marks its honest-decoder part; R17 names `color_space` as the only wall-checked colour field |
| sec 3: cap "before any byte is hashed" unmeetable for inflated and APP2 lengths | running count against the longest listed length, declared sizes compared first, no allocation from a declared length, one code per case |
| arch 2, 3: output descriptions in `opencdr-ir`; acceptance split across decoders | new `opencdr-colour` crate: one pure acceptance function, tables, output constants; `opencdr-ir` unchanged |
| arch 4: report reused reserved IR codes | `SourceColour` is its own enumeration (in `opencdr-colour`), not the IR code space |
| arch 5: no licence and patent gate | `kind:human` review blocks the colour epic's first code task (ADR decision 3, slice 2) |
| dx 2: `assumed-srgb`, `mixed` as colour-space values | `source_color_space` is a row name or absent (pages differ), plus `source_color_assumed` |
| dx 3: CLI note hid assumed sources (COL-6) | printed unless the source declared exactly the target and nothing was applied; prefixed "decoder reports" (sec 6) |
| dx 1: `allowed` defined as targets only | "the values that would succeed": output formats, or mappings for `key: tone_mapping` |
| dx 5, arch 11: tests lacked story ids and COL-1/5/6 cases | §8 colour bullet names COL ids and adds them, plus a hash-different profile and the admission oracle |
| sec 4, 5, 7, arch 8, 9: report check timing, sign bit, `mixed`, status order | checked after `End`; sign bit in bits 24–31; under `255` only the mapping rule; `12` after `1`, `11`, before `2`–`10`; `10` before any IR |
| arch 12, 14, 15, 17; dx minors | `sha2` named and inventoried; Lean change data-only with Rust table, differential and constants listed; "refuse, not ignore" recorded; generator in `tools/` with a regenerate-and-diff target; note text, change line, `ToneMapping::None` never in a result, `adobe-rgb` wording, `none` refuses |
| left to the strategist, the owner or follow-ups | strategist (2026-12-06): the code is spelled `unsupported-color` (it was `unsupported-colour`); `gAMA`/`cHRM` tolerance kept; COL-3 not in this release; licence and patent gate approved; generated Display P3 profiles confirmed. Owner: common profiles on the allow-list (Q14). Follow-ups: ADR-0001 and ADR-0003 entries, `docs/policy.md` (arch 6, 7, 16) |
| owner (#126): policy kinds replace `allow`, `pages`, `animation` | §1: required per-alternative `kind` (`image`, `pages`, `animation`), optional `input_formats`, `output_format` default by kind, new `format-not-allowed`; statuses `5`/`7` keyed `kind`; output-versus-kind refused from the policy alone; flags derived from the kind (ADR-0001 decisions 3, 7, 8, 11; ADR-0002 decisions 4, 6). IR, ABI, `SafeIR_v1` and budgets unchanged. Rows above that name the removed keys are history. Reviews: sec 1, 2 (lying `5`/`7` skips other kinds; `5`/`7` with its own bit set) → skip only from statuses the flags exclude, else `invalid-ir`, lying-status wording corrected in ADR-0001, ADR-0003 and §5; sec 3, 4 → `input_formats` labelled a host rule on the identify id, decoder modules link one parser (slice-1 edge gate), one validating constructor builds flags and options; sec 5 → container from verified counts (ADR-0002 decision 6); sec 7 → `kind-not-allowed` outside the M1 ledger; arch 1 → `allowed` lists gated targets only; arch 2, 3 → id once, mapped per alternative, policy-only checks after identification refusals (IMG-11); arch 6, 7, 9, 11, 14 → M2 wording, "once TIFF ships", derivations listed in ADR-0002, story list points to #127, `Kind` versus IR `kind` in §4.9 |

**Amendment #209** (the encoder trust gate notes of #123 and #147; conductor decisions, which the owner may override). Frames, fields, constants, `VerifierParams`, `SafeIR_v1`, the guest imports and signatures, and `proofs/` are unchanged. The encoder's status set gains `2` (§4.2).

| Decision | Where |
|---|---|
| TIFF through the in-house classic writer over `miniz_oxide` and `adler2`; the `tiff` encoder rejected; each page's IFD before its strips (the encoder's `write` cannot seek); a 4 GiB − 1 MiB ceiling as `output-bytes-exceeded` (Q16) | ADR-0002 decision 7; ADR-0003 decisions 3 and 5 |
| `image-webp` lossy fallback withdrawn (Q17); animated WebP through the in-house muxer | ADR-0002 decision 7; §11 |
| PNG and APNG through an in-house writer sharing `opencdr-zlib` with TIFF (note OD-8 C, all the way; B rejected since `png`'s header writer keeps `flate2` linked); 16-bit PNG only after an exact decode of all four 16-bit layouts | ADR-0002 decisions 6 and 7 |
| The maximum side of each target into the validating constructor (Q15) | ADR-0002 decision 6; §1; §5 |
| Gate conditions as acceptance conditions, with not-yet-run items as gates; allow-lists that admit the generated colour description and the `keep` EXIF; guards as status `6` | ADR-0002 decision 7; §5; §8 |
| Encoder memory rows (WebP whole-picture budgets, PNG three rows, TIFF page buffer, JPEG one MCU row) | ADR-0003 decisions 3 and 4; §6 |

**Amendment #228** (the pinned ICC allow-list of research #201; conductor decisions, which the owner may override; accepted by the strategist, 2026-12-06). Frames, fields, constants, `VerifierParams`, `SafeIR_v1`, decoder option bits and statuses, the `unsupported-color` code and text, and `proofs/` are unchanged; there is still no ICC parser.

| Decision | Where |
|---|---|
| The allow-list is the 23 `admit` entries of `profiles.toml` (10 sRGB, 7 Display P3, 3 Adobe RGB (1998), 3 Rec.2020), not four profiles; Q14's default is option (b), applied by conductor decision | ADR-0002 decision 3; §1; §4.9; §11 |
| An entry for an existing row is a data change (oracle run, then pin); a new source row, a second curve for a row or a raised read cap is an ADR | ADR-0002 decision 3; ADR-0003 decision 1 |
| Admission by the lcms2 oracle with black-point compensation (`needs_black_scaling` per entry, never the perceptual intent); 1 code where every channel is at least 16/255, 2 below (Adobe RGB pure-green edge, 1.5 codes); Rec.2020 is the BT.2020 OETF only, gamma-2.4 profiles stay refused | ADR-0002 decision 3; §8 |
| Carrier rule "a length in the list, hashed once" (18 distinct lengths); read cap and `L_max` = longest listed length, 60,960 B, unchanged; the deferred 60,988 B and 63,868 B entries wait for an ADR | ADR-0002 decision 3; ADR-0003 decision 1; R18 |
| Entries with no stated licence pinned by hash only, bytes fetched at test time; the 3,144-byte HP/Microsoft sRGB profile pending a hash | ADR-0002 decision 3; §8; §11 Q14 |

## 11. Open owner questions

Q1 and Q6 have a default the design uses until answered; Q11, Q15 and Q16 are decided (Q11 in #189; Q15 and Q16 by conductor decision recorded in #215 (owner may override)). None blocks slice 1, except that Q1 blocks slice 4. Q17 blocks only the default output for `kind = "image"` and `"animation"`, and only if `webp-lossy` fails its gate (#209). Q2 to Q5 and Q7 to Q10 are answered; Q12, Q13 and Q14 have a default applied by conductor decision.

- **Q1 Python packaging.** (a) a native extension embedding `opencdr-host` and a statically linked lean wasmtime (**recommended**: one host implementation, identical rejections by construction); (b) a lean `libwasmtime` shared library driven by Python code that re-implements the host rules.
- **Q2 16-bit samples.** Answered on #125: developer-chosen `bit_depth` 8 or 16 with `channels`, eight closed layouts (§4.4).
- **Q3 Animation under `fit`.** Answered on #125: every frame fits the box; no animation-wide pixel budget, no frame cap.
- **Q4 Bidi marks.** (a) LRM, RLM, ALM open no scope and are allowed anywhere (**recommended**); (b) only inside an isolate.
- **Q5 Multi-page TIFF.** Answered on #125: pages are refused unless kept whole by an alternative of `kind = "pages"` (since #126; was `pages = "all"`), written to a multi-page target (TIFF in M1); never the first page only.
- **Q7 Text with `NFC_Quick_Check = Maybe` code points** (found at #86; **resolved** by the strategist in ADR-0004 decision 9: option (b), extended to `ccc > 0` marks after a starter without a decomposition, which covers the nukta and al-lakuna). Rule 2 refuses all of them, which drops ordinary Bengali (U+09BE), Tamil (U+0BBE), Malayalam (U+0D3E), Oriya, Kannada and Telugu vowel and length signs, Sinhala al-lakuna (U+0DCA, a virama, so Sinhala ZWJ conjuncts never pass), the Devanagari nukta (U+093C) and Hangul conjoining jamo. (a) keep, documented, field dropped; (b) admit a `Maybe` code point of `ccc = 0` when no primary composite exists for (previous code point, it), which is exact for those characters and needs one pair table and Hangul arithmetic (**recommended**); (c) a full NFC check in the verifier.
- **Q8 Refusing instead of flattening alpha.** Answered (#149): `background = "reject"` gives the rejection `alpha-not-allowed` with `key: background`.
- **Q9 `channels = "auto"` on pages that differ.** Answered (#150): one layout per document, the alpha twin on every page if any page declares alpha.
- **Q10 Longest list of alternatives.** Answered (#151): at most 8, a usage error beyond.
- **Q11 HDR output formats.** Decided in #189 (conductor, accepted by the strategist; owner may override): 16-bit PNG with `cICP` only, when an ADR enables rows 4–8; TIFF has no `cICP` code point, and an HDR-native format (AVIF, JPEG XL) would be a new encoder behind the trust gate. Nothing in M1 depends on it.
- **Q12 TIFF-based camera RAW** (#152). Default applied by conductor decision, owner may override: (b), TIFF-decoder status `11` from RAW markers, mapped to `unsupported-format` (`raw`) (§4.3).
- **Q13 Identify prefix for SVG** (#152). Default applied by conductor decision, owner may override: (b), a 256-byte identify prefix for every rule (ADR-0001 decisions 2 and 7).
- **Q14 Which ICC profiles count as sRGB and the other source rows** (#189, #195). Default applied by conductor decision (#228), owner may override: (b), a curated list for rows 1–4, each entry admitted only when the lcms2 oracle shows it equals its row within the admission tolerance (ADR-0002 decision 3), still matched by length and hash with no ICC parser. The list is the 23 `admit` entries pinned by research #201 (ADR-0002 decision 3); (a), the four profiles of #195, is superseded. The 3,144-byte HP/Microsoft sRGB profile (named `sRGB IEC61966-2.1`) is pending: no licence-clean copy was found, so it has no hash and such photos are refused as `unsupported-color`. *Optional owner action:* post the length and `sha256sum` of `C:\Windows\System32\spool\drivers\color\sRGB Color Space Profile.icm` from a Windows install (the file is never committed); adding the entry is then a data change after the oracle runs on it.
- **Q6 Per-operation length cap for modules that keep bulk instructions** (Rust `std` guests, possibly C-backed ones). (a) the memory cap (**recommended**; one operation moves at most `max_memory`, about 30 ms at 256 MiB measured); (b) a 1 MiB cap by rebuilding Rust `std` without bulk memory (nightly-only today) or moving to `no_std` codecs.
- **Q15 `max_dimensions` above a target's maximum side** (#209). **Decided: (a)** by conductor decision recorded in #215 (owner may override). Lossy WebP holds at most 16,383 pixels per side and lossless WebP 16,384. The safety part is decided: the validating constructor passes `min(max_dimensions, max side)` to the decoder and the verifier, so a wider page is `invalid-ir`.
  - (a) **Effective box** (**decided**). The output fits inside the smaller box and the result reports `fitted`. Under `oversize = "reject"`, a wider page is `dimensions-exceeded` with `limit` = the target's side. The reason names the source of that limit ("lossy WebP side limit"), and the `change:` line, generated from the target, names `--oversize fit` or another `--output-format`, never a larger `--max-dimensions`. The public guide and quickstart change lines follow.
  - (b) A usage error when an explicit `max_dimensions` is larger than the side, naming the key and the maximum. This needs a stated exception to §1's usage-error criterion, "a ceiling of the chosen target, known at policy load", because the value has a meaning for other outputs. The generated default is the effective box either way.
  - (c) `output-not-available` (`key: max_dimensions`). This refuses every input, even a 100×100 one, for a box the developer meant as an upper bound.
- **Q16 TIFF output ceiling** (#209). **Decided: (a)** by conductor decision recorded in #215 (owner may override). Classic TIFF stops at 4 GiB. The host applies `min(max_output_bytes, 4 GiB − 1 MiB)` to a TIFF target; the writer also checks before each IFD and returns encoder status `2`. Going over either check is `output-bytes-exceeded` with the applied limit; there is no new code. When the ceiling applied, the reason says "classic TIFF ceiling" and the `change:` line names another output format. Decided: an explicit `max_output_bytes` above 4 GiB with `output_format = "tiff"` is also a usage error at policy load, naming the key and the maximum.
  - (a) Yes (**decided**): the developer learns the ceiling before any input is read. Like Q15(b), this needs the same stated exception to §1's criterion.
  - (b) No: the applied limit is reported when it is reached (not taken).

  The review-dx alternative, `key: output_format` for this refusal, was not taken: the conductor chose the existing code and key. BigTIFF stays out of M1 either way.
- **Q17 Default output if `webp-lossy` fails its gate** (#209, note OD-2). The owner's answer on #112 named `image-webp` as the fallback; #209 withdraws it on the gate's evidence (decision 7), so it comes back here. Without a fallback, lossy WebP would be `output-not-available`, and with it the default output of `kind = "image"` and `"animation"`.
  - (a) **Recommended**: the release is blocked until `webp-lossy`'s gate passes, and the default stays WebP.
  - (b) For that release the default changes per kind, once those targets' own gates have passed (PNG's 8-bit gate is pending too): `image` → `png` (lossless, larger) or `jpeg` (lossy, no alpha), and `animation` → `png` (APNG).
  - (c) Keep `image-webp` lossy as #112 answered, behind four guest guards (quality, exact length, sides at most 16,383, the 65,535-wide overflow), at the lowest quality of the encoders compared (not recommended; ADR-0002 rejected alternatives).

  A default changes only by the owner's answer, and the change shows in the release notes and in every result's `Disarmed.format` and `encoder`.

`webp-lossy` maturity (OD-5 check, updated by #209): licence MIT OR Apache-2.0; `forbid(unsafe)`, no dependencies with `simd` and `vp8l` off; within 0.2 dB of libwebp on three photos; published 2026-12-02 with 41 tests and one crates.io owner (vendored and re-gated on every version change, C7); zero aborts in 178 hostile cases; byte-identical on x86_64 native and V8 for three fixtures; working memory about 7.3 B/px. Fuzzing, wasmtime identity and allocation failure are still gates to pass. It ships only through ADR-0002 decision 7, with **no fallback**: if it fails, lossy WebP is `output-not-available` and the default is Q17.
