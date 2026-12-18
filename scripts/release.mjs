import { appendFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { notes, tag } from "./version.mjs";

const types =
  "application/vnd.oci.image.index.v1+json, application/vnd.docker.distribution.manifest.list.v2+json";
const digestPattern = /^sha256:[0-9a-f]{64}$/;

// The annotated tag is the durable reservation. A retried build may produce
// different bytes, so resume from the reserved index, never the rebuilt one.
export async function publish({
  sha,
  image,
  candidate,
  api,
  manifest,
  promote,
}) {
  async function checkHead() {
    if ((await api("git/ref/heads/main")).object.sha !== sha)
      throw new Error("Stale main run");
  }
  await checkHead();
  const ref = await api(`git/ref/tags/${tag}`, undefined, true);
  const release = await api(`releases/tags/${tag}`, undefined, true);
  const existing = await manifest(tag);
  let digest;
  if (ref) {
    if (ref.object.type !== "tag") throw new Error("Existing lightweight tag");
    const saved = await api(`git/tags/${ref.object.sha}`);
    digest = saved.message.trim().split("@")[1];
    if (
      saved.object.type !== "commit" ||
      saved.object.sha !== sha ||
      saved.message.trim() !== `${image}@${digest}` ||
      !digestPattern.test(digest)
    ) {
      throw new Error("Version reserved by a different build");
    }
  } else {
    if (existing || release)
      throw new Error("Version exists without a reservation");
    digest = (await manifest(candidate))?.digest;
    if (!digestPattern.test(digest)) throw new Error("Missing candidate");
  }
  const pin = `${image}:${tag}@${digest}`;
  if (existing && existing.digest !== digest)
    throw new Error("Conflicting version image");
  if (
    release &&
    (release.draft || release.prerelease || !release.body?.includes(pin))
  ) {
    throw new Error("Conflicting GitHub Release");
  }
  const index = await manifest(digest);
  if (index?.digest !== digest) throw new Error("Reserved index unavailable");
  if (!ref) {
    const object = await api("git/tags", {
      tag,
      message: `${image}@${digest}`,
      object: sha,
      type: "commit",
    });
    await api("git/refs", { ref: `refs/tags/${tag}`, sha: object.sha });
  }
  if (!existing) await promote(tag, index);
  if (!release)
    await api("releases", {
      tag_name: tag,
      name: tag,
      body: `${notes.replaceAll("(docs/", `(https://github.com/${image.slice("ghcr.io/".length)}/blob/${tag}/docs/`)}\n\nCompose image: \`${pin}\``,
    });
  await checkHead();
  await promote("latest", index);
  return pin;
}

export async function run(env) {
  const {
    GITHUB_TOKEN: token,
    GITHUB_ACTOR: actor,
    GITHUB_REPOSITORY: repo,
    IMAGE: image,
  } = env;
  const path = repo.toLowerCase();
  async function request(url, options, optional = false) {
    const response = await fetch(url, { ...options, redirect: "error" });
    if (optional && response.status === 404) return null;
    if (!response.ok)
      throw new Error(`${options.method ?? "GET"} ${url}: ${response.status}`);
    return response;
  }
  async function api(endpoint, data, optional) {
    const response = await request(
      `https://api.github.com/repos/${repo}/${endpoint}`,
      {
        headers: {
          Authorization: `Bearer ${token}`,
          "Content-Type": "application/json",
        },
        method: data ? "POST" : "GET",
        body: JSON.stringify(data),
      },
      optional,
    );
    return response?.json();
  }
  const auth = Buffer.from(`${actor}:${token}`).toString("base64");
  const access = await request(
    `https://ghcr.io/token?service=ghcr.io&scope=repository:${path}:pull,push`,
    {
      headers: { Authorization: `Basic ${auth}` },
    },
  );
  const headers = {
    Authorization: `Bearer ${(await access.json()).token}`,
    Accept: types,
  };
  const registry = `https://ghcr.io/v2/${path}/manifests/`;
  async function manifest(name) {
    const response = await request(registry + name, { headers }, name === tag);
    if (!response) return null;
    const body = Buffer.from(await response.arrayBuffer());
    const digest = "sha256:" + createHash("sha256").update(body).digest("hex");
    const { mediaType, manifests } = JSON.parse(body);
    const platforms = manifests?.map(
      ({ platform: p }) => p?.os + "/" + p?.architecture,
    );
    if (
      !types.split(", ").includes(mediaType) ||
      platforms?.sort().join() !== "linux/amd64,linux/arm64"
    ) {
      throw new Error("Expected exactly two native Linux images");
    }
    return { body, digest, mediaType };
  }
  async function promote(name, index) {
    if (name === tag && (await manifest(name)))
      throw new Error("Version appeared during publication");
    await request(registry + name, {
      method: "PUT",
      headers: { ...headers, "Content-Type": index.mediaType },
      body: index.body,
    });
    if ((await manifest(name))?.digest !== index.digest)
      throw new Error("Published digest mismatch");
  }
  const pin = await publish({
    sha: env.GITHUB_SHA,
    image,
    candidate: env.CANDIDATE,
    api,
    manifest,
    promote,
  });
  appendFileSync(env.GITHUB_STEP_SUMMARY, `Compose image: \`${pin}\`\n`);
}
