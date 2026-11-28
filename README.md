# DockCast

**Project your Nintendo Switch, Android device, or other console on your Windows PC.**

<p align="center">
  <a href="https://github.com/TymonBitesTheDust/DockCast/releases/latest"><img src="docs/images/download-button.svg" width="440" alt="Download DockCast (newest version)"></a>
</p>
<p align="center">
  <a href="https://github.com/TymonBitesTheDust/DockCast/releases/latest"><img src="https://img.shields.io/github/v/release/TymonBitesTheDust/DockCast?label=newest%20version&color=34d6b0&style=flat-square" alt="Newest version"></a><br>
  Click the button, then under <b>Assets</b> click the file ending in <b>.exe</b>
</p>

DockCast puts your device's picture and sound in a window on your computer. You can make it full screen, take screenshots and record videos. It can also connect Joy-Con and Pro Controllers to your PC for PC games, and warn you when their battery is low. It's free, and you don't need to install anything.

English and 繁體中文 (click **中文** at the top right of the app)

![The DockCast start screen](docs/images/start-screen.png)

---

## What you need

Get these together before you start. You only need to do this once.

1. **Your device**
   - **Nintendo Switch, Switch OLED or Switch 2:** with its dock, plugged into power. A Switch Lite won't work, because it can't connect to a TV.
   - **Samsung Galaxy phone or tablet:** one that can connect to a TV with a cable (see [Samsung phones and tablets](#samsung-galaxy-phones-and-tablets)), plus a **USB-C to HDMI adapter**.
   - **Anything else that plugs into a TV with HDMI:** a PlayStation, Xbox, Steam Deck, laptop or camera.
2. **An HDMI cable.** The one that came with your Switch is fine.
3. **An HDMI capture card.** This is a small box or USB stick that lets your PC receive a picture over HDMI. You need one because the HDMI port on a PC can only *send* a picture out to a screen. It can't receive one.
   - Search a shop for "**HDMI capture card**". For most people, a cheap one that says **1080p 60fps** and **USB 3.0** is all you need.
   - Only buy a more expensive "4K" card if you want 4K or 120 Hz from a Switch 2, PS5 or Xbox Series X.
   - Be careful of plain "HDMI to USB" *cables* with no little box on them. Some only carry power, not a picture.
4. **A Windows 10 or 11 computer** with a free USB port. The blue ones (USB 3) work best.
5. **Microsoft Edge or Google Chrome.** Edge is already on every Windows PC.

![The "Before you start" checklist inside DockCast](docs/images/setup-guide.png)

*The same checklist is built into the app: click **What you need** on the start screen.*

---

## Get started

### 1. Download DockCast

Click **[Download DockCast](https://github.com/TymonBitesTheDust/DockCast/releases/latest)** (the big green button at the top of this page). On the page that opens, look under **Assets** and click the file ending in **.exe**, for example `DockCast-V1.3.0.exe`. It saves to your **Downloads** folder.

> **Can't run programs on this computer** (for example a school or work PC)? Download the file ending in **.html** instead and open it in Edge or Chrome. It shows your device in the same way, but it asks for permission each time you open it, and it can't connect controllers.

### 2. Plug everything in

```
Your Switch dock / phone adapter  →  HDMI cable  →  capture card  →  USB port on your PC
```

- On the **Switch**, plug the HDMI cable into the dock (where the TV would normally go) and put the Switch in the dock.
- On a **Samsung phone or tablet**, plug the USB-C to HDMI adapter into the phone, then the HDMI cable into the adapter.

### 3. Open DockCast

Open your **Downloads** folder and double-click the DockCast file you just downloaded.

If Windows shows a blue box saying **"Windows protected your PC"**, click **More info**, then **Run anyway**. Windows shows this for new apps from small developers. DockCast is open source, so anyone can check what it does.

### 4. Click Connect, then Allow

Click the big green **Connect** button. Windows asks whether DockCast can use your **camera and microphone**. Click **Allow**.

Why a camera? Your capture card tells Windows it's a camera, so that's the permission it needs. DockCast doesn't use your webcam or your microphone. You only have to allow it once.

### 5. That's it

Your device's picture and sound appear. Double-click the picture to go full screen. Next time, DockCast connects on its own as soon as you open it.

---

## Tips for your device

### Nintendo Switch and Switch OLED
- The Switch has to be **in the dock**. Handheld mode doesn't send a picture.
- Play with Joy-Con taken off the console, or a Pro Controller.

### Nintendo Switch 2
If the screen stays black, your capture card probably can't handle the Switch 2's highest settings. On the Switch 2, go to **System Settings → Display** and:
- set **TV Resolution** to **1080p**, not Automatic
- turn **HDR Output** off
- turn **120 Hz Output** off

Also set **System Settings → Audio → TV Sound** to **Stereo**, and don't plug headphones into the Switch 2. Otherwise the sound won't reach your PC.

### Samsung Galaxy phones and tablets
- **Which ones work:** Galaxy S8 and newer S phones, Note 8 to Note 20, Z Fold phones, Z Flip7, and Galaxy Tab S4 and newer. The FE tablets and most Galaxy A phones and Tab A tablets **can't** send a picture over a cable. Not sure? Plug yours into a TV with the adapter. If a picture shows up, it'll work with DockCast.
- **Unlock your phone** after plugging it in.
- **Mirroring or DeX:** your phone either copies its screen exactly (mirroring), or shows a computer-style desktop (**DeX**) that fills the whole window. To switch, swipe down to open the Quick panel and tap **DeX**.
- **Small picture with black bars?** Turn your phone sideways, or switch to DeX.
- **Keep it charged:** if your adapter has a spare USB-C port, plug your charger into it.
- You control the phone with its own touchscreen, not your PC's mouse.

### PlayStation 5 and PlayStation 4
PlayStation blocks capture cards until you turn off a setting called **HDCP**:
- **PS5:** plug it straight into a TV first, then go to **Settings → System → HDMI** and turn off **Enable HDCP**.
- **PS4:** go to **Settings → System** and turn off **Enable HDCP**.

Netflix and other video apps won't play while it's off.

### Everything else
- **Xbox:** games work straight away.
- **Laptop:** press **Windows key + P** on the laptop and choose **Duplicate**.
- **Camera:** turn on "clean HDMI output" in the camera's menu, so the on-screen info doesn't show.

> **Netflix, Disney+, Prime Video and other streaming apps always show a black picture,** on any device. That's their copy protection, and no capture card can get around it. Games and everything else work.

---

## Connect Switch controllers to your PC

Want to play PC games with your Joy-Con or Pro Controller? DockCast connects them over Bluetooth. This needs the `.exe` and a PC with Bluetooth.

1. Click **Controllers** at the top right of DockCast (or press **C**).
2. Hold the small **SYNC** button on the controller until its lights run back and forth.
   - Joy-Con: on the rail between SL and SR.
   - Pro Controller: on top, next to the USB-C port.
3. The controller appears in the list. Click **Connect** next to it.
4. Optional: click **Nickname** to give it a name like "Red Joy-Con", so you can tell your controllers apart.

![The Controllers panel in DockCast](docs/images/controllers.png)

While a controller is connected, DockCast shows its battery. When it drops below about 10%, you get a Windows notification, even if DockCast is minimised.

- **Using it on your Switch again:** a controller connects to one device at a time. On the Switch, open **Controllers → Change Grip/Order** and press the controller's SYNC button, or slide the Joy-Con onto the console.
- **Auto-connect** connects any controller that enters pairing mode. Leave it off while you pair a controller back to your Switch, or your PC may grab it first.
- **Used Switch Controller Connector before?** DockCast now does the same job, and your nicknames carry over.

---

## Using DockCast

Move your mouse to show the buttons. They hide again by themselves.

| To… | Click | Or press |
|---|---|---|
| Go full screen | the corners button, or double-click the picture | **F** |
| Mute / unmute | the speaker | **M** |
| Change the volume | the slider | **↑** / **↓** |
| Take a screenshot | the camera | **S** |
| Start / stop recording | the red dot | **R** |
| See the picture quality | the bars button | **I** |
| Open settings | the sliders icon (top right) | **D** |
| Connect controllers | **Controllers** (top right) | **C** |
| Open the setup guide | **?** (top right) | |
| Switch to Chinese | **中文** (top right) | |
| Close a panel or leave full screen | | **Esc** |

### Where do my screenshots and videos go?
- **Screenshots** go to your **Pictures → DockCast** folder.
- **Recordings** go to your **Videos → DockCast** folder.
- In Settings there are buttons that open these folders for you.

If you're using the `.html` version, screenshots go to your **Downloads** folder, and Edge or Chrome asks where to save each recording.

### Which version do I have?
The version number is at the top left, next to the DockCast name, and in **Settings → About**. If it's lower than the **newest version** badge at the top of this page, there's an update.

---

## Something not working?

The **?** button in the app has a full troubleshooting guide. Here are the most common fixes.

**"No capture card found"**
Unplug the capture card and plug it back in, or try a different USB port, then click Connect again. Plug it straight into the PC, not into a USB hub.

**Connected, but the picture is black**
- Check your device is switched on and awake. For a Switch, check it's in the dock and press a button on the controller.
- Switch 2: follow the [Switch 2 tips](#nintendo-switch-2).
- Samsung: unlock the phone, and check your model is [one that works](#samsung-galaxy-phones-and-tablets).
- PlayStation: turn off [HDCP](#playstation-5-and-playstation-4).
- Netflix and other streaming apps always show black. That's normal.

**There's no sound**
Open Settings (the sliders icon) and pick your capture card under **Audio source**. On budget cards it's often called "Digital Audio Interface". On a Switch, set TV Sound to Stereo. You can also click once anywhere in the window, because sometimes the browser waits for a click before it plays sound.

**"The capture card is busy"**
Another program is using it: OBS, Discord, the Camera app, Teams, or another browser tab. Close it and click Connect again.

**I clicked "Block" by mistake**
Click the camera icon at the top of the DockCast window and choose **Allow**. If that doesn't work, close DockCast. Then type `%LOCALAPPDATA%\DockCast` into the address bar of File Explorer, delete the **browser** folder there, and open DockCast again.

**The picture is choppy**
Plug the capture card into a blue USB port, straight into the PC. Very cheap cards can only manage 30 frames per second at 1080p. In Settings → Quality, choose **720p · 60 fps** for smoother movement.

**Is there any delay?**
A little, as with every capture card. It's fine for most games. For fast games where timing matters, plug a TV or monitor into your capture card's **HDMI OUT** port, play on that, and keep DockCast as the second screen.

**A controller doesn't appear, or won't pair**
Hold SYNC until the lights *run* back and forth, not just blink, then click Connect straight away. Move closer to the PC and check Bluetooth is on. If DockCast says it couldn't remove the old pairing, remove the controller in Windows **Settings → Bluetooth & devices** and try again.

**Can I skip the capture card and plug my Switch straight into my PC's HDMI port?**
No. Your PC's HDMI port only sends a picture out. If you just want your Switch on your monitor, plug the dock into one of the monitor's own HDMI ports instead.

---

## Is it safe?

- DockCast runs entirely on your computer. It doesn't send your picture, sound, screenshots or recordings anywhere, and you don't need an account.
- It doesn't change anything on your Switch, phone or tablet. Connecting a controller only adds it to Windows' Bluetooth list, the same as pairing it in Windows Settings.
- There's nothing to install. To remove it, delete the DockCast `.exe` file. To also clear its saved settings, delete the `%LOCALAPPDATA%\DockCast` folder.
- It's open source, so you can read every line of the code in this repository.

## Updating

Click **[Download DockCast](https://github.com/TymonBitesTheDust/DockCast/releases/latest)** at the top of this page, download the newest `.exe`, and delete the old one. Your settings and permission are kept.

---

**中文使用者：** 在程式右上角按「中文」即可切換到繁體中文，「?」按鈕內有完整的中文安裝指南。

<img src="docs/images/start-screen-zh.png" width="520" alt="DockCast 的繁體中文介面">


<sub>Developers: see [DEVELOPERS.md](DEVELOPERS.md) for how DockCast works and how to build it.</sub>
