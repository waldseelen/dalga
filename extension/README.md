# Dalga Connect (browser extension)

Hands your signed-in YouTube Music session to the Dalga app on the same computer, so you do not
have to copy request headers by hand.

## Install (once, unpacked)

1. Open `chrome://extensions` (Chrome, Brave) or `edge://extensions` (Edge).
2. Turn on **Developer mode**.
3. Choose **Load unpacked** and pick this `extension` folder.

The extension must be loaded in your **default** browser, because Dalga opens YouTube Music there.

## Update

After updating Dalga, press **Reload** on the Dalga Connect card in `chrome://extensions` /
`edge://extensions`. Version 0.2.0 added the `storage` permission, which needs that reload. Version 0.3.0
adds progress hellos: an older copy still connects, but Dalga says it did not answer.

## Use

1. In Dalga press **Connect** (top bar, or **Settings → Account**). Dalga opens your preferred browser (Settings), or the default one.
2. Your browser opens YouTube Music and asks whether to send the session to Dalga.
3. Confirm. If you are not signed in yet, a banner says Dalga is waiting: sign in to YouTube Music
   in the same browser, or press **Cancel** in the banner.
4. The banner says the session was sent. Go back to Dalga, which verifies it and reports the result.

Dalga shows each step. If it says the extension didn't answer (after 8 seconds), check that the
extension is installed and enabled in the browser that just opened.

## What it does and does not do

- A connect starts only on a tab Dalga opened with a one-time key in the URL fragment. On other
  visits to YouTube Music it only asks its own background whether that tab has a connect you already
  agreed to. The background also wakes on YouTube sign-in cookie changes and does nothing without
  such a connect.
- It asks for consent before it reads any cookie. Declining or cancelling tells Dalga to stop
  waiting.
- It reads the cookies YouTube Music would receive and posts them once to `http://127.0.0.1:<port>`
  on this computer. The port is open only while Dalga waits (at most three minutes) and closes after
  the first valid import or cancel.
- Before that it posts at most two progress notes to the same port (it has the request; it is
  waiting for your sign-in). They carry no cookie or account data.
- While a connect is pending it keeps the port and one-time key in `chrome.storage.session`
  (memory only, never written to disk), so signing in and coming back still works. It gives up after
  170 seconds; press Connect in Dalga again. Cookies are never stored.
- It contacts no host other than this computer.
- It always uses the first Google account signed in to the browser (`x-goog-authuser: 0`).

Firefox is not supported (it does not load this manifest as is).
