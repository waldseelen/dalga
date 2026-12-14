// Runs on music.youtube.com. Acts only when Dalga opened this tab with a connect request in the
// URL fragment (#dalga-connect=<port>.<one-time key>); otherwise it does nothing at all.
(() => {
  const match = /^#dalga-connect=(\d{1,5})\.([0-9a-f]{32})$/.exec(location.hash);
  if (!match) return;
  const [, port, key] = match;
  // Drop the key from the address bar and history straight away.
  history.replaceState(null, "", location.pathname + location.search);

  const turkish = (navigator.language || "").toLowerCase().startsWith("tr");
  const text = turkish
    ? {
        ask: "Dalga, bu tarayıcıdaki YouTube Music oturumunu istiyor.\n\nOturum yalnızca bu bilgisayardaki Dalga uygulamasına gönderilir. Gönderip Dalga'ya döneyim mi?",
        done: "Oturum Dalga'ya gönderildi. Dalga öne gelecek; bu sekmeyi kapatabilirsin.",
        signedOut: "Bu tarayıcıda YouTube Music'e giriş yapılmamış. Giriş yapıp Dalga'da yeniden 'Bağlan'a bas.",
        failed: "Dalga'ya ulaşılamadı. Dalga açık mı? Dalga'da yeniden 'Bağlan'a bas.",
      }
    : {
        ask: "Dalga is asking for the YouTube Music session of this browser.\n\nIt is sent only to the Dalga app on this computer. Send it and return to Dalga?",
        done: "Session sent to Dalga. Dalga will come to the front; you can close this tab.",
        signedOut: "You are not signed in to YouTube Music in this browser. Sign in, then press Connect in Dalga again.",
        failed: "Could not reach Dalga. Is it running? Press Connect in Dalga again.",
      };

  const run = () => {
    if (!window.confirm(text.ask)) return;
    chrome.runtime.sendMessage(
      { type: "dalga-connect", port: Number(port), key, userAgent: navigator.userAgent },
      (reply) => {
        const outcome = chrome.runtime.lastError ? "failed" : reply && reply.outcome;
        window.alert(text[outcome] || text.failed);
      }
    );
  };
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", run, { once: true });
  } else {
    run();
  }
})();
