## Goal
PDFs in, safe PDFs out, **without rasterization**: the PDF's drawing code is executed into a safe subset that serves as the IR, and a fresh PDF is written from it (0.2.x).

## Context
- `docs/VISION.md` milestone M2 and open questions on PDF text/fonts and interactivity; `ARCHITECTURE.md` §7.
- Starts after M1's gate; reuses the image pipeline for embedded pictures and the same IR family, verifier, budgets and corpus machinery.
- Historic bug classes to cover (the cve-lab curates and verifies the list): font-program exploits, JBIG2/image-filter overflows, JavaScript and launch/URI actions, embedded files, remote-resource leaks (UNC/URL fetches), object-stream and xref bombs, page-tree recursion, filter chains, incremental-update tricks, polyglots.

## Exit criteria
- PDF content is executed into a safe subset (page geometry, vector paths, clipping, colours, images, text per the accepted font decision) and written back as a fresh PDF; nothing is rasterized.
- No JavaScript, actions, embedded files, form scripting, encryption tricks, remote resources or revision history survive.
- Page-streamed resource model (O(page)) documented and measured; page-count caps and bombs are clean rejections.
- Fidelity against a reference renderer within a recorded tolerance.
- 100 % of the curated PDF CVE and bug-class list covered on every host; fuzz targets for the PDF parser and interpreter.

## Acceptance
- [ ] Milestone gate by `strategist`: `RELEASE_READY: 0.2.0`.
