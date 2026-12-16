// Mocked browser world for scripts/extension_flow_test.js: loads the real extension/background.js
// and extension/content.js into vm contexts with a controllable clock.
"use strict";
const vm = require("node:vm");
const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert");

const source = (name) => fs.readFileSync(path.join(__dirname, "..", "extension", name), "utf8");
const BACKGROUND = source("background.js");
const CONTENT = source("content.js");
const ID = "dalga-extension";
const PORT = 49152;
const KEY = "00112233445566778899aabbccddeeff";
const HASH = `#dalga-connect=${PORT}.${KEY}`;
const IMPORT = `/import/${KEY}`;
const CANCEL = `/cancel/${KEY}`;
const HELLO = `/hello/${KEY}`;

// Mocked APIs answer on a later turn, as the real ones do, so races can actually happen.
const later = (value) => new Promise((resolve) => setImmediate(() => resolve(value)));
async function settle() {
  for (let i = 0; i < 100; i += 1) await later();
}

function node(tag) {
  return {
    tag,
    children: [],
    textContent: "",
    listeners: {},
    parent: null,
    append(...added) {
      for (const child of added) child.parent = this;
      this.children.push(...added);
    },
    attachShadow() {
      this.shadow = node("shadow");
      return this.shadow;
    },
    setAttribute() {},
    addEventListener(type, fn) {
      this.listeners[type] = fn;
    },
    remove() {
      this.parent.children = this.parent.children.filter((c) => c !== this);
    },
  };
}

function find(root, tag) {
  const kids = [...root.children, ...(root.shadow ? [root.shadow] : [])];
  return kids.flatMap((c) => [...(c.tag === tag ? [c] : []), ...find(c, tag)]);
}

function world(options = {}) {
  const w = {
    now: 1_000_000,
    timers: [],
    workerTimers: [],
    jar: [],
    store: new Map(),
    // `posts` holds import and cancel; hellos are progress only. `traffic` has all, in order.
    posts: [],
    hellos: [],
    traffic: [],
    reads: 0,
    confirms: [],
    pages: new Map(),
    consent: options.consent ?? true,
    fetchMode: options.fetchMode ?? 204,
    cookieListeners: [],
    onMessage: null,
    generation: 0,
  };

  const storage = {
    get(name) {
      const names = name === null ? [...w.store.keys()] : [name];
      const found = names.filter((n) => w.store.has(n));
      return later(Object.fromEntries(found.map((n) => [n, JSON.parse(w.store.get(n))])));
    },
    set(values) {
      return later().then(() => {
        for (const [n, v] of Object.entries(values)) w.store.set(n, JSON.stringify(v));
      });
    },
    remove(name) {
      return later().then(() => void w.store.delete(name));
    },
  };

  // Starting a background again models a service-worker restart.
  w.startBackground = () => {
    w.cookieListeners = [];
    w.generation += 1;
    const mine = w.generation;
    // A terminated worker must not keep acting: its API calls never settle.
    const alive = (fn) => (...args) => (mine === w.generation ? fn(...args) : new Promise(() => {}));
    const chrome = {
      runtime: { id: ID, onMessage: { addListener: (fn) => (w.onMessage = fn) } },
      storage: {
        session: {
          get: alive(storage.get),
          set: alive(storage.set),
          remove: alive(storage.remove),
        },
      },
      cookies: {
        getAll: alive(() => {
          w.reads += 1;
          return later(w.jar.map((c) => ({ ...c })));
        }),
        onChanged: { addListener: (fn) => w.cookieListeners.push(fn) },
      },
      tabs: {
        sendMessage: alive((tabId, message) =>
          later().then(() => {
            const page = w.pages.get(tabId);
            if (!page?.listener) throw new Error("no receiver");
            page.listener(message, { id: ID }, () => {});
          }),
        ),
      },
    };
    const fetch = alive((url, init) => {
      const target = new URL(url);
      assert.strictEqual(target.hostname, "127.0.0.1");
      assert.strictEqual(init.method, "POST");
      assert.strictEqual(init.credentials, "omit");
      assert.strictEqual(init.cache, "no-store");
      const post = { port: Number(target.port), path: target.pathname, body: init.body };
      w.traffic.push(post);
      (target.pathname === HELLO ? w.hellos : w.posts).push(post);
      if (w.fetchMode === "throw") return later().then(() => Promise.reject(new Error("down")));
      if (w.fetchMode === "hang") return new Promise(() => {});
      return later({ status: w.fetchMode });
    });
    // Worker timers belong to this generation; a restarted worker drops them, as Chrome does.
    const setTimeout = (fn, ms) => {
      const timer = { fn, at: w.now + ms, worker: mine };
      w.workerTimers.push(timer);
      return timer;
    };
    const clearTimeout = (timer) => {
      w.workerTimers = w.workerTimers.filter((t) => t !== timer);
    };
    const context = vm.createContext({
      chrome,
      fetch,
      navigator: { userAgent: "TestAgent" },
      setTimeout,
      clearTimeout,
    });
    context.clock = () => w.now;
    vm.runInContext("Date.now = clock;", context);
    vm.runInContext(BACKGROUND, context, { filename: "background.js" });
  };

  // One content-script run: a page load on `tabId`.
  w.load = (hash = "", tabId = 7) => {
    const page = { listener: null, ready: null, replaced: [], root: node("html") };
    w.pages.set(tabId, page);
    const runtime = {
      id: ID,
      lastError: undefined,
      onMessage: { addListener: (fn) => (page.listener = fn) },
      sendMessage(message, callback) {
        const sender = { id: ID, url: "https://music.youtube.com/", tab: { id: tabId } };
        const reply = (value) =>
          setImmediate(() => {
            if (w.pages.get(tabId) === page) callback(value);
          });
        setImmediate(() => w.onMessage(JSON.parse(JSON.stringify(message)), sender, reply));
      },
    };
    const context = vm.createContext({
      chrome: { runtime },
      navigator: { language: "en-US", userAgent: "TestAgent" },
      location: { hash, pathname: "/", search: "" },
      history: { replaceState: (...args) => page.replaced.push(args[2]) },
      window: {
        confirm: (message) => {
          w.confirms.push({ message, reads: w.reads });
          return w.consent;
        },
        alert: () => assert.fail("blocking alert"),
      },
      document: {
        readyState: "loading",
        documentElement: page.root,
        createElement: node,
        addEventListener: (type, fn) => (page.ready = fn),
      },
      setTimeout: (fn, ms) => {
        const timer = { fn, at: w.now + ms, page };
        w.timers.push(timer);
        return timer;
      },
      clearTimeout: (timer) => {
        w.timers = w.timers.filter((t) => t !== timer);
      },
    });
    context.clock = () => w.now;
    vm.runInContext("Date.now = clock;", context);
    vm.runInContext(CONTENT, context, { filename: "content.js" });
    return page;
  };

  // Load a page and let it reach the point where DOMContentLoaded asks for consent.
  w.open = async (hash = "", tabId = 7) => {
    const page = w.load(hash, tabId);
    await settle();
    page.ready?.();
    await settle();
    return page;
  };

  w.tick = async (ms) => {
    w.now += ms;
    const due = w.timers.filter((t) => t.at <= w.now);
    w.timers = w.timers.filter((t) => t.at > w.now);
    for (const t of due) if ([...w.pages.values()].includes(t.page)) t.fn();
    await settle();
  };

  // Cookie events only; the worker acts after its settle delay (see `settleCookies`).
  w.signInPartly = (names) => {
    for (const name of names) {
      const cookie = { name, value: "synthetic", domain: ".youtube.com" };
      w.jar.push(cookie);
      for (const listener of w.cookieListeners) listener({ removed: false, cookie });
    }
  };

  // Advance past the worker's settle delay and run its due timers.
  w.settleCookies = (ms = 1_500) => {
    w.now += ms;
    const due = w.workerTimers.filter((t) => t.at <= w.now);
    w.workerTimers = w.workerTimers.filter((t) => t.at > w.now);
    for (const t of due) if (t.worker === w.generation) t.fn();
  };

  w.signIn = () => {
    w.signInPartly(["SAPISID", "__Secure-3PAPISID"]);
    w.settleCookies();
  };

  // Cookies that appear without any change event reaching the worker.
  w.signInSilently = () => {
    w.jar.push({ name: "SAPISID", value: "synthetic", domain: ".youtube.com" });
  };

  w.startBackground();
  return w;
}

const banner = (page) => find(page.root, "span")[0]?.textContent ?? "";
const paths = (w) => w.posts.map((p) => p.path);

function expect(w, page, reads, posted, outcome) {
  assert.strictEqual(w.reads, reads, "cookie reads");
  assert.deepStrictEqual(paths(w), posted, "POST paths");
  assert.match(banner(page), outcome, "banner text");
  assert.ok(w.posts.every((p) => p.port === PORT), "POST port");
  if (posted.length) {
    assert.ok(![...w.store.keys()].some((k) => k.startsWith("pending:")), "pending left over");
  }
}

const SENT = /Sent\. Go back to Dalga to finish/;
const WAITING = /waiting for you to sign in/;
const FAILED = /Could not reach Dalga/;
const CANCELLED = /connect cancelled/;


module.exports = { assert, settle, world, banner, paths, expect, find, PORT, KEY, HASH, IMPORT, CANCEL, HELLO, SENT, WAITING, FAILED, CANCELLED };
