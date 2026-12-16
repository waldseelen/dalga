// Runs on music.youtube.com. A connect starts only when Dalga opened the tab with a request in the
// URL fragment (#dalga-connect=<port>.<one-time key>). On other loads it only asks the background
// whether this tab already has a connect the user agreed to.
(() => {
  const match = /^#dalga-connect=(\d{1,5})\.([0-9a-f]{32})$/.exec(location.hash);
  // Drop the key from the address bar and history straight away.
  if (match) history.replaceState(null, "", location.pathname + location.search);

  const turkish = (navigator.language || "").toLowerCase().startsWith("tr");
  const text = turkish
    ? {
        ask: "Dalga, bu tarayıcıdaki YouTube Music oturumunu istiyor.\n\nOturum yalnızca bu bilgisayardaki Dalga uygulamasına gönderilir. Dalga, bu tarayıcıda giriş yapılmış ilk Google hesabını kullanır. Göndereyim mi?",
        waiting: "Dalga: YouTube Music'e giriş yapman bekleniyor.",
        done: "Oturum Dalga'ya gönderildi. Dalga doğruluyor; bu sekmeyi kapatabilirsin.",
        failed: "Dalga'ya ulaşılamadı. Dalga açık mı? Dalga'da yeniden 'Bağlan'a bas.",
        cancelled: "Dalga bağlantısı iptal edildi.",
        timeout: "Giriş beklenirken süre doldu. Dalga'da yeniden 'Bağlan'a bas.",
        cancel: "İptal",
        close: "Kapat",
      }
    : {
        ask: "Dalga is asking for the YouTube Music session of this browser.\n\nIt is sent only to the Dalga app on this computer. Dalga uses the first Google account signed in to this browser. Send it?",
        waiting: "Dalga is waiting for you to sign in to YouTube Music.",
        done: "Session sent to Dalga. Dalga is verifying it; you can close this tab.",
        failed: "Could not reach Dalga. Is it running? Press Connect in Dalga again.",
        cancelled: "Dalga connect cancelled.",
        timeout: "Timed out waiting for sign-in. Press Connect in Dalga again.",
        cancel: "Cancel",
        close: "Close",
      };
  const OUTCOMES = ["waiting", "done", "failed", "cancelled", "timeout"];

  let banner = null;
  let timer = null;

  function createBanner() {
    const host = document.createElement("div");
    const root = host.attachShadow({ mode: "closed" });
    const style = document.createElement("style");
    style.textContent =
      "div{position:fixed;right:16px;bottom:88px;z-index:2147483647;display:flex;gap:12px;" +
      "align-items:center;max-width:360px;padding:12px 16px;border-radius:6px;" +
      "background:#181818;color:#fff;border:1px solid #444;font:14px/1.4 sans-serif}" +
      "button{font:inherit;cursor:pointer}";
    const box = document.createElement("div");
    box.setAttribute("role", "status");
    const label = document.createElement("span");
    const button = document.createElement("button");
    box.append(label, button);
    root.append(style, box);
    const created = { label, button, waiting: false };
    button.addEventListener("click", () => {
      if (created.waiting) {
        send({ type: "dalga-cancel" });
      } else {
        host.remove();
        banner = null;
      }
    });
    // documentElement exists at document_start, unlike body.
    document.documentElement.append(host);
    return created;
  }

  function show(result, deadline) {
    // "none" while waiting means the background dropped this connect (another tab took over).
    const outcome = result === "none" && banner?.waiting ? "cancelled" : result;
    if (!OUTCOMES.includes(outcome)) return;
    banner = banner || createBanner();
    banner.waiting = outcome === "waiting";
    banner.label.textContent = text[outcome];
    banner.button.textContent = banner.waiting ? text.cancel : text.close;
    clearTimeout(timer);
    if (banner.waiting) {
      // Worker timers die when it idles, so the page wakes it at the deadline.
      const delay = Math.max(0, deadline - Date.now()) + 100;
      timer = setTimeout(() => send({ type: "dalga-resume" }, { quiet: true }), delay);
    }
  }

  // `quiet` requests are unprompted, so a failure to reach the background shows nothing.
  function send(message, { quiet = false, then = null } = {}) {
    chrome.runtime.sendMessage(message, (reply) => {
      if (chrome.runtime.lastError || !reply) {
        if (!quiet) show("failed");
        return;
      }
      if (then) then(reply.outcome);
      else show(reply.outcome, reply.deadline);
    });
  }

  function whenReady(run) {
    if (document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", run, { once: true });
    } else {
      run();
    }
  }

  chrome.runtime.onMessage.addListener((message, sender, reply) => {
    if (sender.id === chrome.runtime.id && message && message.type === "dalga-outcome") {
      show(message.outcome);
      reply(); // settle the background's send
    }
  });

  if (!match) {
    send({ type: "dalga-resume" }, { quiet: true });
    return;
  }
  const [, port, key] = match;
  send(
    { type: "dalga-connect", port: Number(port), key },
    {
      then: (outcome) => {
        if (outcome !== "ask") {
          show(outcome);
          return;
        }
        // Consent comes before the background reads any cookie.
        whenReady(() => send({ type: "dalga-consent", accepted: window.confirm(text.ask) }));
      },
    },
  );
})();
