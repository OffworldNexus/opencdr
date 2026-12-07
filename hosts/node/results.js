// The result of a call. The native `{ json, bytes }` becomes a frozen object: `status: "disarmed"` with the output bytes,
// or `status: "rejected"` with the stable code, the setting that changes it, the limit and the change to make. Only a
// usage error throws. No policy work happens here; every field is the value the native host reported.
import { OpencdrError, UsageError } from "./errors.js";

/** Turns the native `{ json, bytes }` of one call into the result object, or throws the usage error it carries. */
export function resultOf({ json, bytes }) {
  const out = JSON.parse(json);
  switch (out.status) {
    case "usage":
      throw new UsageError(out.message, { key: out.key, valid: out.valid });
    case "rejected":
      return Object.freeze({
        status: "rejected",
        code: out.code,
        key: out.key,
        limit: out.limit,
        allowed: Object.freeze([...out.allowed]),
        inputFormat: out.inputFormat,
        why: out.why,
        change: out.change,
        message: out.render,
        reasons: Object.freeze(out.reasons.map((entry) => Object.freeze({ ...entry }))),
      });
    case "disarmed":
      return Object.freeze({
        status: "disarmed",
        bytes,
        format: out.format,
        matched: Object.freeze({ ...out.matched }),
        fitted: out.fitted,
        backgroundApplied: out.backgroundApplied,
        metadataDropped: out.metadataDropped,
        pages: Object.freeze(out.pages.map((page) => Object.freeze({ ...page }))),
        colorSpace: out.colorSpace,
        sourceColorSpace: out.sourceColorSpace,
        sourceColorAssumed: out.sourceColorAssumed,
        toneMappingApplied: out.toneMappingApplied,
        gamutMappingApplied: out.gamutMappingApplied,
        encoder: Object.freeze({ ...out.encoder }),
      });
    default:
      throw new OpencdrError("the OpenCDR host returned an unknown outcome");
  }
}
