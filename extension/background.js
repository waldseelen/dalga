// Collects the YouTube Music cookies (including the HttpOnly ones a page cannot read) and posts
// them to Dalga's one-time loopback listener. Nothing leaves this computer. The only state is the
// pending connect, kept in chrome.storage.session (memory only) so it survives navigation and
// service-worker restarts.
const SESSION_COOKIES = ["SAPISID", "__Secure-3PAPISID"];
const MUSIC_URL = "https://music.youtube.com/";
// Stays under Dalga's 180 s connect window.
const PENDING_MS = 170000;
const PENDING = "pending:";
// Outcome of a background-triggered step that no page was there to show.
const RESULT = "result:";

// Every state transition runs one at a time, so two triggers cannot both send the session.
let queue = Promise.resolve();
function serial(task) {
  const run = queue.then(task);
  queue = run.catch(() => {});
  return run;
}

async function load(name) {
  return (await chrome.storage.session.get(name))[name];
}

async function allPending() {
  const stored = await chrome.storage.session.get(null);
  return Object.keys(stored)
    .filter((name) => name.startsWith(PENDING))
    .map((name) => stored[name]);
}

const save = (entry) => chrome.storage.session.set({ [PENDING + entry.tabId]: entry });
const drop = (tabId) => chrome.storage.session.remove(PENDING + tabId);

async function post(port, path, body) {
  try {
    const response = await fetch(`http://127.0.0.1:${port}/${path}`, {
      method: "POST",
      headers: { "Content-Type": "text/plain" },
      body,
      credentials: "omit",
      cache: "no-store",
    });
    return response.status === 204;
  } catch {
    return false;
  }
}

// Progress for Dalga's UI only: never awaited, and a failure changes nothing.
function hello(entry, stage) {
  post(entry.port, `hello/${entry.key}`, `stage: ${stage}`);
}

async function cancel(entry, reason) {
  await drop(entry.tabId);
  // Best effort: if Dalga is gone there is nobody left to tell.
  await post(entry.port, `cancel/${entry.key}`, `reason: ${reason}`);
  return reason;
}

// Move one pending connect as far as it can go. The deadline is checked first on every wake.
async function advance(entry, now = Date.now()) {
  if (now >= entry.deadline) return cancel(entry, "timeout");
  if (!entry.consented) return "none";
  const cookies = await chrome.cookies.getAll({ url: MUSIC_URL });
  if (!cookies.some((c) => SESSION_COOKIES.includes(c.name))) {
    if (!entry.waiting) {
      await save({ ...entry, waiting: true });
      hello(entry, "waiting");
    }
    return "waiting";
  }
  // Forget the connect before sending: the import is never attempted twice.
  await drop(entry.tabId);
  const header = cookies.map((c) => `${c.name}=${c.value}`).join("; ");
  const body = `cookie: ${header}\nuser-agent: ${navigator.userAgent}\nx-goog-authuser: 0\n`;
  return (await post(entry.port, `import/${entry.key}`, body)) ? "done" : "failed";
}

async function offer(tabId, { port, key }, now = Date.now()) {
  if (!Number.isInteger(port) || port < 1024 || port > 65535 || !/^[0-9a-f]{32}$/.test(key)) {
    return { outcome: "failed" };
  }
  await chrome.storage.session.remove(RESULT + tabId);
  const entry = { port, key, tabId, deadline: now + PENDING_MS, consented: false };
  await save(entry);
  hello(entry, "seen");
  return { outcome: "ask" };
}

async function answer(tabId, accepted, now = Date.now()) {
  const entry = await load(PENDING + tabId);
  if (!entry) return { outcome: "none" };
  if (!accepted) return { outcome: await cancel(entry, "cancelled") };
  // Dalga keeps one listener at a time, so connects pending on other tabs are dead.
  for (const other of await allPending()) {
    if (other.tabId !== tabId) await drop(other.tabId);
  }
  const consented = { ...entry, consented: true };
  await save(consented);
  return { outcome: await advance(consented, now), deadline: entry.deadline };
}

async function resume(tabId, now = Date.now()) {
  const entry = await load(PENDING + tabId);
  if (entry) return { outcome: await advance(entry, now), deadline: entry.deadline };
  const missed = await load(RESULT + tabId);
  if (!missed) return { outcome: "none" };
  await chrome.storage.session.remove(RESULT + tabId);
  return { outcome: missed };
}

async function cookiesArrived() {
  for (const entry of await allPending()) {
    if (!entry.consented) continue;
    const outcome = await advance(entry);
    if (outcome === "waiting") continue;
    try {
      await chrome.tabs.sendMessage(entry.tabId, { type: "dalga-outcome", outcome });
    } catch {
      // The tab is elsewhere (signing in); show this when it returns to YouTube Music.
      await chrome.storage.session.set({ [RESULT + entry.tabId]: outcome });
    }
  }
}

function handle(message, tabId) {
  switch (message.type) {
    case "dalga-connect":
      return offer(tabId, message);
    case "dalga-consent":
      return answer(tabId, message.accepted === true);
    case "dalga-cancel":
      return answer(tabId, false);
    case "dalga-resume":
      return resume(tabId);
    default:
      return { outcome: "none" };
  }
}

chrome.runtime.onMessage.addListener((message, sender, reply) => {
  const fromYouTubeMusic =
    sender.id === chrome.runtime.id &&
    typeof sender.url === "string" &&
    sender.url.startsWith(MUSIC_URL) &&
    Number.isInteger(sender.tab?.id);
  if (!message || !fromYouTubeMusic) return false;
  serial(() => handle(message, sender.tab.id))
    .then(reply)
    .catch(() => reply({ outcome: "failed" }));
  return true; // keep the channel open for the async reply
});

// A sign-in writes its cookies one by one; wait for the burst to end so the import is not sent
// with only part of the set.
const SETTLE_MS = 1500;
let settling = null;

// Registered at the top level so a sign-in wakes the service worker.
chrome.cookies.onChanged.addListener(({ removed, cookie }) => {
  const youTube = /(^|\.)youtube\.com$/.test(cookie.domain);
  if (removed || !youTube || !SESSION_COOKIES.includes(cookie.name)) return;
  clearTimeout(settling);
  settling = setTimeout(() => {
    settling = null;
    serial(cookiesArrived).catch(() => {});
  }, SETTLE_MS);
});
