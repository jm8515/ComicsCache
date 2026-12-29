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

## Themes, and dark in the evening

The **Theme** menu in the web app's top bar lists the light and the dark themes under their own headings. Each browser remembers its own choice. The desktop window has the same menu in **Settings › Interface**, and the Android app has it under **Your account**.

In versions newer than 0.2.0, **Automatic** shows a light theme by day and a dark one in the evening and overnight, by the clock of the device you're looking at. A new install starts with it: Light from 7:00 AM and Noir from 7:00 PM. To change the two themes or the two times, press the button beside the Theme menu. In the desktop window and the Android app, they are right under the Theme setting.

A theme you pick yourself stays until you choose **Automatic** again. If you updated and still see the same theme all day, that's your old choice being kept: choose **Automatic** once.

## Troubleshooting

### The page doesn't open from another device

Allow ComicsCache through this computer's firewall on port 8585, and check Settings › Server & sign-in: “Listen on address” should be 0.0.0.0.

### I forgot the admin password

Another admin can set a new one under Settings › Users. If you're the only admin, start ComicsCache on this computer: the desktop window is always signed in as an admin.
