---
title: The web app and other devices
group: Other help
order: 16
summary: Everything in the desktop window is also available in a browser, on this computer or on your phone.
---

1. Click the “Open the web app” link at the bottom of the left-hand menu, or open http://localhost:8585 in a browser on this computer.
2. On a phone or tablet on the same network, open http://<this computer's name or address>:8585 and sign in with your ComicsCache username and password.
3. Admins find every setting under Settings in the web app. Help opens this wiki.
4. Reader apps can use OPDS at /opds/v1.2/catalog, and KOReader can sync progress at /koreader/<your API key>.

## Troubleshooting

### The page doesn't open from another device

Allow ComicsCache through this computer's firewall on port 8585, and check Settings › Server & sign-in: “Listen on address” should be 0.0.0.0.

### I forgot the admin password

Another admin can set a new one under Settings › Users. If you're the only admin, start ComicsCache on this computer: the desktop window is always signed in as an admin.
