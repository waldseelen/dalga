// Collects the YouTube Music cookies (including the HttpOnly ones a page cannot read) and posts
// them to Dalga's one-time loopback listener. Nothing is stored and nothing leaves this computer.
const SESSION_COOKIES = ["SAPISID", "__Secure-3PAPISID"];

async function sendSession({ port, key, userAgent }) {
  if (!Number.isInteger(port) || port < 1024 || port > 65535 || !/^[0-9a-f]{32}$/.test(key)) {
    return "failed";
  }
  const cookies = await chrome.cookies.getAll({ url: "https://music.youtube.com/" });
  if (!cookies.some((c) => SESSION_COOKIES.includes(c.name))) {
    return "signedOut";
  }
  const header = cookies.map((c) => `${c.name}=${c.value}`).join("; ");
  const body = `cookie: ${header}\nuser-agent: ${userAgent}\nx-goog-authuser: 0\n`;
  const response = await fetch(`http://127.0.0.1:${port}/import/${key}`, {
    method: "POST",
    headers: { "Content-Type": "text/plain" },
    body,
    credentials: "omit",
    cache: "no-store",
  });
  return response.status === 204 ? "done" : "failed";
}

chrome.runtime.onMessage.addListener((message, sender, reply) => {
  const fromYouTubeMusic =
    sender.id === chrome.runtime.id &&
    typeof sender.url === "string" &&
    sender.url.startsWith("https://music.youtube.com/");
  if (!message || message.type !== "dalga-connect" || !fromYouTubeMusic) {
    return false;
  }
  sendSession(message)
    .then((outcome) => reply({ outcome }))
    .catch(() => reply({ outcome: "failed" }));
  return true; // keep the channel open for the async reply
});
