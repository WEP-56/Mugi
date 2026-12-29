<img src="docs/mugi.svg" width="100%" alt="Mugi — Browser for Windows" />

**Mugi Browser**　<code>Rust · GPUI · WebView2</code> (Windows)　<code>Kotlin · Compose · WebView</code> (Android)　[Releases ↗](https://github.com/WEP-56/Mugi/releases)　[Android ↓](#mugi-android)　[简体中文](readme.md)

Choose **English** on the welcome screen or switch later in **Settings → General → Mugi interface language** (设置 → 常规 → mugi界面语言). This changes the browser interface only. WebView2 keeps its existing language settings.

<table>
  <tr>
    <td width="50%"><samp>01 / DARK</samp></td>
    <td width="50%"><samp>02 / LIGHT</samp></td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/mugi-dark.gif" width="94%" alt="Music playback and sidebar controls in dark mode" title="🐈‍⬛" /></td>
    <td valign="top"><img src="docs/mugi-light.gif" width="100%" alt="Scrolling and vertical tabs in light mode" title="🐈" /></td>
  </tr>
</table>

## Keep several pages in one tab　<samp>03 / SPLIT VIEW</samp>

Read the docs on the left, review code at the top right and keep the output below it. Mugi saves the layout in **one tab**. Switch away and come back to find all three pages where you left them. Each group holds up to four pages.

<img src="docs/split-layouts.svg" width="100%" alt="Two panes, a large pane beside two stacked panes, a four-page grid and three assistants side by side." />

- **Add a page.** Drag a tab or link to any edge of the page. Drop it in the center to replace the current page and keep the original in the sidebar.
- **Focus on one page.** Choose **Focus current page** from the split menu, then **Restore split view** when you're done. Drag the dividers to resize panes or choose **Balance all panes**.
- **Close just one pane.** Click × beside its tab in the sidebar. To keep it as a separate tab, right-click and choose **Remove from split**.
- **Reuse a layout.** Choose **Save as group** in the split menu and reopen the group from your bookmarks.

## Search and ask　<samp>04 / SEARCH &amp; ASK</samp>

Press <kbd>Ctrl</kbd> + <kbd>L</kbd> to edit the address or <kbd>Ctrl</kbd> + <kbd>K</kbd> to search in a new tab. Type normally to use your default engine, or type `@` to choose another.

Try `@bd` and press <kbd>Tab</kbd>. Baidu appears as a chip. Enter your query and press Enter. Press <kbd>Backspace</kbd> while the field is empty to remove the chip. You can also enter `@bd Dunhuang murals` directly.

| Task | Shortcuts |
| --- | --- |
| Web search | `@g` Google · `@b` Bing · `@d` DuckDuckGo · `@bd` Baidu |
| Ask AI | `@gpt` ChatGPT · `@cl` Claude · `@grok` Grok · `@p` Perplexity · `@cop` Copilot |
| More AI tools | `@ai` Google AI Mode · `@ms` Metaso AI · `@felo` Felo AI · `@notion` Notion AI |

### Ask once and compare three answers

In **Settings → General**, turn on **Ask AI in address bar** and **@all Ask three assistants**. Choose three assistants from left to right. Enter the following in the address bar and press Enter.

```text
@all How can I add a window shadow in Rust with GPUI?
```

Mugi keeps your original tab open and opens the same question on the three sites side by side. Use <kbd>Alt</kbd> + <kbd>F6</kbd> to move between panes.

<sub>Asking three assistants is off by default. Mugi uses the sites’ own URLs. No extension or API key is required. Some sites require sign-in or confirmation before sending. Questions appear in URLs and may remain in your history.</sub>

### Give a favorite site a shortcut

In **Settings → General → Custom search**, choose **Add site**. Enter a name, shortcut and URL template. Replace the search term with `%s`. Add the first example below to search GitHub with `@gh gpui`. You can also make a custom site your default search engine.

<details>
<summary>Five URL templates to copy</summary>

| Name | Shortcut | URL template |
| --- | --- | --- |
| GitHub | `gh` | `https://github.com/search?q=%s` |
| YouTube | `yt` | `https://www.youtube.com/results?search_query=%s` |
| Bilibili | `bili` | `https://search.bilibili.com/all?keyword=%s` |
| Zhihu | `zh` | `https://www.zhihu.com/search?type=content&q=%s` |
| Chinese Wikipedia | `wiki` | `https://zh.wikipedia.org/w/index.php?search=%s` |

</details>

## Meet Gumi　<samp>05 / GUMI</samp>

Adopt Gumi in **Settings → General**. Open a new tab, move your mouse or drag the ball of yarn. When you start browsing, Gumi settles at the bottom of the sidebar.

<img src="docs/Mugi-Gumi.gif" width="100%" alt="Playing with Gumi in Mugi" title="Meow!🐾" />

## Download　<samp>WINDOWS · X64</samp>

[Windows releases ↗](https://github.com/WEP-56/Mugi/releases?q=windows&expanded=true)　🐾

| File | How to use it |
| --- | --- |
| <samp>Setup.exe</samp> | Installs for the current user and downloads WebView2 if needed. Uninstalling keeps your personal data. |
| <samp>Portable.zip</samp> | Extract to a writable folder and run <samp>mugi.exe</samp>. Keep <samp>Mugi.portable</samp> in place to store data in the adjacent <samp>Data</samp> folder. Requires the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). |

To make Mugi your default browser, press <kbd>Ctrl</kbd> + <kbd>,</kbd>, choose **Default browser → Set default** and confirm HTTP and HTTPS in Windows.

<sub>Choose a permanent folder for the portable version before registering it. Register again if you move it. Encrypted passwords and sign-ins depend on your Windows user account.</sub>

## Controls

| Feature | How to use it |
| --- | --- |
| Spaces | Switch with `Alt` + `1–9`. Each Space keeps its own sign-ins, tabs, bookmarks and history. |
| New window | `Ctrl` + `N` opens a regular window. Windows manage tabs and split views independently and share sign-ins, bookmarks and history within a Space. |
| Private browsing | `Ctrl` + `Shift` + `N` opens a private window. Private windows share temporary sign-ins. Closing the last one clears site data and keeps downloaded files. |
| Extensions | Install Immersive Translate, AdBlock and Tampermonkey in **Settings → Extensions**. Press `Ctrl` + `Shift` + `1 / 2 / 3` to open their respective popups. |
| Immersive Translate | `Alt` + `A` toggles translation, `Alt` + `W` translates the page and `Alt` + `I` translates the input field. |
| Split view | Drag to an edge to add a pane or to the center to replace a page. Press `Ctrl` + `Shift` + `+` to choose a tab. |
| Sidebar | Collapse with `Ctrl` + `Shift` + `S`. Drag a link to the left edge to drop it into bookmarks or pinned tabs. |
| Save page | Press `Ctrl` + `S` to save the current webpage. |
| Command bar | Press `Ctrl` + `K` to search tabs, bookmarks and history in the current Space. |
| Import | Press `Ctrl` + `,` to open Settings, preview bookmarks and history, and import them. |

## Mugi Android　<samp>ANDROID</samp>

A separate Kotlin + Jetpack Compose client built on Android System WebView. First launch runs a short interactive gesture tutorial whose mock data stays isolated from real browsing.

<table>
  <tr>
    <td width="42%" valign="top">
      <img src="docs/Mugi-Android.gif" width="100%" alt="Mugi Android jelly magic key, floating address bar and spaces demo" title="Mugi for Android" />
    </td>
    <td valign="top">
      <ul>
        <li><strong>Jelly Magic Key</strong> — tap to switch to the most recent tab, drag horizontally with edge cruise, lift upward to close, pull down for a new tab, or hold for the tab manager.</li>
        <li><strong>Spaces</strong> — independent tabs, bookmarks and history per Space, with separate WebView Profiles where the system WebView supports MULTI_PROFILE.</li>
        <li><strong>Floating address bar</strong> — sits at the top on the new tab page, floats above the keyboard while typing and merges into the bottom bar while browsing; swipe sideways to go back/forward and pull up to refresh.</li>
        <li><strong>Bookmark art deck</strong> — 93 bundled art cards plus procedural covers for any other site, with per-Space front-card memory.</li>
        <li><strong>Default browser & migration</strong> — request the system browser role and open external links directly. Import bookmarks and history from HTML, Google Takeout ZIP, JSON, CSV or text exports. Due to Android's app sandbox, Mugi never pretends to read other browsers' private databases.</li>
        <li><strong>Independent releases & updates</strong> — Android uses <code>android-v*</code> tags and its own version numbers (starting at <code>v0.1.0</code>). Check for updates in <em>Settings → About Mugi</em>; APKs are SHA-256 verified and installed via the system installer, never silently.</li>
      </ul>
    </td>
  </tr>
</table>

Requires Android 10 (API 29) or later. APKs: [Android Releases ↗](https://github.com/WEP-56/Mugi/releases?q=android&expanded=true). Build details: [android/README.md](android/README.md).

## Notes(Only Windows)

Open the notes list next to Archive. On a single webpage press `Ctrl + Shift + M` to start a side note. Select text on the page and click **Quote**. Tabs on the same registrable domain share a notes indicator. Standalone notes can fill the content area. Regular Spaces share local notes. Private windows hide them.

In **Settings → Notebook**, turn this experimental feature on or off, choose editing or reading mode by extension, or register **Open with Mugi** on Windows. Drop .md, .markdown, .mdown or .mdx files to edit them in place. Quiet rich-text XML stays in the notes library.

Thanks to [Quiet by s1dashu](https://github.com/s1dashu/quiet-md) for the native editor, reading view and document engine adapted for Mugi. [MIT license](docs/LICENSE-Quiet.txt) · [Third-party notices](docs/Quiet-NOTICES.txt)

## Build

Windows x64 · Rustup · MSVC C++ toolchain · Windows SDK · WebView2 Runtime

```powershell
git clone https://github.com/WEP-56/Mugi.git
cd Mugi
cargo build --release --locked
.\target\release\mugi.exe
```

Android · JDK 17 · Android SDK 36

```powershell
cd android
.\gradlew.bat :app:assembleDebug :app:testDebugUnitTest
```

<details>
  <summary>Installed version　<samp>LOCAL DATA</samp></summary>

```text
%LOCALAPPDATA%\Mugi\
├── spaces.toml              # Space index and preferences
└── spaces\<id>\
    ├── state.sqlite3        # Tabs, bookmarks and history
    └── webview\             # Site data
```



</details>

<sub> 🐱 🐈 🐈‍⬛ 🐾 😺 😸 😹 😻 😼 😽 🙀 😿 😾🐈ฅ^•ﻌ•^ฅ  ฅ^•ω•^ฅ  (=^･ω･^=)(=^ ◡ ^=)  /ᐠ｡ꞈ｡ᐟ\  /ᐠ - ˕ -マ </sub>

---

<sub><a href="LICENSE">MIT License</a>　/　<a href="android/README.md">Android docs</a>　/　<a href="https://github.com/WEP-56/Mugi/issues">Issues</a>　/　Credits　<a href="docs/LICENSE-OpenArc.txt">OpenArc</a> · <a href="docs/LICENSE-ternlet.txt">Ternlet</a> · <a href="assets/browsers/NOTICE.txt">Browser icons</a> · <a href="https://simpleicons.org/">Simple Icons</a> · <a href="docs/LICENSE-LobeHub.txt">LobeHub</a></sub>
