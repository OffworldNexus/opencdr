// The errors of the Node host. Only a usage error throws: a wrong policy, raised before any input is read. A document the
// policy refuses is a returned `Rejected` object (`status: "rejected"`), not an error. `OpencdrError` is the base of
// the thrown errors, and is thrown for an unexpected fault of the host itself.

/** The base of every error OpenCDR throws. */
export class OpencdrError extends Error {
  constructor(message, options) {
    super(message, options);
    this.name = new.target.name;
  }
}

/** The policy is wrong. `key` names the setting (null when no key is at fault); `valid` lists the valid choices in Node's
 * camelCase spelling. Thrown before any input is read. */
export class UsageError extends OpencdrError {
  constructor(message, { key, valid }) {
    super(message);
    this.code = "usage";
    this.key = key ?? null;
    this.valid = Object.freeze([...valid]);
  }
}
