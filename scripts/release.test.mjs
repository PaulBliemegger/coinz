import { test } from "node:test";
import assert from "node:assert/strict";
import { publish } from "./release.mjs";
import { tag, version, requireIncrease } from "./version.mjs";

const digest = "sha256:" + "a".repeat(64);
const image = "ghcr.io/example/coinz";

function fixture() {
  const images = new Map([
    ["candidate", { digest }],
    [digest, { digest }],
  ]);
  const state = { images, head: "checked" };
  const options = {
    image,
    sha: "checked",
    candidate: "candidate",
    async api(endpoint, data) {
      switch (endpoint) {
        case "git/ref/heads/main":
          return { object: { sha: state.head } };
        case "git/ref/tags/" + tag:
          return state.ref;
        case "releases/tags/" + tag:
          return state.release;
        case "git/tags":
          state.saved = {
            message: data.message,
            object: { sha: data.object, type: data.type },
          };
          return { sha: "reservation" };
        case "git/refs":
          assert.ok(!state.ref);
          state.ref = { object: { sha: data.sha, type: "tag" } };
          return;
        case "git/tags/reservation":
          return state.saved;
        case "releases":
          assert.equal(images.get(tag).digest, digest);
          assert.ok(!state.release);
          state.release = data;
          return;
        default:
          throw new Error(endpoint);
      }
    },
    manifest: async (name) => images.get(name),
    async promote(name, index) {
      if (name === tag) assert.ok(!images.has(tag));
      else assert.ok(state.release);
      images.set(name, index);
    },
  };
  return { state, options };
}

test("main requires a strictly increasing version", () => {
  requireIncrease("0.0.0");
  assert.throws(() => requireIncrease(version));
  assert.throws(() => requireIncrease("999.0.0"));
});

test("retry after interrupted promotion keeps the reserved digest, including after release", async () => {
  const { state, options } = fixture();
  for (const stop of [tag, "latest"]) {
    await assert.rejects(
      publish({
        ...options,
        async promote(name, index) {
          if (name === stop) throw new Error("interrupted");
          await options.promote(name, index);
        },
      }),
      /interrupted/,
    );
    assert.ok(!state.images.has("latest"));
    state.images.set("candidate", { digest: "sha256:" + "b".repeat(64) });
  }
  await publish(options);
  assert.equal(await publish(options), image + ":" + tag + "@" + digest);
  assert.equal(state.images.get("latest").digest, digest);
});

test("stale runs and conflicting versions never advance latest", async () => {
  for (const change of [
    (s) => {
      s.head = "new";
    },
    (s) => {
      s.images.set(tag, { digest });
    },
    (s) => {
      s.release = {};
    },
    (s) => {
      s.ref = { object: { type: "commit" } };
    },
  ]) {
    const { state, options } = fixture();
    change(state);
    await assert.rejects(publish(options));
    assert.ok(!state.images.has("latest"));
  }
});
