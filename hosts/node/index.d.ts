// Types of the OpenCDR Node host. A policy is a plain object with the keys in camelCase; `kind` is required.

/** One alternative's policy. Every key is optional except `kind`. Sizes are a number of bytes or text such as `"4MiB"`. */
export interface Policy {
  name?: string;
  kind: "image" | "pages" | "animation";
  inputFormats?: ("png" | "jpeg" | "gif" | "webp" | "bmp" | "tiff")[];
  maxDimensions?: [number, number];
  maxPixels?: number;
  oversize?: "fit" | "reject";
  channels?: "auto" | "gray" | "gray-alpha" | "rgb" | "rgba";
  bitDepth?: 8 | 16;
  colorSpace?: "srgb" | "display-p3";
  toneMapping?: "none";
  background?: string;
  metadata?: "none" | "keep";
  metadataGroups?: ("camera" | "lens" | "author" | "capture-time" | "exposure" | "gps")[];
  outputFormat?: "webp" | "png" | "jpeg" | "tiff";
  quality?: number;
  lossless?: boolean;
  maxInputBytes?: number | string;
  maxIrBytes?: number | string;
  maxOutputBytes?: number | string;
  maxMemory?: number | string;
  maxFuel?: number;
  maxTime?: string;
}

/** One page of the output. */
export interface Page {
  readonly width: number;
  readonly height: number;
  readonly frames: number;
}

/** The encoder that wrote the output. */
export interface Encoder {
  readonly name: string;
  readonly version: string;
}

/** The alternative that produced the output: 1-based position and effective name. */
export interface Matched {
  readonly position: number;
  readonly name: string;
}

/** A disarmed document. `bytes` is the only output to release. */
export interface Disarmed {
  readonly status: "disarmed";
  readonly bytes: Buffer;
  readonly format: "webp" | "png" | "jpeg" | "tiff";
  readonly matched: Matched;
  readonly fitted: boolean;
  readonly backgroundApplied: boolean;
  readonly metadataDropped: number;
  readonly pages: readonly Page[];
  readonly colorSpace: string;
  readonly sourceColorSpace: string | null;
  readonly sourceColorAssumed: boolean;
  readonly toneMappingApplied: string | null;
  readonly gamutMappingApplied: string | null;
  readonly encoder: Encoder;
}

/** One alternative's refusal of a list. */
export interface RejectionReason {
  readonly position: number;
  readonly name: string;
  readonly code: string;
  readonly key: string | null;
  readonly limit: number | [number, number] | null;
  readonly allowed: readonly string[];
  readonly change: string;
}

/**
 * A refused document. `code` is stable; `key` is the setting that changes it (null when none does); `limit` is its
 * scalar in the key's unit (bytes, milliseconds, fuel units, pixels) or `[width, height]`; `message` is the rendered
 * text: what, why and the change to make.
 */
export interface Rejected {
  readonly status: "rejected";
  readonly code: string;
  readonly key: string | null;
  readonly limit: number | [number, number] | null;
  readonly allowed: readonly string[];
  readonly inputFormat: string | null;
  readonly why: string | null;
  readonly change: string;
  readonly message: string;
  readonly reasons: readonly RejectionReason[];
}

/** The base of every error OpenCDR throws. */
export class OpencdrError extends Error {}

/** The policy is wrong: thrown before any input is read. `valid` lists the valid choices in camelCase. */
export class UsageError extends OpencdrError {
  readonly code: "usage";
  readonly key: string | null;
  readonly valid: readonly string[];
}

/** One compiled host of the embedded modules, reused for every document. */
export class Engine {
  constructor();
  /** Disarms on the libuv thread pool. Resolves a `Disarmed` or `Rejected`; rejects with UsageError or a TypeError. */
  disarm(input: Uint8Array, policy: Policy | Policy[]): Promise<Disarmed | Rejected>;
  /** Disarms on the calling thread. Returns a `Disarmed` or `Rejected`; throws UsageError or a TypeError. */
  disarmSync(input: Uint8Array, policy: Policy | Policy[]): Disarmed | Rejected;
}

/** Disarms `input` under `policy`, on an Engine built for this call. Keep an Engine for more than one document. */
export function disarm(input: Uint8Array, policy: Policy | Policy[]): Promise<Disarmed | Rejected>;
