// Runs the real extension/background.js and extension/content.js in vm contexts against mocked
// browser APIs. Usage: node scripts/extension_flow_test.js
"use strict";
const { assert, settle, world, banner, paths, expect, find, PORT, KEY, HASH, IMPORT, CANCEL, HELLO, SENT, WAITING, FAILED, CANCELLED } = require("./extension_flow_harness.js");

const cases = {
  async "a: already signed in"() {
    const w = world();
    w.signInSilently();
    const page = await w.open(HASH);
    assert.deepStrictEqual(page.replaced, ["/"]);
    assert.strictEqual(w.confirms[0].reads, 0, "consent before any cookie read");
    assert.match(w.confirms[0].message, /first Google account/);
    expect(w, page, 1, [IMPORT], SENT);
    assert.strictEqual(
      w.posts[0].body,
      "cookie: SAPISID=synthetic\nuser-agent: TestAgent\nx-goog-authuser: 0\n",
    );
  },

  async "b: cookies 100 ms after consent"() {
    const w = world();
    const page = await w.open(HASH);
    expect(w, page, 1, [], WAITING);
    await w.tick(100);
    w.signIn();
    await settle();
    expect(w, page, 2, [IMPORT], SENT);
    assert.doesNotMatch(banner(page), /not signed in/);
  },

  async "k: a partial cookie burst waits for the settle delay"() {
    const w = world();
    const page = await w.open(HASH);
    w.signInPartly(["SAPISID"]);
    await settle();
    assert.strictEqual(w.posts.length, 0, "no import while the sign-in is still writing cookies");
    w.signInPartly(["__Secure-3PAPISID"]);
    w.settleCookies(1_000);
    await settle();
    assert.strictEqual(w.posts.length, 0, "a new cookie restarts the settle delay");
    w.settleCookies(500);
    await settle();
    expect(w, page, 2, [IMPORT], SENT);
    assert.match(w.posts[0].body, /SAPISID=synthetic; __Secure-3PAPISID=synthetic/);
  },

  async "c: late login through navigation"() {
    const w = world();
    await w.open(HASH);
    w.pages.delete(7); // the tab leaves for accounts.google.com
    w.signInSilently();
    const back = await w.open("");
    expect(w, back, 2, [IMPORT], SENT);
    assert.strictEqual(w.confirms.length, 1);
  },

  async "c2: cookie event while the tab is away"() {
    const w = world();
    await w.open(HASH);
    w.pages.delete(7);
    w.signIn();
    await settle();
    const back = await w.open("");
    expect(w, back, 2, [IMPORT], SENT);
  },

  async "d: user declines"() {
    const w = world({ consent: false });
    w.signInSilently();
    const page = await w.open(HASH);
    expect(w, page, 0, [CANCEL], CANCELLED);
    assert.strictEqual(w.posts[0].body, "reason: cancelled");
    w.signIn();
    await settle();
    expect(w, page, 0, [CANCEL], CANCELLED);
  },

  async "d2: banner Cancel button"() {
    const w = world();
    const page = await w.open(HASH);
    find(page.root, "button")[0].listeners.click();
    await settle();
    expect(w, page, 1, [CANCEL], CANCELLED);
    assert.strictEqual(w.posts[0].body, "reason: cancelled");
  },

  async "e: deadline passes"() {
    const w = world();
    const page = await w.open(HASH);
    await w.tick(169_000);
    expect(w, page, 1, [], WAITING);
    await w.tick(2_000);
    expect(w, page, 1, [CANCEL], /Press Connect in Dalga again/);
    assert.strictEqual(w.posts[0].body, "reason: timeout");
    assert.deepStrictEqual(w.traffic.map((p) => p.path), [HELLO, HELLO, CANCEL]);
  },

  async "f: worker restart between consent and sign-in"() {
    const w = world();
    const page = await w.open(HASH);
    w.startBackground();
    w.signIn();
    await settle();
    expect(w, page, 2, [IMPORT], SENT);
  },

  async "f2: worker restart during the import POST"() {
    const w = world({ fetchMode: "hang" });
    w.signInSilently();
    await w.open(HASH);
    w.startBackground();
    w.signIn();
    await w.open("");
    assert.deepStrictEqual(paths(w), [IMPORT], "POST paths");
    assert.strictEqual(w.reads, 1, "cookie reads");
  },

  async "g: bridge fails"() {
    for (const fetchMode of [500, "throw"]) {
      const w = world({ fetchMode });
      w.signInSilently();
      const page = await w.open(HASH);
      expect(w, page, 1, [IMPORT], FAILED);
      w.signIn();
      await settle();
      await w.open("");
      assert.deepStrictEqual(paths(w), [IMPORT], "no second POST");
    }
  },

  async "h: cookie events and page load together"() {
    const w = world();
    await w.open(HASH);
    w.signIn();
    const page = await w.open("");
    expect(w, page, 2, [IMPORT], SENT);
  },

  async "j: a newer tab replaces a waiting one"() {
    const w = world();
    const first = await w.open(HASH, 7);
    await w.open(HASH, 8);
    find(first.root, "button")[0].listeners.click();
    await settle();
    assert.match(banner(first), CANCELLED);
    assert.deepStrictEqual(paths(w), [], "the newer connect is untouched");
  },

  async "l: hello seen, then waiting once, and none after the import"() {
    const w = world();
    await w.open(HASH);
    await w.open(""); // a second wake while waiting must not repeat the hello
    assert.deepStrictEqual(w.hellos.map((p) => p.body), ["stage: seen", "stage: waiting"]);
    w.signIn();
    await settle();
    await w.open("");
    await w.tick(200_000);
    assert.deepStrictEqual(w.traffic.map((p) => p.path), [HELLO, HELLO, IMPORT]);
    assert.ok(w.traffic.every((p) => p.port === PORT), "POST port");
  },

  async "l2: signed in or declined sends only seen"() {
    for (const consent of [true, false]) {
      const w = world({ consent });
      w.signInSilently();
      await w.open(HASH);
      w.signIn();
      await settle();
      assert.deepStrictEqual(w.hellos.map((p) => p.body), ["stage: seen"]);
      assert.deepStrictEqual(w.traffic.map((p) => p.path), [HELLO, consent ? IMPORT : CANCEL]);
    }
  },

  async "i: unrelated visit"() {
    const w = world();
    w.signIn();
    const page = await w.open("");
    expect(w, page, 0, [], /^$/);
    assert.strictEqual(w.confirms.length, 0);
  },
};

(async () => {
  let failed = 0;
  for (const [name, run] of Object.entries(cases)) {
    try {
      await run();
      console.log(`ok   ${name}`);
    } catch (error) {
      failed += 1;
      console.log(`FAIL ${name}: ${error.message}`);
    }
  }
  console.log(`${Object.keys(cases).length - failed} passed, ${failed} failed`);
  process.exitCode = failed ? 1 : 0;
})();
