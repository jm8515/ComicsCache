---
title: The Android app
group: Install
order: 3
summary: Read from your ComicsCache server or offline on your phone or tablet, and manage everything from it if you're an admin.
---

The Android app needs Android 8 or newer. Its main job is reading: CBZ, CBR, PDF, EPUB and MOBI, from your server, saved to the phone, or straight from files on the phone with no server at all. Admins also get every management screen the web app has.

## Get the app

The app isn't in any app store yet. Google Play, F-Droid and Aurora Store are [coming later](/download/#android). Until then:

1. Sign in to GitHub, then open the [Android app workflow]({{repo}}/actions/workflows/android.yml).
2. Pick the latest successful run and download **comicscache-android-debug** under **Artifacts**.
3. Unzip it and open the APK on your phone. Android asks you to allow installs from your browser or file manager; allow it for this one install.

## Sign in

1. Open the app and type your server's address, for example `http://192.168.1.20:8585`. Use the address of the computer that runs ComicsCache, not `localhost`.
2. Type your user name and password, and tap **Sign in**.

The app keeps only the server's sign-in token, never your password, and stays signed in until you sign out. To read away from home, the phone needs a way to reach your server, such as a VPN like Tailscale or WireGuard.

## Reading offline

Save a book, a series or a whole read list to the phone. Reading offline keeps your place and sends it to the server the next time the app can reach it.

## Tablet mode

Tablet mode turns on by itself on tablets, and a switch in the reader's settings turns it on or off on any device. Turned sideways, comics show a left and a right page like an open book.

## Theme

Under **Your account**, **Theme** lists the light and the dark themes. In versions newer than 0.2.0 the app starts on **Automatic**, which is light by day and dark in the evening and overnight, with both themes and both times yours to set. **Match the phone** follows the phone's own light or dark setting instead, and a theme you pick yourself stays.

## Troubleshooting

### The app says it can't reach the server

Check that the phone is on the same network as the server, that the address starts with `http://` and has the port (`:8585`), and that the server's firewall allows port 8585. Try the same address in the phone's browser; if the ComicsCache web page opens there, the app can reach it too.

### A CBR file from the phone won't open

The phone opens RAR4 and RAR5 CBR files, solid ones too, but not password-protected ones: remove the password on a computer first, or read the book from your server. If the app says the file isn't a readable CBR, it's probably damaged or only partly downloaded; try opening it on a computer. CBR books from your server read normally and are saved offline as CBZ.
