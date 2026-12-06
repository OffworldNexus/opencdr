// The native addon, next to this file as opencdr.node (`make node-addon` builds it there). Loaded once, when the module is
// first imported; nothing is built, compiled or read from the environment here.
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);

let addon;
try {
  addon = require("./opencdr.node");
} catch (error) {
  throw new Error(
    "opencdr native module not found: reinstall opencdr; from a checkout run `make modules` then `make node-addon`",
    { cause: error },
  );
}

export const NativeEngine = addon.Engine;
