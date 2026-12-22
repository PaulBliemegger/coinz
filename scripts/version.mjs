import { readFileSync } from "node:fs";

const read = (file) => readFileSync(file, "utf8").replaceAll("\r\n", "\n");
export const { version } = JSON.parse(read("frontend/package.json"));
export const tag = `v${version}`;
const cargo = read("backend/Cargo.toml").match(/^version = "([^"]+)"$/m)?.[1];
const locked = read("Cargo.lock").match(
  /^name = "coinz"\nversion = "([^"]+)"$/m,
)?.[1];
const [heading, ...lines] =
  read("CHANGELOG.md").split(/^## /m)[1]?.split("\n") ?? [];
export const notes = lines.join("\n").trim();
if (
  !/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version) ||
  version !== cargo ||
  version !== locked ||
  heading !== tag ||
  !notes
) {
  throw new Error(
    "Align backend, Cargo.lock, frontend and newest CHANGELOG section on one stable version.",
  );
}

export function requireIncrease(previous) {
  const prior = previous.split(".");
  const index = version.split(".").findIndex((part, i) => part !== prior[i]);
  if (
    index < 0 ||
    !(BigInt(version.split(".")[index]) > BigInt(prior[index]))
  ) {
    throw new Error(`main requires a version newer than ${previous}`);
  }
}
