# Dalga Connect (browser extension)

Hands your signed-in YouTube Music session to the Dalga app on the same computer, so you do not
have to copy request headers by hand.

## Install (once, unpacked)

1. Open `chrome://extensions` (Chrome, Brave) or `edge://extensions` (Edge).
2. Turn on **Developer mode**.
3. Choose **Load unpacked** and pick this `extension` folder.

The extension must be loaded in your **default** browser, because Dalga opens YouTube Music there.

## Use

1. In Dalga open **Auth** and press **Connect with Browser Extension**.
2. Your browser opens YouTube Music and asks whether to send the session to Dalga.
3. Confirm. Dalga verifies the session, saves it, and comes back to the front.

## What it does and does not do

- It acts only on a tab Dalga opened with a one-time key in the URL fragment. On every other visit
  to YouTube Music it does nothing.
- It reads the cookies YouTube Music would receive and posts them to `http://127.0.0.1:<port>` on
  this computer. The port is open only while Dalga waits (at most three minutes) and closes after
  the first valid answer.
- It stores nothing and contacts no other host.
- It always uses the first Google account of the browser (`x-goog-authuser: 0`).

Firefox is not supported (it does not load this manifest as is).
