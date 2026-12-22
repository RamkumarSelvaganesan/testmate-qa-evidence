# Testmate QA Evidence: user guide

This guide is for manual testers and QA leads who are new to Testmate QA Evidence ("Testmate" for short). It explains what the app does, how to install it, and how to use every screen. You do not need any technical knowledge to follow it.

The guide describes the app as it is built today (December 2026, beta). Screens may change slightly between versions. Where a feature is not finished yet, the guide says so.

Words in **bold** are the exact names of buttons, fields and screens in the app. Words in "quotes" are exact messages the app shows.

**Walkthrough video.** An 8-minute Tanglish walkthrough of every feature except AI apps (section 11), which came later, with Latin-script subtitles: [testmate-walkthrough-tanglish.mp4](video/testmate-walkthrough-tanglish.mp4) ([subtitles](video/testmate-walkthrough-tanglish.srt), [script and chapter times](video/walkthrough-script.md)).

**Videos.** Feature sections have a short clip: an animated preview you can watch in place, with a link to the full MP4 video under it. The clips use demo data only.

## Contents

1. [What Testmate is](#1-what-testmate-is)
2. [Install and first launch](#2-install-and-first-launch)
3. [Your first run](#3-your-first-run)
4. [The capture bar and hotkeys](#4-the-capture-bar-and-hotkeys)
5. [Marking steps](#5-marking-steps)
6. [Review](#6-review)
7. [Export the report](#7-export-the-report)
8. [Verify a run](#8-verify-a-run)
9. [Jira](#9-jira)
10. [Browser extension for API evidence](#10-browser-extension-for-api-evidence)
11. [Use Testmate with an AI app](#11-use-testmate-with-an-ai-app)
12. [Settings reference](#12-settings-reference)
13. [Troubleshooting and FAQ](#13-troubleshooting-and-faq)
14. [Privacy and security](#14-privacy-and-security)
15. [For QA leads](#15-for-qa-leads)
16. [Glossary](#16-glossary)

---

## 1. What Testmate is

Testmate turns a manual test run into a finished evidence report. You load your test cases, press one key per step to take a screenshot, mark each step Pass or Fail, and Testmate writes a step-by-step Word and PDF report on your computer.

It replaces the usual routine of pressing Print Screen, pasting into Word, typing captions and attaching files by hand.

Key facts:

- **It is free and open source.** There is no account and no licence key.
- **It works offline.** Your runs and reports are saved on your computer. Testmate sends them to Jira only when you choose to upload, and to an AI app only if you turn on AI apps.
- **Jira is optional.** You can upload a report to a Jira issue, or log a bug from a failed step, but you never have to.
- **It runs on macOS 13 or later, and on Windows 10 (version 1903 or later) or Windows 11.**

### The 1-minute flow

1. Open your test case file (Excel, CSV or plain text), or start a **Quick run** with no file.
2. Pick the test case and click **Start run**. A small capture bar appears on top of your screen.
3. For each step: do the step in the app you are testing, press the Capture key (**⇧⌘F8** on Mac, **Ctrl+Shift+F8** on Windows), then click **Pass**, **Fail**, **Blocked** or **Skip**.
4. Click **Finish ✓**. The **Review steps** screen opens, where you can fix anything.
5. Click **Export report**. The Word and PDF report, and the original screenshots, are saved in a folder on your computer.
6. Optional: click **Upload to Jira** to attach the report to the Jira issue.

---

## 2. Install and first launch

### Download

Download the latest build from the releases page:
<https://github.com/RamkumarSelvaganesan/testmate-qa-evidence-releases/releases/tag/dev>

| Your computer | File to download |
| --- | --- |
| Mac (Apple silicon or Intel) | The file ending in `.dmg` |
| Windows, no admin rights | The file ending in `-setup.exe`. It installs for your user only. |
| Windows, installed by IT for everyone | The file ending in `.msi` |

The releases page also has a file called `SHA256SUMS.txt`. Your IT team can use it to check that the download was not changed.

### Why you see a security warning

The builds are not "signed" yet. Signing is a paid certificate that tells macOS and Windows who made an app. Without it, your computer warns you the first time you open Testmate. This is expected. You only need to do the steps below once.

**On a Mac:**

1. Open the `.dmg` file and drag **Testmate QA Evidence** into the **Applications** folder.
2. In **Applications**, right-click (or Control-click) **Testmate QA Evidence** and choose **Open**. Always open it from **Applications**, not from the `.dmg` or the Downloads folder: macOS then runs the app from a random hidden folder (App Translocation), and its command-line path changes at every start.
3. In the warning, click **Open**.
4. On macOS 15 or later, the warning may have no **Open** button. Then:
   - Click **Done** (or **Cancel**).
   - Open **System Settings → Privacy & Security**.
   - Scroll down to the message about Testmate QA Evidence and click **Open Anyway**.
   - Enter your Mac password, then click **Open**.

**On Windows:**

1. Double-click the installer.
2. If you see "Windows protected your PC", click **More info**, then **Run anyway**.
3. Follow the installer. If your PC is missing the Microsoft Edge WebView2 Runtime (a Microsoft component Testmate needs to draw its windows), the installer downloads it for you.

If your company's security software blocks the app, ask IT to allow it. Section 15 has notes for IT.

### The pre-check

The first time Testmate opens, it checks your computer. The screen is called **Before you start**. At the top right it names your computer, for example "macOS 15.2 · Apple silicon" or "Windows 11 (build 22631) · 64-bit".

![The pre-check screen when everything is ready: a green tick, "You're all set", Let's go, and Show details (10 checks)](guide/images/precheck.png)

Each row shows a state (**Ready**, **Needs action**, **Missing**, **Low**, **Too old**, **Could not check** or **Not needed now**) and why it is needed (**Required**, **Recommended**, **For API evidence** or **For Jira upload**). A Recommended row is amber, never red, because it never stops you.

| Check | Why it matters | Button |
| --- | --- | --- |
| macOS 13 Ventura or later / Windows 10 version 1903 or later, or Windows 11 | Testmate does not run on older systems. | **How to fix** opens the supported systems list |
| Screen Recording permission (Mac only) | macOS blocks screenshots without it. | **Open Settings**, then **Restart Testmate QA Evidence** |
| Microsoft Edge WebView2 Runtime (Windows only) | Testmate needs it to show its windows. | **Install latest** |
| Results folder can be written | Reports are saved there. Testmate checks the folder set in **Settings → Output and reports**, and creates it for you if it does not exist yet. | **Choose folder…** when it cannot be written |
| At least 100 MB free for results | Screenshots need space. Testmate checks the drive your results folder is on. | **Free up space** opens the storage settings |
| Capture hotkeys are free | Another app may already use one of **your** keys (the ones in Settings). | **Change keys** opens Settings → Capture |
| Chrome or Edge installed, Testmate browser extension, Browser connection registered | Only needed for API evidence (section 10). | **Get Chrome**, **Set up extension**, **Register** |
| Jira site reachable | Only shown when Jira is set up. | **Open Jira settings** |

Only **Required** items stop you. If one fails, the screen shows **Fix these to continue** with a button on each row. Click it. Testmate checks again by itself. When everything required is ready, you see "You're all set" and a **Let’s go →** button.

On a new Mac, usually only Screen Recording needs you: the results folder is created for you.

- **Something to look at.** A Recommended problem, such as low disk space or a hotkey another app uses, does not stop you. The "You're all set" card shows it in one amber line, for example "⚠ 1 thing to look at: Low disk space (64 MB free)". Click the line to see the row.
- **If a fix fails** (for example, no network while installing WebView2), the error shows on that row and the button becomes **Retry**. The message after a fix stays until your next action.
- **If the results folder cannot be written**, click **Choose folder…** and pick another folder. Testmate saves it as your output folder and checks again. If the folder is on a drive or network share that is not connected, the row says "The drive for … is not connected": connect it, or choose another folder.
- **If the check itself cannot run again**, you see "Couldn’t check again. Try Check again." The last result stays, so you can still continue if it was ready.
- **Change keys** opens Settings → Capture at the Hotkeys list. **Back** returns to the pre-check.

You can run the same check later from Home with **Run the pre-check**, or from Settings → About.

![Short clip: the pre-check on a new Mac, Open Settings for Screen Recording, Restart, then Let's go](guide/videos/precheck-fix-path.gif)

The pre-check on a new Mac: click **Open Settings**, turn Testmate on, click **Restart Testmate QA Evidence**, then **Let’s go →**. [Watch the full video (MP4)](guide/videos/precheck-fix-path.mp4)

### Allow screen recording (Mac only)

macOS asks every app for permission before it can take screenshots.

1. On the **Screen Recording permission** row, click the fix button. System Settings opens at the right page (**Privacy & Security → Screen Recording**, called **Screen & System Audio Recording** on newer macOS).
2. Turn on **Testmate QA Evidence**.
3. Back in Testmate, click **Restart Testmate QA Evidence**. macOS only applies the permission after a restart.

If the switch is on but the check still fails, click **Reset permission**. This clears the old entry, adds Testmate again and opens the settings page. Turn Testmate on again, then restart. This often happens after installing a new version of an unsigned app.

Windows has no such permission.

### Check the Capture key

After the pre-check, Home shows a card called **Check the Capture key**: "Press ⇧⌘F8 once to check the Capture key." (Ctrl+Shift+F8 on Windows).

- If the key works, you see "✓ ⇧⌘F8 works." Click **Done**.
- If nothing arrives within 10 seconds, another app may be using the key, or your laptop's top row may be set to media keys (volume, brightness). Testmate offers a different set: "Use ⌥⇧⌘7, 8, 9 and 0 instead?" (Ctrl+Alt+Shift+7, 8, 9 and 0 on Windows).
  - **Use these** switches all four main keys at once. The card then asks you to press the new Capture key once: "Keys changed. Press ⌥⇧⌘8 once to check the new Capture key." If it arrives, you see "✓ ⌥⇧⌘8 works." If it does not arrive either, the card offers **Open Settings** to record a key of your own.
  - If one of the alternative keys already belongs to another action, nothing is changed and the card says which one, for example "⌥⇧⌘8 is already used by Pass, so no key was changed. Clear it from Pass first." **Open Settings** takes you to the Hotkeys list.
  - **Keep and set later** keeps the current keys. You can change them any time in **Settings → Capture**.

This check runs once. During the check, pressing the key does not take a screenshot.

![Short clip: the Check the Capture key card; no key arrives in 10 seconds, Use these switches to ⌥⇧⌘7, 8, 9 and 0, the card asks for one press of ⌥⇧⌘8, the key arrives ("✓ ⌥⇧⌘8 works."), and Settings shows the new keys](guide/videos/F07-key-check.gif)

If the Capture key does not arrive, click **Use these** to switch to the alternative keys. [Watch the full video (MP4)](guide/videos/F07-key-check.mp4)

---

## 3. Your first run

Home is where every run starts.

![Home: Open a test case file, Quick run, and Recent runs with results, Review, Verify files and a "Not uploaded" item](guide/images/home.png)

![Short clip: Home with Recent runs, Verify files, deleting a run to the Trash, and Resume after a crash](guide/videos/F02-home.gif)

Recent runs on Home: check a run's files, move a run to the Trash, and resume a run that was in progress. [Watch the full video (MP4)](guide/videos/F02-home.mp4)

You have two ways to start:

- **Open test cases…** loads a file of test cases. Use this for planned (scripted) testing.
- **Start quick run** needs no file. Each screenshot becomes a step. Use this for exploratory testing, bug reproduction or a quick check.

**Get sample files** saves example files to your computer and tells you where they are. Open one of them to try the app. On the very first day, Recent runs is empty and offers **Try the sample**, which does the same.

**Recent runs** lists the 10 newest runs, with runs in progress first. Each row has its result, **Review** (or **Resume** for a run in progress), **Verify files** when the run was exported, and a trash icon. A run in progress also says where you stopped and when it was last saved, for example "In progress · Step 3 of 5 · 2 screenshots · last saved 8:47 AM IST". When you have more runs, the list says "Showing the 10 newest of 23 runs." with **Show all runs (23)**; **Show fewer** goes back. In a narrow window or at a large zoom, the buttons move under the run's title.

If three or more notices need your attention (for example a hotkey that could not be set and a Jira token that expires soon), Home folds them into one line, "3 things need attention · Show", so Recent runs stays on screen. Click it to see them.

### Test case file formats

Testmate reads `.xlsx` (Excel), `.csv`, `.txt` and `.md` files. Old `.xls` files are refused: open them in Excel and save as `.xlsx`. A password-protected workbook is refused too: save a copy without a password and import that.

**Excel and CSV: one row per step.**

- Required columns: **Title** and **Step**.
- Optional columns: **Case ID**, **Expected**, **Test Data**, **Preconditions**, **Postconditions**, **Priority**, **Jira**.
- Rows with the same Case ID form one test case. Without IDs, a new case starts at each filled Title cell.
- Column names are not case-sensitive, and common names also work: "Test Case" or "Scenario" for Title, "Action" or "Test Step" for Step, "Expected Result" for Expected, "Issue Key" for Jira.
- CSV files can be separated by `,`, `;` (Excel in many European languages), tab or `|`. Testmate finds the separator from the header row.
- CSV and text files can be UTF-8, UTF-16 (Excel's "Unicode Text") or Windows ANSI, so `Café` and `€` come through as written.
- If a Case ID appears again further down, both cases load: the second becomes `TC-014 (2)`.
- Header names may wrap onto two lines in the cell or end with `*` or `:` (`Title *`, `Step:`).
- The header row doesn't have to be row 1: a title row or blank rows above it are skipped (Testmate looks at the first 20 filled rows) and tells you which row it used.
- Testmate reads the first visible sheet that has a Title and a Step column. Hidden sheets (for example drop-down lists) and cover sheets are skipped. If no sheet has them, the message names each sheet it checked.
- If a few characters in a UTF-8 file can't be read, they show as `�` and Testmate names the row. Everything else keeps its text.

```csv
Case ID,Title,Step,Expected,Jira
TC-014,Place an order as a guest,Search for wireless headphones,Matching products are listed with price and rating.,QA-1423
TC-014,,Open a product and add it to the cart,Cart count shows 1.,
TC-014,,Open the cart and click Proceed to checkout,Delivery address page opens.,
```

Testmate reads cells as Excel shows them, so `007` stays `007` (also when it is a number formatted as `000`), 15% stays `15%`, a date stays as its cell shows it (`1/1/2025` or `01-Jan-25`), and `1-2` is not turned into a date. Formulas and macros never run: a formula cell gives the value Excel last showed.

**Plain text (`.txt` or `.md`).**

- A line starting with `#` starts a test case.
- Numbered (`1.`, `1)`) or bulleted (`-`, `*`, `+`) lines are steps.
- `=>` separates the step from its expected result.
- `@jira QA-1423` links the case to a Jira issue.
- Any other line (ordinary text) is ignored and counted, so a `.md` file can keep notes between cases. A deeper heading without a case ID inside a case, such as `### Steps`, is a section label, not a new case.
- A heading with a case ID but no steps is listed under **Rows skipped**, so a case is never lost without a word.

```markdown
# TC-014 Place an order as a guest @jira QA-1423
1. Search for wireless headphones => Matching products are listed with price and rating
2. Open a product and add it to the cart => Cart count shows 1
3. Open the cart and click Proceed to checkout => Delivery address page opens
```

If some rows cannot be read, or there is something worth knowing, Run setup shows one panel above the case list, for example "2 rows skipped · 1 note · 4 text lines ignored". It lists:

- **Rows skipped**, with the row number and the reason. The good rows still load.
- **Notes**: nothing was dropped, but you should know, for example a case ID used twice (the second is loaded as `TC-014 (2)`) or which sheet was read.
- How many lines of plain text in a `.txt` or `.md` file were ignored.

A short panel is open; a long one is folded: click its line to open it.

**Your columns have other names.** If the file has no Title or Step column that Testmate recognises, Testmate asks **Which columns are Title and Step?** Pick the column that holds the test case name and the column that holds one step per row (and the sheet, for a workbook), then click **Open with these columns**. Your file is not changed, and the other columns (ID, Expected, Test data, Jira) are still found by their usual names. You pick the columns again the next time you open the file. Click **Cancel** to rename the headers in your file instead.

![The column-mapping dialog: "TC-names.csv has no Title column." with Title set to Name and Step set to "Do this"](guide/images/import-mapping.png)

If a file has no test cases at all, Run setup names the file, says what a case needs, and offers **Get sample files** so you can see a working file.

![Short clip: open TC-014.csv, trust the project's testmate.yml, pick the case and start the run](guide/videos/F03-import-main.gif)

Opening a test case file: trust the team settings file, pick a case, then click **Start run**. [Watch the full video (MP4)](guide/videos/F03-import-main.mp4)

### Run setup

After you open a file, **Run setup** lists the cases in it.

![Run setup: the case list on the left with TC-021 picked, and Run details on the right with Tester, Jira issue key, App base URL ("From testmate.yml"), Build and commit, Browser, viewport and zoom, Environment and Test account and role](guide/images/run-setup.png)

![Short clip: open a file with 3 cases, Enter says "Pick a case to start.", pick TC-021, Start run shows every error at once, fix them and start](guide/videos/F05-run-setup.gif)

Run setup from picking a case to the capture bar. [Watch the full video (MP4)](guide/videos/F05-run-setup.mp4)

1. Under **Select a case to run**, pick one case. A file with only one case picks it for you. With several cases, **Start run** stays off until you pick one, and the screen says "Pick a case to start."
2. Fill in **Run details**. These are printed on the report cover:
   - **Tester**: your name. It cannot be empty.
   - **Jira issue key (optional)**: for example `QA-1423`. It is filled in from the file's Jira column when there is one. If you type a key yourself, picking another case does not replace it. Leave it empty if you do not use Jira.
   - **App base URL**, **Build and commit**, **Browser, viewport and zoom**, **Environment**: the environment you are testing. A value that comes from a team settings file says so under the field, for example "From testmate.yml".
   - **Test account and role (no password)**: never type a password here.
3. Click **Start run**.

Empty fields are allowed. The report lists them as "Not recorded". The line under the fields shows what Testmate adds by itself: the OS, the screen size and the language and region.

If something needs fixing, every problem shows at once, in red under its field, and the cursor goes to the first one.

For a new run, Testmate clears the title, Jira key, build and account, and keeps your name and environment from the last run, because those rarely change.

If a file called `testmate.yml` sits next to your test case file, Testmate asks **Use this project's settings?** first. See [Team settings file](#team-settings-file-testmateyml).

### Quick run

Click **Start quick run** on Home. A setup screen called **Quick run** lets you add an optional title and your run details. Click **Start quick run** again.

In a Quick run:

- Each Capture with no current step adds a new step.
- You can type a step name in the bar, where it says "Step 1: what are you checking? (optional)". A step you don't name is called "Step 1", "Step 2" and so on. What you type is saved when you move on, also when you press a hotkey or Pass.
- **＋ Step** adds an empty step after the current one.
- **Finish ✓** stays disabled until you take at least one screenshot. The bar says "Capture at least one screenshot first."
- When you finish, empty steps (no screenshot, no result) are dropped from the report.
- If steps have screenshots but no result, **Finish ✓** asks first, for example "2 steps have screenshots but no result." Choose **Mark Passed**, **Leave Not run**, or **Keep testing** (Esc).

If you leave the title empty, the run is called "Quick run" plus the start time. The hint under the title shows it, for example: Leave empty to use "Quick run 14:05".

![Short clip: start a Quick run, capture and name step 1, Pass, capture and name step 2, then Finish asks about the steps with no result and Mark Passed opens Review](guide/videos/F04-quick-run.gif)

A Quick run from start to Review: each Capture adds a step that you can name in the bar. [Watch the full video (MP4)](guide/videos/F04-quick-run.mp4)

---

## 4. The capture bar and hotkeys

When a run starts, the Testmate window becomes a small **capture bar** that floats on top of other windows. It never takes the keyboard away from the app you are testing: clicking a bar button presses it at once (no first click to "wake" the window), and you can keep typing in your app straight after. On a Mac the bar also shows over full-screen apps and on every desktop (Space).

**Move it** by dragging an empty part of the bar. Testmate remembers the place for your screen setup (for example "laptop alone" and "laptop + monitor" each keep their own place). If you unplug the monitor the bar was on, it comes back to the bottom-centre of your main screen within a second.

![The capture bar during a planned run: Step 1/5, the step text and expected result, image count, Finish, and a row of buttons: Capture, Pass, Fail, Blocked, Skip, previous, next and more. A green "Saved Fig 1.1" message with Undo shows in the line under the buttons for a few seconds](guide/images/capture-bar.png)

**Top row:** the step number (Step 1/5 means step 1 of 5), a progress line, the step status, the step text and its expected result, the number of screenshots for this step (▣ 1), and **Finish ✓**. A long step is cut to one line: click it (or press Enter on it) to read all of it, and click again or press Esc to close. While a planned step has no screenshot yet, the line under it reads "Press Capture or ⇧⌘F8" (Ctrl+Shift+F8 on Windows).

**Bottom row:**

| Button | What it does |
| --- | --- |
| **◉ Capture** | Takes a screenshot for the current step. |
| **✓ Pass**, **✕ Fail**, **■ Blocked**, **↷ Skip** | Marks the step (section 5). |
| **‹** and **›** | Go to the previous or next step. |
| **＋ Step** | Quick run only: adds a step. |
| **⋯** | More actions (below). |

The **⋯** menu has:

- **↻ Retry**: starts a new attempt on this step (see [Retries](#retries)).
- **＋ Add step**: planned run only. Adds a step after this one that was not in the test case.
- **⌗ Region**: takes one screenshot of an area you draw, this time only.
- **☰ Review**: opens Review without ending the run. Use **← Back to run** to return.
- **◐ Show in shares** ("Show Testmate in screen shares (this run)"): lets people in a call, or a screenshot, see Testmate until this run ends. Use it for a quick demo; your setting is not changed and protection comes back when you finish or stop. It only shows while **Hide Testmate from screenshots and screen sharing** is on.
- **■ Stop**: ends the run early. It asks "Stop the run? Steps not done stay Not run." with **Keep testing** and **Stop run**.

![A Quick run bar: the step field says "Press Capture or ＋ Step to add step 1", Pass, Fail, Blocked and Skip are dimmed, there is a ＋ Step button, and a line under the bar says "Capture at least one screenshot first."](guide/images/quick-run-bar.png)

![Short clip: the capture bar during a run: Capture, the Saved toast, Pass, the Result menu with arrow keys, the ⋯ menu and the Stop confirm](guide/videos/F06-capture-bar.gif)

The capture bar during a run: capture, mark a step, use the Result menu keys, then open ⋯ and Stop. [Watch the full video (MP4)](guide/videos/F06-capture-bar.mp4)

### After each screenshot

A small message appears in the line under the buttons for 5 seconds: "Saved Fig 1.1" with a thumbnail and **Undo**. It waits while your pointer is on it, so you have time to click Undo, and it never covers the step text, the image count, Finish or the buttons. A long message ends with "…": point at it to read all of it. Fig 1.1 means step 1, image 1. **Undo** (or the Undo hotkey) removes that screenshot. The message appears the same way when you capture with the Capture or Region key from another app, and the keyboard stays in that app.

Testmate also warns you about these problems:

- "Same as the previous screenshot", with **Remove**: you captured the same screen twice.
- "Almost all black: protected content?" with **Remove** and **Keep**. Protected video (Netflix, Prime Video) and some apps block screenshots.
- Low disk space: the message reads, for example, "Saved Fig 1.1 · Disk low: 80 MB free".

If a capture fails, a red message at the top of the bar says why, for example "The screen could not be captured: … Try again, or open the pre-check." It stays until your next action, with **Retry** and **Open pre-check**. If Screen Recording is off, the message has **Try again** and **Open pre-check** and leaves "Step N/M" visible. Other red messages on the bar stay until your next action, or until you click them.

If you press the Capture or Region key when no run is open, Testmate asks "Start a quick run?". **Start** starts a quick run and takes the screenshot as step 1. **Cancel** (or Esc) captures nothing.

Presses are handled one at a time, in the order you pressed them. Holding a key down takes one screenshot, not many.

The bar and its messages never appear in your screenshots.

### What gets captured

By default, Capture takes the full screen that shows the app you are testing. You can change this in **Settings → Capture** (section 12):

- **Full screen**: the whole screen.
- **Selected region**: an area you draw. A dimmed overlay appears over a still picture of the screen from the moment you pressed the key. That picture is what gets saved, so menus that close on their own are still in it. Drag to select the area. Or press an arrow key to place a box, then use the arrow keys to move it 1 px (**Shift** + arrow: 10 px, **Alt** + arrow: resize) and **Enter** to capture it. Press **Enter** to reuse the last box, or **Esc** to cancel. **Esc** and waiting 2 minutes capture nothing. If the screen changed since the last box (another resolution, scale or monitor), the overlay says "The screen changed. Draw the region again."
- **Ask each time**: at each Capture, the bar asks with **Full screen [F]** · **Region [R]** · **Cancel**.
- **Which screen**: with several monitors, choose the screen with the app under test, all screens, or the main screen.

Screenshots are saved at full screen resolution, so text in them stays sharp.

![Short clip: the region overlay shows a still picture of a demo shop page with its cart menu open; drag a box around the menu, then place a second box with the arrow keys, move it with Shift+arrow, resize it with Alt+arrow and press Enter](guide/videos/F08-region.gif)

Region capture: the overlay is a still picture of the screen at the key press. Drag a box, or place one with the arrow keys and press **Enter**. [Watch the full video (MP4)](guide/videos/F08-region.mp4)

![Short clip: with Ask each time, Capture shows Full screen [F], Region [R] and Cancel on the bar](guide/videos/F08-ask.gif)

Ask each time: press **F** for the full screen, **R** for a region, or **Esc** to capture nothing. [Watch the full video (MP4)](guide/videos/F08-ask.mp4)

### Default hotkeys

A hotkey is a key combination that works in any app, even when Testmate is in the background. Four actions have keys from the start:

| Action | Mac | Windows |
| --- | --- | --- |
| Capture | ⇧⌘F8 (Cmd+Shift+F8) | Ctrl+Shift+F8 |
| Region | ⇧⌘F9 (Cmd+Shift+F9) | Ctrl+Shift+F9 |
| Result menu | ⇧⌘F10 (Cmd+Shift+F10) | Ctrl+Shift+F10 |
| Show or hide bar | ⇧⌘F7 (Cmd+Shift+F7) | Ctrl+Shift+F7 |

If you chose the alternative set during the first key check, the keys are ⌥⇧⌘ (Ctrl+Alt+Shift on Windows) plus 7 (Show or hide bar), 8 (Capture), 9 (Region) and 0 (Result menu). Digits always show as digits, whatever your keyboard layout.

On a Mac, Testmate writes the modifier keys in the order macOS menus use: ⌃ Control, ⌥ Option, ⇧ Shift, ⌘ Command. So Cmd+Shift+F8 is written ⇧⌘F8.

**Region** uses your region setting: it draws a new box each time, or reuses your saved box if you chose **Same region every time**.

**Laptop tip:** on many laptops the top row controls volume and brightness. To press F8, hold the **Fn** key too: for example Fn+⇧⌘F8. If that is awkward, choose the alternative keys or record your own.

### The Result menu

Press the Result menu key (⇧⌘F10 or Ctrl+Shift+F10) to mark a step without the mouse. The bar takes the keyboard and shows a line of single-letter keys.

![The bar in Result menu mode, with the line "Result keys: P Pass · F Fail · B Blocked · K Skip · N Next · ← → · U Undo · Esc done"](guide/images/result-menu.png)

The letters are the keys where P, F, B, K, N and U sit on an English keyboard. They work with any layout or input method, for example Russian, Greek, Arabic, or Japanese with the input method on.

| Key | Action |
| --- | --- |
| P | Pass |
| F | Fail (opens the Fail panel) |
| B | Blocked (opens the panel) |
| K | Skip (opens the panel) |
| N or → | Next step |
| ← | Previous step |
| U | Undo the last screenshot |
| Esc | Done: gives the keyboard back to the app you are testing |

### Set your own keys

All 12 bar actions can have a key: Capture, Region, Result menu, Show or hide bar, Pass, Fail, Blocked, Skip, Next, Previous, Undo and Focus bar. Only the first four have one by default. The list also has **Pause AI apps** (section 11), with no default key. **Focus bar** lets keyboard users move through the bar's buttons with Tab; a ring shows which button is selected, and **Esc** gives the keyboard back to the app you were testing. After the Fail panel (Save or Cancel), the keyboard also goes back to that app.

1. Open **⚙ Settings → Capture** and scroll to **Hotkeys**.
2. Click **Record** on a row. The button changes to **Press keys…**. While it listens, your hotkeys are paused so they don't fire.
3. Press the combination. Press **Esc** to cancel. If you switch to another window, recording stops and the row says "Recording stopped. Click Record to try again."
4. Click **Clear** to remove a key from an action. The row says "… key cleared." with **Undo**, which gives the key back.

Each row shows **OK**, **Not set**, or **Used by another app**.

On Windows, a letter is saved as the letter printed on the key you pressed, also on German (QWERTZ) and French (AZERTY) keyboards.

If a `--config` file sets a key, its row shows "Overridden by <path>", and **Record** and **Clear** are greyed out. Change that key in the file.

![Settings, Capture tab: What to capture, Which screen, "Hide Testmate from screenshots and screen sharing" ticked with its "On by default" hint, "Move to the next step after Pass or Fail" ticked, the stamp options, and the Hotkeys list. The Pass row shows a refused key with the reason](guide/images/settings-capture.png)

![Short clip: Record on Pass; ⌘C is refused, ⇧⌘F8 is refused because Capture has it, ⇧⌘F2 is accepted, then Clear removes a key and Undo gives it back](guide/videos/F07-hotkeys-record.gif)

Recording a key: a refused key shows why, and Record keeps listening for another one. [Watch the full video (MP4)](guide/videos/F07-hotkeys-record.mp4)

### The hotkey rule

Global keys work in every app, so Testmate only accepts combinations that do not break other apps. A key is allowed if it is one of these:

- **An F-key (F1 to F24) with ⇧ and at least one of ⌘, ⌥ or ⌃** (Shift and Ctrl or Alt on Windows), for example ⇧⌘F2 or Ctrl+Shift+F2. An F-key with only one modifier is often taken by the system or by assistive tools: ⌘F5 turns VoiceOver on, ⌃F2 moves to the menu bar, Ctrl+F4 closes a browser tab, Alt+F11 opens the Office macro editor.
- **⌥⇧⌘ with a letter or a number** (Ctrl+Alt+Shift on Windows), for example ⌥⇧⌘K. On a Mac, ⌘ is needed: ⌃⌥ without ⌘ belongs to VoiceOver.

Everything else is refused, and the row says why:

| You pressed | Message |
| --- | --- |
| ⌘C, Ctrl+V, ⌘F5, Ctrl+F4 or similar | "⌘C is used by other apps (Copy, Paste…). Try a key like ⇧⌘F2 or ⌥⇧⌘K." (Windows: "… Try a key like Ctrl+Shift+F2 or Ctrl+Alt+Shift+K.") |
| A key the system keeps, such as ⌘Q, ⌘Tab, ⇧⌘4, ⌥⇧⌘Q (log out), ⌃⌥⇧ with a letter (VoiceOver), Alt+Tab or Alt+F4 | "… is kept by the system. Try another key." |
| A number on the number pad | "… is on the number pad. Use the number keys above the letters, not the number pad." |
| Ctrl+Alt+Shift with a key that types a character on your keyboard layout (Windows) | "… types a character on your keyboard. Try another key." |
| A key another action already has | "… is already used by Capture. Press another key, or clear it from Capture first." |

Punctuation, arrow keys and Space are never allowed.

**One key runs one action.** Two actions can never share a key. To move a key from one action to another, **Clear** it from the first action, then **Record** it on the second.

If you record a key another app already uses, nothing changes and the row says so: "⇧⌘F12 is used by another app. Your key ⇧⌘F9 still works."

If another app holds one of your keys when Testmate starts, that row shows **Used by another app**, and Home shows "1 hotkey could not be set. Another app may use it." with **Try again** and **Open Settings**. **Open Settings** goes straight to the row and puts the focus on its **Record** button. After you close the other app, click **Try again** (on Home, or under the Hotkeys list) and Testmate registers the key again.

If you upgrade and a key you set earlier no longer meets the rule, Testmate tells you with "Your key for … can't be used any more." and a **Set key** button. It never drops a key without telling you.

### Show or hide the bar

Press the Show or hide bar key (⇧⌘F7 or Ctrl+Shift+F7) to hide the bar while you work, and press it again to bring it back.

---

## 5. Marking steps

Every step has one status. The bar buttons are **Pass**, **Fail**, **Blocked** and **Skip**. A step nobody marked stays **Not run**.

| Button | Status | What you must add | What happens next |
| --- | --- | --- | --- |
| **✓ Pass** | Pass | Nothing. The report says "As expected." | Moves to the next step when **Move to the next step after Pass or Fail** is on (the default); stays when it is off |
| **✕ Fail** | Fail | The actual result | Same setting: moves on once saved, or stays when it is off |
| **■ Blocked** | Blocked | A reason and the actual result | Always stays on the step |
| **↷ Skip** | Skipped | A reason | Always moves to the next step |

The setting is in **Settings → Capture**. "Moves on" means the next step that is still Not run. You can mark steps in any order, and go back with **‹** to change a status. The button of the step's current result is shown pressed, and each status chip has its own shape: ✓ Pass, ✕ Fail, ■ Blocked, ↷ Skipped (outlined), ○ Not run.

After each mark, a short message such as "✓ Step 1 Pass" offers **Undo** for 5 seconds. The Undo key (or U in the Result menu) takes back the newest capture or mark, newest first. A fast double press of Pass marks only one step.

When every step has a result, the bar says "All 5 steps marked. Finish ✓ when ready." and **Finish ✓** gets the focus.

If you change a result during the run (for example Fail, then Pass after a fix), Review and the report show "Changed during run: Fail → Pass, 14:32 (was: Cart stays 0)." instead of a second attempt.

![Short clip: mark step 1 Pass (with Undo), step 2 Fail, step 3 Blocked, step 4 Skip, then Finish asks "1 step is not run. Finish anyway?" and Review shows the result with counts](guide/videos/F09-mark-steps.gif)

Marking steps from the bar, then **Finish** to see the overall result. [Watch the full video (MP4)](guide/videos/F09-mark-steps.mp4)

![Short clip: in the Result menu, P marks Pass twice, ← goes back, B opens Blocked, then N and Esc](guide/videos/F09-result-keys.gif)

Marking steps with the Result menu keys only. [Watch the full video (MP4)](guide/videos/F09-result-keys.mp4)

### The Fail panel

**Fail**, **Blocked** and **Skip** open a small panel above the bar.

![The Fail panel for step 1: the Expected line, the Actual result (required) box with text, Severity with None, Critical, Major, Minor and Trivial, Log bug in Jira and Link existing bug buttons, the key hint, and Cancel, Save and stop run, and Save as Fail](guide/images/fail-panel.png)

The cursor is already in the text box, at the end of any text that is there. Under the step name, **Expected:** shows what should have happened (one line; click or Tab to it to read all of it).

- **Fail:** type what happened in **Actual result (required)**. "What happened instead?" Optionally choose a **Severity**: Critical, Major, Minor or Trivial. There is no default: leave it on **None** if you don't rate it. Tab to the choices and use the arrow keys. The severity is shown in Review, in the report and in the Jira comment, and **Log bug in Jira** uses it for the bug's priority (section 9). Only Fail steps have a severity.
- **Blocked:** choose a reason under **Why is this step blocked?**: Environment down, Test data, OTP/Captcha, Third party or Other. Then type the actual result.
- **Skip:** type a **Reason for skipping**.

Buttons:

- **Save as Fail** (or **Save as Blocked**, **Save as Skipped**) saves the status.
- **Save and stop run** (Fail only) asks first: "Stop the run? 3 steps not run yet become Blocked." **Stop run** saves the Fail and ends the run; the steps after it become Blocked with the reason that an earlier step failed. **Keep testing** (or Esc) goes back to the panel. If the Fail was saved but the run could not stop, you see "Saved as Fail, but the run did not stop: … Choose Stop run to try again."
- **Cancel** (or Esc) closes the panel without changing the status.
- **⌘↩** on a Mac, **Ctrl+Enter** on Windows, saves (the panel shows the key). Add Shift for **Save and stop run**.

If a required field is empty, the panel says so next to it, for example "Fail needs an actual result." or "Choose why the step is blocked.", and puts the cursor there. While a save is running, Esc and Cancel wait for it.

If the step has no screenshot yet, the panel says "No screenshot for this step yet." with **◉ Capture now**. It takes the screenshot without closing the panel. This is a reminder, not a rule. With **Ask each time**, **Capture now** and the Capture key ask **Full screen [F]** · **Region [R]** · **Cancel** in the panel; Esc closes only that choice.

With Jira set up, a Fail or Blocked step also shows **Log bug in Jira** and **Link existing bug** (section 9). Clicking either one saves the step with your text first. On a Fail step, when you close the bug window, the bar follows **Move to the next step after Pass or Fail**, the same as **Save as Fail**. The **API calls** tab appears when the browser extension is connected (section 10).

![Short clip: Fail on step 1, type the actual result, open API calls, preview the masked POST 500, tick it, Attach 1, then Save as Fail](guide/videos/F10-fail-panel.gif)

The Fail panel: type what happened, attach the failing API call, then **Save as Fail**. [Watch the full video (MP4)](guide/videos/F10-fail-panel.mp4)

### Drafts: your text is never lost

If you press **Cancel** or Esc after typing, Testmate keeps your text as a draft for that step. When you open the panel again, it says "Your unsaved note is back." Drafts survive a crash too. The step status does not change until you save.

If the draft cannot be written (for example the disk is full), the panel says "Could not keep your note: …" and stays open when you press Cancel, so you can copy the text. Press Cancel again to close without it.

![Short clip: type in the Fail panel, press Esc, reopen and see "Your unsaved note is back.", save it, then Skip and Blocked with their reasons](guide/videos/F10-drafts-reasons.gif)

A draft comes back after Esc; Skip and Blocked ask for a reason. [Watch the full video (MP4)](guide/videos/F10-drafts-reasons.mp4)

### Retries

Sometimes you want to try a step again, for example after a flaky failure. Use **⋯ → ↻ Retry**. Testmate starts a new attempt on the same step ("New attempt started"). Each attempt keeps its own screenshots, status and actual result. The step's status is the status of its last attempt, and the report lists every attempt.

### Overall result

When the run ends, Testmate works out one overall result:

1. Any step Fail → **Failed**.
2. Otherwise, any step Blocked → **Blocked**.
3. Otherwise, any step Not run → **Incomplete**.
4. Otherwise, no step Pass (all Skipped) → **Incomplete**.
5. Otherwise → **Passed**.

Review shows why, for example "Step 2 failed · 3 Pass · 1 Fail · 1 Not run". Click a count to jump to that step. To set a different overall result by hand, use **Change overall result…** in Review (section 6).

### Finish or stop

- **Finish ✓** ends the run and opens Review. If steps are still Not run, it asks first: "2 steps are not run. Finish anyway?" Choose **Finish** or **Keep testing**.
- **⋯ → ■ Stop** ends the run early. Steps you did not reach stay Not run.

### If the app or the computer crashes

Testmate saves every screenshot and every change the moment it happens. If the app closes unexpectedly, open it again. On Home, the run shows "In progress" under **Recent runs**, with the step you were on and the time of the last save. Click **Resume** to carry on where you were.

If something could not be read back, or you left a note unsaved, a yellow notice in the line under the bar's buttons says so (a "Saved" message takes that line for a few seconds first, then the notice comes back), for example: "Run restored after an unexpected close. 1 change could not be read and was skipped; everything else is back. Your unsaved note on step 2 is kept." The notice stays until you click **OK**, also while you keep marking steps and capturing. In Review it shows as a note at the top until you click **OK**. A step with an unsaved note shows a small **Draft** tag on the bar.

If a run's save file is so damaged that the run can't be opened, the run still shows on Home as "Unreadable run · Can't open — damaged", with the number of screenshots it holds. **Show folder** opens its folder so you can copy the screenshots; the trash icon deletes it.

If Testmate closes during an export, the next export of that run reuses the same report folder; no second `_2` folder is made. If the export had already finished writing the reports, Testmate completes it at the next start. **Verify files** on a folder whose export didn't finish says "This export didn't finish. Export the run again."

Testmate runs once per computer account. Opening it a second time brings the open window to the front instead, so two windows can never write to the same run.

![Short clip: after a crash, Home shows the run as In progress; Resume opens the bar with a note on what was restored, and the unsaved Fail note on step 2 is back](guide/videos/F12-resume-after-crash.gif)

Resume after a crash: the bar comes back where you were, and your unsaved note is kept. [Watch the full video (MP4)](guide/videos/F12-resume-after-crash.mp4)

---

## 6. Review

Review shows the whole run, step by step. It opens when you finish, from **⋯ → ☰ Review** during a run, from **Review and edit** on the Done screen, or from **Review** on a Recent runs row.

![Review steps for TC-014: Overall result Failed with "Step 2 failed · 1 Pass · 1 Fail · 3 Not run", Change overall result, step cards with screenshots and status menus, and Not run cards with a coloured edge](guide/images/review.png)

At the top: **← Home** (or **← Back to run** while the run is still active), **Continue testing**, **Upload to Jira** (only when Jira is on) and **Export report**. The banner shows the overall result.

![Short clip: in Review, change step 2 from Fail to Pass with a reason, open a screenshot full size and move with the arrow keys, then set the overall result by hand with a reason](guide/videos/F13-review-edit.gif)

Fixing a run in Review: change a status with a reason, view screenshots full size, and set the overall result. [Watch the full video (MP4)](guide/videos/F13-review-edit.mp4) · [Delete and restore a step, export, then edit again (MP4)](guide/videos/F13-review-delete-export.mp4)

### Fix a step name

Click the pencil next to a step name. Type the new name and press Enter, or Esc to cancel. A name cannot be empty.

### Change a status

Click the status on the right of a step card. Choose **Pass**, **Fail**, **Blocked** or **Skipped**.

- Pass saves at once, except from Fail, Blocked or Not run: then Testmate asks **Why is step 2 Pass now?** and you must give a reason.
- Fail, Blocked and Skipped open a small form in the card for the actual result or reason. Save with **Save as Fail**, **Save as Blocked** or **Save as Skipped**. A missing field is named in red under it.
- Choosing the status the step already has changes nothing.
- **Not run** cannot be chosen: a step nobody tested cannot be un-tested.

An edited step shows "Edited in review". The card and the report record every change, for example "Changed in review: Fail → Pass, 14:32 (was: Cart stays 0; reason: Fixed in build 42)." and "Name edited in review (was: Open the cart)." This keeps the audit trail honest. When a change moves the overall result, Review says so at the top: "Overall result changed in Review: Failed → Passed."

Not run steps have a coloured edge and say "Not run: no result yet." A result with no screenshot shows a **No screenshot** tag.

### Change the overall result

After the run has ended, **Change overall result…** under the banner lets you set the result by hand, with a reason, for example when a lead signs off a known issue. The banner then reads "Overall result: Blocked (set in Review)", and the report cover shows your result and reason. A Fail step still can't be overruled to Passed. **Use the step result again** removes your choice.

### View a screenshot

Click a thumbnail (or Tab to it and press Enter) to see it full size. **←** and **→** move between the run's screenshots, **Esc** closes, and **Remove** works inside the viewer too. When you close it, you are back on the thumbnail you last looked at. A screenshot whose file is missing shows "Image file missing" instead.

### Remove and restore screenshots

Click **Remove** under a screenshot. A message "Removed Fig 2.1" with **Undo** appears for 8 seconds. You stay where you were: the focus moves to the next screenshot's Remove, or to the step's status.

Removed screenshots and deleted steps are listed at the bottom under **Removed (N)**, each with **Restore**. A deleted step is listed by its name ("Step: Open the cart"); a screenshot by its step and capture time ("Step 2 image · 14:05:01"), with a small picture of it. "Restore puts an image or step back where it was." You can restore for as long as the run exists.

A removed screenshot is left out of the report. The original file is kept in Testmate's own data folder, and the run's file list records it as removed.

### Delete a step

Click the trash icon on a step card.

- If the step has screenshots or bugs, Testmate asks first, for example "Delete step 3 and its 2 screenshots from this run?"
- If it has neither, it is deleted at once, with **Undo**.

The steps are renumbered. A run must keep at least one step, so the last step cannot be deleted; the card says "A run needs at least one step."

### Add a step

Between step cards, click **＋ Add a step here**. Type what the step does, then click **Add and capture**. Testmate reopens the run if needed and takes you to the bar on the new step.

### Continue testing

**Continue testing** takes you back to the capture bar.

- During a run, it is the same as going back to the run.
- After you finished or stopped, it reopens the run. The report notes "Run reopened at …" for each reopen.

### Changes after export

If you edit a run after exporting it, Review says "Changed since the last export. Export again to update the report." The button reads **Export again**. The next export is saved as a new report version (section 7).

---

## 7. Export the report

Click **Export report** in Review. Testmate writes the report on your computer. No internet connection and no Jira are needed.

Before writing, Testmate may ask you to confirm:

- "2 steps have a result but no screenshot: Step 1 (Pass), Step 4 (Fail)." Choose **Back to review** or **Export anyway**.
- "3 steps are Not run. Export anyway?" Choose **Cancel** or **Export anyway**.

While it writes, Review is locked so nothing changes under it. When it is done, the **Report saved** screen opens. It names both report files (Word and PDF). A warning, for example about characters the PDF can't show, sits above the buttons and says where: "Where: cover; steps 1–3."

![Short clip: Export report in Review, the Report saved screen with both file names, Open Word and Open PDF, then Review and edit, remove a screenshot and Export again for version 2](guide/videos/F14-export-main.gif)

Exporting a run, opening the report and its folder, then exporting again after an edit. [Watch the full video (MP4)](guide/videos/F14-export-main.mp4)

**If an export fails or is interrupted**, the message says what to do:

| Message | What to do |
| --- | --- |
| "Not enough disk space to export. Free about 120 MB, then click Export report again." | Free that much space. Testmate checks before it writes anything, using the size of this run's screenshots. |
| "Testmate can't write to <folder>. Choose another folder in Settings → Output and reports." | The folder is read-only or locked (for example a share you can't write to). Pick another folder in Settings, then export again. |
| "Fig 3.2 (step 3) was changed after capture, so it can't go in the report. Remove it in Review to export the rest." | The screenshot file changed on disk after it was taken, so it is no longer evidence. Remove it in Review and export again. |

If the app closes mid-export, just click **Export report** again. A failed attempt leaves no half-written reports behind and does not use up a version number, so the next export gets the number the failed one would have had.

![Report saved: "Saved on this computer only. Nothing was uploaded.", Overall: Failed, both report names and the folder, and buttons Open PDF, Open Word, Open folder, Review and edit, Retest this case and Back to Home](guide/images/done.png)

| Button | What it does |
| --- | --- |
| **Open PDF** / **Open Word** | Opens that report file. A format you turned off has no button. |
| **Open folder** | Opens the run's folder. |
| **Review and edit** | Goes back to Review to correct something, then export again. |
| **Upload to Jira** | Shown only when Jira is on (section 9). |
| **Retest this case** | Shown when a step is Fail or Blocked. "Starts a new run of all 5 steps, linked to this one." See [Retest](#retest). |
| **Back to Home** | Closes the run. |

![Short clip: fail step 2, finish and export, click Retest this case, type the build 2.14.1 and press Enter, the Retest run opens on step 1, pass all 5 steps and export: Overall Passed](guide/videos/F16-retest.gif)

Retesting a failed case: **Retest this case** asks for the build, then starts a new linked run of the same case. [Watch the full video (MP4)](guide/videos/F16-retest.mp4)

### Retest

**Retest this case** is on the Done screen and in the Review header of an ended run with a Fail or Blocked step. It first asks for the **Build under test** (optional; the earlier build is not copied). **Cancel** or Esc creates nothing; **Start retest** or Enter starts the run.

The new run has the same test case and Jira key, every step reset to Not run, your name from Settings, and today's app version and OS. The bar shows a **Retest** tag, Review and Done say "Retest of the run of 19 Dec 2026, 14:05 (Failed).", the Home row says "Retest", and the report cover has a **Retest of** line. A retest of a Quick run keeps the step names and shows each step's earlier screenshot as an "Earlier run" reference, in the bar and in Review. These references are never saved in the new run or its report.

You can only retest a run that has ended.

### What is in the report

The Word and PDF reports have the same content:

- **Cover:** title, overall result, counts per status, tester, start and end times, Jira key, and the environment from Run setup. Empty fields are listed on one line as "Not recorded: …".
- **Summary table:** one row per step with its number, text, result and number of images. When failed steps have a severity, a line above it counts them, for example "Fail severity: 1 critical, 2 major".
- **One section per step:** action, expected result, actual result ("As expected." for Pass), the severity of a Fail when one was chosen ("Severity: Major"), every attempt, and every screenshot with its caption and capture time, for example "Fig 3.2 · 14:41:08 IST". Bugs linked to the step and attached API calls are listed too.
- **Audit lines:** edits made in Review, deleted steps and reopened runs.

The page is A4 or Letter (see **Paper size** in section 12), with 2 cm margins in both formats. The cover, the summary and the checksums are portrait. A step with a normal widescreen screenshot is printed on landscape pages, so the text in the screenshot is larger. The first screenshot of a step always shares the page with the step's heading: a tall one is made smaller to fit there rather than leave the heading alone on a page.

The Word file's properties (File → Info) show the report title, the tester as author and the export time. Nothing else about you or your computer is stored there. Each screenshot in the Word report has its caption as alt text, for screen readers.

All times follow your computer's 12-hour or 24-hour setting and its time zone. The report states the time zone once, for example "Time zone: IST (UTC+05:30)".

Screenshots in the report are at full screen resolution, so text is as sharp as on screen. The page only scales them to fit.

### Formats

Choose the formats in **Settings → Output and reports**. At least one stays on.

![Settings, Output and reports tab: Save reports to, Folder for each run, File name pattern with its Preview, Formats with Word (.docx) and "PDF archive-safe", Report image format and Paper size](guide/images/settings-output.png)

- **Word (.docx)**: easy to edit or copy from.
- **PDF archive-safe**: the PDF is saved as PDF/A-2b, which means it carries its own fonts and looks the same on any computer, years from now.
- **Original screenshots**: always saved, as PNG files. They cannot be turned off, because they are the evidence.

The Word report shows every script. The PDF uses one font (Noto Sans), which covers Latin, Greek and Cyrillic text. Other characters, such as Tamil, Hindi, Arabic, Hebrew, Chinese, Japanese or emoji, appear as "?" in the PDF. When that happens, the Done screen says "Some text uses characters the PDF can't show; the Word report has them." Support for more scripts in the PDF is planned.

### Files and folders

By default, reports go to a folder called **Testmate QA Evidence Results** in your home folder:

- Mac: `~/Testmate QA Evidence Results`
- Windows: `%USERPROFILE%\Testmate QA Evidence Results`

Each run gets its own folder, by default `{date}/{case}`, for example `2026-12-18/TC-014`. If you run the same case twice on the same day, the second folder gets `_2`.

The report file name follows the pattern `{case}_{title}_{result}_{date}_{time}`, for example:

`TC-014_Place-an-order-as-a-guest_Failed_2026-12-18_1441.docx`

Inside the run folder:

| Item | What it is |
| --- | --- |
| `….docx` and `….pdf` | The report |
| `images/` | Original screenshots, named by step and figure, for example `step-03_fig-3.2_1a2b3c4d.png` (step 3, Fig 3.2; the last part keeps the name unique). The name records the numbers at capture time: if you later insert a step or remove a screenshot, the report's figure numbers can move, and the checksum page at the end of the report says which file each figure is. Runs from before 19 Dec 2026 use `step-<id>_1.png`. |
| `files/` | Attached API calls and console logs, if any |
| `manifest.json` | The run's file list with a fingerprint of every file, the Testmate version that exported it and the export time in UTC (used by Verify, section 8) |

You can change the folder, the folder layout and the file name pattern in Settings (section 12).

### Report versions

Exporting again never overwrites an earlier report. The first export has no suffix. Later exports are saved as `_v2`, `_v3` and so on, next to the earlier ones. The Done screen shows "Version 2".

The `{result}` part of the name is fixed at the first export, so all versions of a run keep the same name.

### Removed screenshots and older reports

When you remove a screenshot and export again, the original image is taken out of the export folder, so it is not shared by mistake.

But older report versions in the same folder may still show that screenshot. Testmate then asks, for example: "2 older reports here still show a screenshot you removed. Move them to the Trash?"

- **Move to Trash** moves those older reports to the Trash (Recycle Bin on Windows). You can still restore them from there.
- **Keep** leaves them where they are.

On a drive with no Trash (some network drives), it asks "This drive has no Trash. Delete the 2 older reports for good?" with **Delete** and **Keep**.

### Delete a run

On Home, click the trash icon on a Recent runs row. Testmate shows **Delete this run?** with the name, date and counts. For an exported run it names the report folder that goes too, for example "It moves to the Trash together with its report folder (2 report files): …/2026-12-17/TC-010. You can restore both from the Trash." On Windows it says Recycle Bin. Click **Move to Trash** or **Cancel**.

![Delete this run?: the run name, date and counts, the report folder that moves with it, and Cancel and Move to Trash](guide/images/delete-run.png)

Once you click **Move to Trash**, the button says "Moving to Trash…" and the delete can't be cancelled. If it fails, the reason stays in the dialog, for example "Could not move the run to the Trash: … Nothing was deleted. … Close any app that uses the folder, then try again." If the run moved but its report folder could not, the run leaves the list and the dialog says where the reports still are.

Some runs can't be deleted yet:

- the run that is open now ("Finish or close this run first.");
- a run that is uploading or exporting (its trash icon is greyed out);
- a run waiting in the **Not uploaded** queue ("Cancel the upload first…"): click **Remove from queue** on its row first.

After a delete, the keyboard focus moves to the next row's trash icon. Deleting a run never changes anything already uploaded to Jira.

---

## 8. Verify a run

Verify checks that a run's files have not changed since export. It is useful before you hand evidence to an auditor or a client, or when a report has been copied around.

Each export writes `manifest.json`, a list of every file with a fingerprint. A fingerprint (a SHA-256 hash) is a long code calculated from the file's contents. If even one pixel or letter changes, the fingerprint changes.

### In the app

- On Home, click **Verify files** on a Recent runs row, or
- Click **Verify a run folder…** under Recent runs and choose the run's folder (the folder that holds `manifest.json`).

![Verify a run folder: "Files: 1 changed" naming one image, "Jira record: manifest.json matches the upload record for v2 on QA-1423", the export details and manifest fingerprint, then the file list (sample data)](guide/images/verify.png)

![Short clip: Verify files on a Recent runs row finds one changed image, Check against Jira shows the Jira record line, Copy result, then Verify a run folder… shows all files unchanged](guide/videos/F15-verify-app.gif)

Verify in the app: a changed file is listed first, and Check against Jira compares the run with its upload record. [Watch the full video (MP4)](guide/videos/F15-verify-app.mp4)

The result has two labelled lines, so you always know what each one is about:

- **Files:** for example "Files: All 14 files are unchanged since export.", or "Files: 1 changed:" followed by the file name.
- **Jira record:** appears after you click **Check against Jira** (see below).

Under them you see the report version, when and by which Testmate version the run was exported (in UTC), and the fingerprint of `manifest.json` itself. Problems are listed first. While Verify reads a large folder, the **Close** button reads **Cancel**: click it (or press Esc) to stop.

| Result | Meaning |
| --- | --- |
| Unchanged | The file matches its fingerprint. |
| Changed | The file is different from when it was exported. |
| Missing | A listed file is not there. |
| Can't read | The file is there, but Testmate could not open it (for example, no permission). |
| Extra file | A file is in the folder but not in the list. Hidden files (names that start with a dot) count too. |
| Not a regular file | A pipe, device or other special entry. Testmate never opens it. |
| Name clash | Two names that look the same to the computer (they differ only in how an accented letter is stored). Both are shown. |
| Removed (as recorded) | A screenshot you removed in Review, correctly absent. |
| Removed but still here | A removed screenshot is back in the folder. |
| Not checked: points outside the folder | The list points outside the run folder, or the file is a shortcut (link), so Testmate refused to read it. |

Testmate ignores only the small system files that macOS and Windows add to any folder (`.DS_Store`, `Thumbs.db`, `desktop.ini` and `._` files), and only when their size and format are what those files really look like. Anything else with those names is an Extra file.

**Odd file names.** If a file name holds hidden characters (a line break, a control code, or a mark that reverses the text direction), Testmate shows them as codes such as `\u{202e}` and adds the label "Hidden characters in name". This stops a planted file name from faking a line of the result. For example, a file shown as `evil\u{202e}gnp.exe` is not the picture `evilexe.png` it pretends to be.

Verify only reads. It never repairs or changes a file.

**When Verify can't start**, it says why, names the folder and offers **Choose another folder…**:

| Message | What to do |
| --- | --- |
| No manifest.json in *folder*. This isn't an exported run folder. | Choose the folder that holds `manifest.json` (the run's folder, not its parent). |
| No folder at *folder*. | The folder was moved or deleted. |
| Can't open *folder*: permission denied. | Ask for read access, or copy the folder somewhere you can read. |
| This export didn't finish. Export the run again. | The export was interrupted. Export again from Review or Done. |
| manifest.json is damaged or not from Testmate. | The file list can't be read. Use another copy of the run. |
| This run was exported by a newer Testmate (manifest version *N*). Update Testmate to verify it. | Install the latest Testmate. |
| manifest.json lists no files, so there is nothing to verify. | The file list is empty, so there is nothing to compare. Treat the folder as not verified. |

**Copy result.** Click **Copy result** to copy a short text you can paste into an audit note or a ticket. It holds the folder, the time of the check (UTC) and the Testmate version, the run ID, the report version and the manifest version, when the run was exported and by which Testmate version, the fingerprint of `manifest.json`, the counts per result, and the verdict as its last line. If you checked against Jira, the Jira line is added at the end. The command line prints the same text.

**Check against Jira.** If the run has a Jira issue and Jira is set up, a **Check against Jira** button appears. It compares the fingerprint of your `manifest.json` with the one in Testmate's upload comment on the issue. It sends nothing to Jira, and it works on any computer that has the folder and can see the issue (an auditor's too). The issue comes from this computer's own upload record, or from the folder's `session.jsonl`, but only when that file is itself unchanged. An edited `session.jsonl` can't send the check to another issue.

| Jira record says | Meaning |
| --- | --- |
| manifest.json matches the upload record for v2 on QA-1423 (posted … by …) | The file list is exactly the one uploaded. Together with "Files: All … unchanged", the files are the uploaded ones. |
| manifest.json differs from the upload record for v2 on QA-1423: the file list was changed after upload | Someone changed `manifest.json` after upload. The **Files** line turns red too, because the file list can't vouch for the files. |
| Matches an earlier version (v1), not the latest (v2) | This is a real but older export. A newer report was uploaded later. |
| No matching upload for this report version (v3) on QA-1423. Jira has records for v1, v2. | The folder claims a report version that was never uploaded. Treat it as changed. |
| The upload record … was edited after it was posted, so it can't be trusted | The Jira comment was changed after Testmate posted it. |
| No Testmate upload record for this run on QA-1423 | The run was never uploaded to that issue (or the comment was deleted). |
| No Jira issue is recorded for this run, so there is nothing to compare. | Nothing to check against. |

Testmate trusts only comments that look like its own upload comment (with the run marker and the fingerprint), only the earliest one for each report version, and only those written by the same Jira account as the run's first upload (or the account this computer uploaded with). Comments by other people, later copies and edited comments are ignored or flagged.

### What Verify can and cannot prove

- **It can show** that a file was changed, deleted or added after export, for example by accident or by an editing tool.
- **It cannot show** a deliberate change made to both a file and `manifest.json`. The app says so: "This compares files with the run's file list. Edits to both can't be caught here. Check against Jira can." The Jira comment is stored outside your computer, so Check against Jira catches that case.
- **Check against Jira trusts the Jira issue.** Anyone who can post comments on the issue as the same Jira account that uploaded the run (for example someone with that account's API token), or a Jira admin who can change comment history, could still plant a matching record. Jira does not sign comments. For high-stakes evidence, also keep the "Copy result" text or the fingerprint somewhere only you control.
- **It checks content only.** File dates, extended attributes (macOS) or alternate data streams (Windows), empty folders and hard links are not checked. A file whose date changed but whose content did not is "Unchanged".
- Verify proves the files are the ones Testmate exported. It does not prove that the test itself was done correctly.

### From the command line

QA leads and auditors can run Verify without opening the app. Nothing appears on screen, and no network is used.

The program is inside the app:

- Mac: `/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence`
- Windows: use `testmate-verify.cmd` in the folder where Testmate is installed. It runs the app and passes on its exit code.

Mac (in Terminal):

```sh
"/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence" verify "/path/to/run folder"
```

Windows (in Command Prompt or PowerShell):

```bat
"<Testmate install folder>\testmate-verify.cmd" "C:\path\to\run folder"
```

![Short clip: Terminal running verify on a run folder: all unchanged (exit 0), one image edited (exit 1), a planted file name that tries to fake the verdict shown escaped (exit 1), a wrong folder (exit 2)](guide/videos/F15-verify-cli.gif)

Verify from the command line, with the exit code after each check. The result block ends with the real verdict even when a file name tries to fake one. [Watch the full video (MP4)](guide/videos/F15-verify-cli.mp4)

It prints one line per file (problems first), a line of dashes, then the same result text as **Copy result**, with the verdict as the last line. File names are printed with hidden characters as codes (see "Odd file names" above), so a file name can't add a line or fake the verdict. For example:

```text
Changed                images/step-7f1912c4_2.png
Unchanged              session.jsonl
Removed (as recorded)  images/step-7f1912c4_1.png
----------------------------------------
Testmate QA Evidence: Verify result
Folder: /Users/ana/Testmate QA Evidence Results/2026-12-18/TC-014
Checked: 2026-12-19 10:02:11 UTC by Testmate 0.1.0
Run: d5f971a1-8b52-4c81-a10f-2c501b9e10bf · report version 2 · manifest version 1
Exported: 2026-12-18 09:11:08 UTC by Testmate 0.1.0
manifest.json SHA-256: 674a8ff63b777cd8e9ed59a1a9542c66f7dc2a10d31124f80a727655b9db5aeb
Files: 1 changed · 5 unchanged · 1 removed as recorded
Result: 1 changed: images/step-7f1912c4_2.png
```

To compare with Jira by eye, find the `manifest.json SHA-256:` line in Testmate's upload comment on the issue: it must be the same code. The command line never uses the network.

Errors go to the error output and name the folder, for example "No folder at /path/to/run." (see the table under "When Verify can't start"). The exit code tells a script the result:

| Exit code | Meaning |
| --- | --- |
| 0 | All files unchanged |
| 1 | Something changed, an extra file (hidden files too), a removed file is back, a name clash, a special file such as a pipe, or a path or link that points outside the folder |
| 2 | A file is missing or can't be read, `manifest.json` is missing, damaged, from a newer Testmate or lists no files, or the export did not finish |
| 3 | The command was typed wrongly |

If both 1 and 2 apply, the code is 2.

Other commands use the same program. On Windows, `testmate-verify.cmd` adds `verify` to what you type, except for `--help`, `-h`, `help`, `/?`, `--version` and `-V`, which it passes on. For any other command, call the app itself and let Command Prompt wait for it, for example `start "" /wait "<Testmate install folder>\Testmate QA Evidence.exe" config check team.yml`.

| Command | What it does |
| --- | --- |
| `--help`, `-h` or `help` (and `/?` on Windows) | Prints a short usage text on the standard output and exits with 0. |
| `--version` (or `-V`) | Prints "Testmate QA Evidence" and the version, and exits with 0. |
| `verify <folder>` (or `--verify <folder>`) | Checks a run folder (above). `verify --help` prints how to use it and exits with 0. |
| `config check <file>` | Checks a team settings file without opening the app (section 12). Exits with 0 when there are no problems, 1 when it found any, 3 when typed wrongly. |
| `--config <file>` or `--config=<file>` | Opens the app with a team settings file (section 12). Use it once. If the file is missing or can't be used, the reason is printed on the error output and shown on Home. |
| `--selftest` | Runs a built-in check with no window and prints the result as JSON. Exit 0 means it passed. |
| `--mcp` | Used by AI apps, not by you. Starts the AI-app connection on standard input and output, with no window (section 11). It works only while Testmate is open with **Let AI apps use Testmate** on. |
| Anything else | Prints what is wrong and the usage text on the error output, and exits with 3. No window opens. |

"Anything else" covers an unknown option such as `-v` or `--verbose`, an empty argument (for example an unset `"$FOLDER"`), a mistyped command such as `verfy`, a file name (Testmate can't open a file from the command line: open the app and choose **Open test cases**), and extra words after a command, such as `--version --json`. Every argument is checked, not only the first. Help, version and errors never open a window, so a script never waits for one.

The usage text names the program by its short name, and ends with one `Full path:` line that you can paste into Terminal as it is:

```text
Testmate QA Evidence 0.1.0

Usage:
  "Testmate QA Evidence"                       Open the app
  "Testmate QA Evidence" --config <file>       Open the app with team settings
  "Testmate QA Evidence" verify <folder>       Check an exported run folder
  "Testmate QA Evidence" config check <file>   Check a team settings file
  "Testmate QA Evidence" --selftest            Self test (prints JSON)
  "Testmate QA Evidence" --mcp                 MCP server for AI apps (stdio)
  "Testmate QA Evidence" --help | --version

verify exit codes: 0 unchanged, 1 changed, 2 missing or unfinished, 3 usage.
config check exit codes: 0 no problems, 1 problems found, 3 usage.

Full path: '/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence'
```

On Windows the Verify row shows `testmate-verify <folder>`, and a second line gives the full path of `testmate-verify.cmd`. There is no `testmate` command on your PATH yet.

![Short clip: Terminal running --version, --help, -v (exit 3), a typo (exit 3), verify --help (exit 0), verify on a folder with a non-Latin name (exit 0), and config check on a team file with two problems (exit 1)](guide/videos/F22-cli.gif)

Help, version, mistakes and `config check`, each with its exit code. [Watch the full video (MP4)](guide/videos/F22-cli.mp4)

---

## 9. Jira

Jira is optional. With it, you can:

- **Upload** a finished run to its Jira issue: the report as attachments and one comment.
- **Log a bug** in Jira from a failed step, or **link** an existing bug to it.

Testmate works with Jira Cloud (sites ending in `atlassian.net`). Jira Data Center is not supported yet. No Jira admin install or Marketplace app is needed: each tester connects with their own account.

### Connect

1. In Jira, create an API token. In your Atlassian account, go to **Security → API tokens** (<https://id.atlassian.com/manage-profile/security/api-tokens>) and create a token. Copy it and note its expiry date.
2. In Testmate, open **⚙ Settings → Jira**.
3. Tick **Use Jira**.
4. **Site URL**: your Jira address, for example `https://your-team.atlassian.net`. Only `https://` addresses with no extra path are accepted.
5. **Email**: the email you sign in to Jira with.
6. **Token type**: **Classic token** for most people. A **Scoped token** needs the scopes read:jira-user, read:jira-work and write:jira-work.
7. Paste the token in **API token** and click **Connect**. "Connect checks the token with Jira, then keeps it in the system keychain. It is never shown again." When it works, you see "Token saved".
8. Optional: enter the **Token expiry date (optional)**. "You get a warning 14 days before."

![Settings, Jira tab: Use Jira, Site URL, Email, Token type, API token with Connect, Token expiry date, Bug project, Link type for bugs, Attach options, Check issue with Test connection, and Remove Jira credentials](guide/images/settings-jira.png)

If Jira cannot be reached when you click Connect, you see "Can't reach Jira right now." with **Save anyway**. If you leave Settings with a pasted token you did not connect, Testmate asks "Your new token isn't saved." with **Save without testing** and **Discard**.

**Test connection** checks the saved token. Type an issue key in **Check issue (optional)** to also check that you may attach files and comment on that issue.

**Remove Jira credentials** deletes the token from the keychain and clears the email. Jira upload turns off.

If you change the email or site, your old token is not deleted silently. Settings says "A saved token for … isn't used any more." with **Remove it**.

### Upload a run

1. Finish and review the run.
2. Click **Upload to Jira** on the Done screen, or in Review. In Review, if the run is not exported yet or changed since, the button reads **Export and upload**: Testmate exports a new version first.
3. If the run has no Jira key, Testmate asks **Which Jira issue?** Type the key, for example `QA-1423`, and click **Continue**. You can also paste the issue's link (`…/browse/QA-1423`): Testmate takes the key from it.
4. Testmate checks that the issue exists and that you may attach files and comment there. Nothing is sent yet.
5. The privacy check opens (below). Tick **I checked for personal data** and click **Upload**.
6. A progress window shows each file it attaches ("Uploading file 1 of 2…"). If Jira is busy, it says "Jira is busy. Trying again in 20 s." When it is done, you see "Uploaded to QA-1423", for example "✓ 2 files and one comment are on QA-1423.", with **Open in Jira** and **Copy link**. Only the files Jira really got are marked "✓ Sent". The result also lists what you left out ("Left out: Fig 1.1.") and, when the files were too large together, which report was sent instead.

To stop an upload, click **Cancel**. Testmate asks "Stop the upload? Files already sent stay on the issue." with **Keep uploading** and **Stop**. Stop ends the file being sent at once ("Stopping…"), then says exactly what reached the issue:

- "Upload stopped. Nothing was sent." Nothing waits on Home.
- "Upload stopped. 1 of 2 files is on QA-1423; no comment was added. Retry now sends the rest." The run stays on Home as **Not uploaded · stopped**. It is never sent by itself: click **Retry now** when you are ready.

If the app closes during an upload, the run is on Home as **Not uploaded · stopped** at the next start.

![Short clip: Settings → Jira, Use Jira, site, email, Classic token, paste the token and Connect ("Token saved"), then on the Done screen Upload to Jira, the privacy check, the progress window and "Uploaded to QA-1423"](guide/videos/F18-connect-upload.gif)

Connect Jira once in Settings, then upload a finished run from the Done screen. [Watch the full video (MP4)](guide/videos/F18-connect-upload.mp4)

### The privacy check

Before anything leaves your computer, Testmate shows **Check before upload**: "Uploading to QA-1423 on your-team.atlassian.net. Untick anything that shows personal data."

![Check before upload "Uploading to QA-1423 on demo.atlassian.net": two screenshots and two report files, each with an Include tick, "Sending 4 of 4", and the box "I checked for personal data". Upload is disabled until it is ticked](guide/images/privacy-check.png)

- Every screenshot and every file has an **Include** box, ticked by default. Untick anything that shows customer data, passwords or other private information.
- The summary shows what will be sent, for example "Sending 4 of 4 · 429 KB", and the size limit of the Jira site.
- **Upload** stays disabled until you tick **I checked for personal data**.
- You must keep at least one report file: "Keep the Word or PDF report."

If you leave out a screenshot, Testmate makes a new report version without it. A placeholder "Removed before upload" shows where the image was.

- **API calls and console excerpts in the report** are rows too, even when **API and console files** is off in Settings → Jira. Such a row reads "in the report" (no file is attached, so it adds nothing to the size); with the option on it reads "… · in the report and as a file". If you untick one, the copy of the report that is sent shows "Left out by the tester" in its place. Your own files and earlier report versions stay as they are.
- **Items you left out stay left out.** When you retry or upload the same run again, they come back unticked, even after a restart. Tick them again only if you want to send them.
- The images zip size and the total go down as you leave out screenshots.
- Testmate never sends a file you unticked, even when it falls back to a smaller report because the files are too large.

The privacy check runs before every upload, every **Retry now** and every bug you log. The automatic retry in the background sends exactly what you ticked, nothing more.

![Short clip: Check before upload; untick a screenshot and the console file, the last report file can't be unticked, tick I checked for personal data, then Upload](guide/videos/F17-privacy-check.gif)

Untick what must not leave your computer, tick **I checked for personal data**, then click **Upload**. [Watch the full video (MP4)](guide/videos/F17-privacy-check.mp4)

### What gets sent to Jira

On upload, Testmate attaches:

- The report, in the formats you export (Word, PDF or both).
- Optionally, **Images as a zip** and **API and console files, when present** (choose under **Attach** in Settings → Jira).

It adds one comment with: the overall result, counts per status, the Fail severities when chosen (for example "Fail severity: Major 2"), for a retest which earlier run it retests ("Retest of the run of 18 Dec 2026, 14:05 (Failed) · run ID …"), tester, date, environment (operating system, app version), the build under test, base URL and browser when known, file names, the fingerprint of `manifest.json`, and a run marker such as `testmate-run:<id> v1`. The marker lets Testmate find its own comment, so a retry never adds a second comment or a duplicate attachment.

Uploading again adds the new report version and a new comment. Older attachments are never deleted, to keep the audit trail.

### The Not uploaded queue

If an upload cannot finish, the run is not lost. It waits under **Recent runs** on Home with a "Not uploaded" label and the reason.

| Label | Meaning | What you can do |
| --- | --- | --- |
| Not uploaded | No network, or Jira had a problem. Testmate tries again by itself when you are back online. | **Retry now**, **Remove** |
| Not uploaded · check again | The run changed since you checked it. | **Retry now** (opens the privacy check again) |
| Not uploaded · needs action | Something must change first: no permission, issue not found, file too large, attachments off. | **Retry now**, **Change issue key**, **Remove** |
| Not uploaded · reconnect | Your token was refused or expired. | **Reconnect** (opens Settings → Jira), **Retry now** |
| Not uploaded · stopped | You stopped the upload after some files went, or the app closed during it. Never sent by itself. | **Retry now** (sends the rest), **Remove** |
| Not uploaded · other Jira site | You checked it for another Jira site or account than the one in Settings now: "Was for old-team.atlassian.net … Jira is now set to your-team.atlassian.net …". Nothing is sent. | **Send to your-team.atlassian.net** (opens the privacy check again for the new site), **Remove** |

After a successful **Connect** in Settings, runs waiting with "reconnect" go back to the queue and are sent by themselves. When the automatic retry sends a run, Home updates and shows "Uploaded Reset the password to QA-1399".

Each queued run and bug remembers the Jira site and account it was checked for, and is only ever sent there. The automatic retry sends exactly the files you approved. **Retry now** always shows the privacy check again. **Remove** takes the run out of the queue; the run and its report stay on your computer.

![Recent runs on Home: "Reset the password" with Not uploaded · stopped to QA-1399, the reason "Upload stopped. 1 of 2 files is on QA-1399; no comment was added. Retry now sends the rest.", Retry now and Remove from queue, and below it "Bug for step 2 queued (not created)" with Retry now and Remove from queue](guide/images/jira-queue-home.png)

The queue survives a restart.

![Short clip: an upload with no network ends as "Not uploaded"; Home shows the run with the Not uploaded label and the reason; when the network is back, Retry now opens the privacy check and the upload finishes](guide/videos/F18-offline-queue-retry.gif)

No network: the run waits on Home as **Not uploaded**; **Retry now** sends it when you are back online. [Watch the full video (MP4)](guide/videos/F18-offline-queue-retry.mp4)

### Jira error messages

| Code | Message | What to do |
| --- | --- | --- |
| 401 | "Jira did not accept your token." | Check the email and site, or create a new token, then **Connect** again. |
| 403 | "You can't attach files or comment on QA-1423." | Ask your Jira admin for permission, or use **Change issue key**. |
| 404 | "Issue QA-1423 not found, or you can't see it." | Check the key, or use **Change issue key**. |
| 400, 409, 422 | "Jira refused the request (400): … Sending it again unchanged won't help." | Read Jira's reason, fix it (often a field or the issue key), then **Retry now**. It is not retried by itself. |
| 500–599 | "Jira had a problem (503). It tries again by itself." | Nothing. Jira was reached; Testmate tries again. |
| 413 | "Too large for this Jira site." | Untick big files (such as the images zip) in the privacy check, or ask your Jira admin about the attachment size limit. If you left out the PDF, Testmate does not send it instead: "Testmate sends only what you kept…". Include the PDF or leave out some screenshots. |
| 429 | "Jira is busy. It tries again shortly." | Nothing. Testmate waits and tries again. |
| – | "Attachments are turned off on this Jira site." | Ask your Jira admin to turn on attachments. |

If your token has expired (based on the date you entered), upload is disabled with "Token expired: enter a new one in Settings → Jira."

### Log a bug from a failed step

On a step marked Fail or Blocked, click **Log bug in Jira**. It is in the Fail panel and on the step card in Review. It is never shown for Skipped steps.

![Log a bug for step 1: Summary "TC-014 step 1: The cart stays empty.", What else should the developer know, Priority, What will be sent (project, type, linked issue), the step's screenshot with Include, Description that will be sent, and the box "I checked these for personal data" before Create bug](guide/images/log-bug.png)

1. Check the **Summary**. Testmate fills it in from the first line of your actual result, for example "TC-014 step 1: The cart stays empty." With no actual result it uses the step: "TC-014 step 1 failed: Search for wireless headphones". The limit is 255 characters as Jira counts them (an emoji counts as 2).
2. Add anything else in **What else should the developer know? (optional)**.
3. Fill in any fields your Jira project requires. If the step has a severity, **Priority** is filled in from it by name: Critical → Highest (or Critical), Major → High, Minor → Low, Trivial → Lowest. The line under Priority says where it came from, for example "Priority High comes from severity Major." If your Jira has no priority with a matching name, Priority stays at Jira's default and the line says so. You can always change it. The description also says "Severity: Major".
4. Under **What will be sent**, check the line that names the project, the issue type and the linked issue.
5. Check the screenshots. **Images of this step** are included by default. Images from **Other steps** are left out unless you tick them.
6. Open **Description that will be sent** to read the exact text. Untick **Include test data in the description** to take the steps' test data out; the preview follows.
7. Tick **I checked these for personal data** and click **Create bug**.

You see what happened, for example "Bug QA-124 created and linked to QA-1423.", with **Open QA-124 in Jira**. In a Quick run with no Jira issue: "Bug QA-124 created. This run has no Jira issue, so it is not linked." The bug is listed on the step in the bar, in Review and in the report.

If the bug was created but its files or link did not go through, you see "Bug QA-124 was created, but its files or link were not sent: …". Home lists "Bug QA-124: files or link not sent yet" with **Finish sending**, which sends only those; it never creates a second bug.

**Cancel** never moves on to the next step. Only a created or linked bug follows "Move to the next step after Pass or Fail" (Blocked always stays).

![Short clip: Fail on step 2 with an actual result, Log bug in Jira, add a note and a priority, open Description that will be sent, tick I checked these for personal data, Create bug, then the bar shows Bug QA-210 on step 2](guide/videos/F19-log-bug.gif)

Logging a bug from the Fail panel, from the actual result to "created and linked". [Watch the full video (MP4)](guide/videos/F19-log-bug.mp4)

The bug description holds the steps up to the failure with their test data, expected and actual results, the environment, when the failure was first seen, "Reproduced k of n attempts", and correlation IDs from the API calls you include. Untick an API call and its IDs are not in the description. If the test data holds real personal data, you can take the test data out of the description.

Where bugs go: the **Bug project (optional)** in Settings → Jira. If it is empty, Testmate uses the project of the tested issue.

Things you may see:

- "This step already has QA-124. Log another?" with **Log another** and **Cancel**.
- "No connection. The bug is saved and will be created when you're back online." The bar shows "Bug queued (not created)", and Home lists "Bug for step 2 queued (not created)" with **Retry now** and **Remove from queue** (which asks first).
- "This bug is being sent in the background. Try again in a moment." The automatic retry is sending this bug right now.
- If the app closes while a bug is being created, Testmate checks Jira at the next start and finishes it; it never creates the bug twice.
- "Checking whether the last try already created this bug…" and "Jira shows no bug from the last try. Create it now?" with **Check again** and **Create bug**. This prevents duplicate bugs after a timeout.
- "To avoid duplicate bugs, Testmate needs the Labels field on the Bug screen in QA. Ask your Jira admin to add it." Testmate puts a unique label on each bug so it never creates the same bug twice.
- "QA needs Component, which Testmate can't fill. Create the bug in Jira, then use Link existing bug."
- "Issue linking is turned off on this Jira site."

### Link an existing bug

Click **Link existing bug**. Type a bug key, such as `QA-123`, or words from its summary, and click **Search**. Pick the bug from the list.

![Short clip: in Review, Link existing bug, search "cart count", Link QA-99, type the key qa-120 and press Enter, then Remove from this step](guide/videos/F19-link-bug.gif)

Linking existing bugs by search and by key, then removing one from the step. [Watch the full video (MP4)](guide/videos/F19-link-bug.mp4)

- If nothing matches: "No bugs match. Try other words or type the key (e.g. QA-123)."
- The same bug cannot be linked twice to one step: "QA-123 is already linked to this step."

To remove a bug from a step, use **Remove from this step**. "Removed from this step. The link in Jira stays."

If Jira is not set up, a failed step in Review shows "Log bugs straight to Jira: set up Jira in Settings." If Jira is on but no token is saved, the buttons are disabled with "Add your Jira token in Settings to log bugs."

---

## 10. Browser extension for API evidence

When you test a web app, a failure often comes from a call between the page and the server (an "API call"). The free Testmate browser extension records these calls in Chrome or Edge, so you can attach the failing call to a failed step.

This is optional. Screenshots and reports work without it.

### Install the extension

The extension comes with the app. You install it yourself: there is no store, no fee and no code to type.

1. In Testmate, open **⚙ Settings → API evidence** and click **Install browser extension**. Testmate copies the extension to a fixed folder:
   - Mac: `~/Testmate QA Evidence/Browser extension`
   - Windows: `%USERPROFILE%\Testmate QA Evidence\Browser extension`
2. Follow the three steps in the window that opens:
   1. Click **Open Chrome extensions** (or **Open Edge extensions**). Browsers do not let other apps open that page, so the button copies the address `chrome://extensions`. Paste it into a new browser tab.
   2. Turn on **Developer mode** (top right in Chrome, left side in Edge).
   3. Click **Load unpacked** and pick the folder. Use **Copy folder path** or **Open folder** to find it.
3. Optional: pin the extension with the puzzle-piece icon in the browser toolbar.

![Install the browser extension: the folder path and three numbered steps with Open Chrome extensions, Open Edge extensions, Open folder and Copy folder path, plus a note for IT](guide/images/install-extension.png)

The extension connects to Testmate by itself, using the browser's built-in "native messaging" link to apps on the same computer. **Settings → API evidence** lists each browser, for example **Google Chrome** with **Connected**, and buttons **Test** and **Disconnect**. **Test** sends a test call so you can see it arrive.

When Testmate updates the extension, Settings says "Extension updated — click Reload on chrome://extensions (or edge://extensions)." Open the extensions page and click the reload arrow on the Testmate card. This build ships extension version 0.1.2, which adds the masking fixes below and **Record this tab**, so if you installed the extension earlier you will see this message once.

### What happens during a run

While a run is active, the extension records the tab you are testing and any tab or pop-up opened from it. When the run starts, that is the tab in front in the browser window you used last. Chrome and Edge show a bar saying the browser is being debugged. This is expected. Closing that bar stops recording for the run.

**Record a different tab.** If the wrong tab is recorded, or you closed the debugging bar, go to the tab you are testing, click the extension's icon and click **Record this tab** (**Record this tab instead** while another tab is being recorded). Calls already recorded stay; new calls come from this tab. Browser pages such as `chrome://extensions` cannot be recorded.

**When recording stops.** The popup says why, for example "Recording stopped on \"Demo Store – Checkout\" at 14:40:12: Stop recording was clicked or the browser's debugging bar was closed." or "Could not record this tab: …". Testmate is told too: the Fail panel's **API calls** tab shows the same reason, for example "Recording stopped (14:40:12 IST): the browser's debugging bar was closed or Stop was pressed in the extension. Calls recorded before that are still listed." Click **Record this tab** to start again.

It records page requests and data calls (not images, fonts or style files), and console errors and warnings. It keeps the last 500 calls or 50 MB in memory and clears them when the run ends. Nothing is written to disk unless you attach it.

![Short clip: the extension popup beside a Demo Store page goes from Connected to Recording; Sign in, Add to cart, Pay, polls and a console error raise the call and console counts, then Stop recording](guide/videos/F11-extension-recording.gif)

The extension popup while a run records the tab under test. [Watch the full video (MP4)](guide/videos/F11-extension-recording.mp4)

### Masking: what is hidden

Masking happens inside the browser, before anything reaches Testmate. Masked values are replaced by `•••`. Testmate looks at field names (headers, form fields, URL parameters, JSON fields) and at the values themselves, anywhere in a call or a console message.

**Masked:**

- Passwords, tokens, secrets, API keys, cookies, session IDs, OTPs, PINs and CVVs.
- Inside web addresses, including after `#`: tokens such as `?token=…` or `#access_token=…`, OAuth codes, and the signature and credential of signed download links (for example Amazon S3 or Azure links).
- Login credentials: `Bearer …` tokens, JWTs, and the credential after `Authorization:` (the word `Bearer` or `Basic` stays, the credential becomes `•••`). User names and passwords inside a web address.
- Email addresses in any language and phone numbers. An Indian mobile written as 10 digits is masked when it has +91, 91 or 0 in front, or sits in a phone field.
- Card numbers, IBANs and bank account numbers.
- UPI IDs, Aadhaar numbers (also written as 12 digits without spaces) and PAN numbers, and other national ID numbers.
- Form fields sent as lists (`name: password, value: …`), fields in XML and HTML forms, and data hidden in base64-encoded analytics payloads.
- The title of the recorded tab, when it shows an email or similar.
- Postal addresses and postcodes, and dates of birth.

**Kept readable**, so you can still debug:

- IDs, order numbers and timestamps (a bare 10-digit number is not masked; long IDs keep every digit).
- Amounts and prices.
- IP addresses and other network addresses.
- Website names (the host part of a web address).

Masked values cannot be shown again. Bodies over 1 MB are cut after masking.

**Masking does not catch everything.** For example, a person's name in a response is not masked. Always preview a call before you attach it, and leave it out if it shows personal data.

### Attach calls to a failed step

1. Mark the step **Fail**.
2. In the Fail panel, open the **API calls** tab. The number shows how many calls are listed.

![The API calls tab: "Recording since 14:32:05 IST · Google Chrome · Demo Store – Cart", a search box, a list of calls with method, address, status and time, such as POST /api/cart/items 500, and "Console: 2 of 3 included"](guide/images/fail-panel-api-calls.png)

   The line at the top shows when recording started, the browser and the title of the tab under test.

3. The list starts with the calls that failed in the last 60 seconds, then the 5 most recent. Repeated calls are grouped, for example ×14.
4. To find another call, type in the search box: an address, a method, a status (`500` or `4xx`) or text from the body.
5. Click a call to preview it (masked). Click **Back to list** to return.
6. **Console** shows how many console entries go with the calls, for example "Console: 2 of 3 included (2 errors, 1 warning)". Errors are ticked for you, warnings are not. Click the line to see each entry and tick or untick it. Untick all of them to attach no console log.
7. Tick the calls you want, then click **Attach**. Under the tabs you see, for example, "To attach on Save: 2 API calls, 2 console entries" with **Remove**.
8. Save the step. The calls are attached only when the Fail is saved (or when you log a bug from the panel). If you press **Cancel**, nothing is attached. When you open a failed step again, it shows "Attached: 2 API calls"; those calls are ticked, marked **Attached** and cannot be added twice. Esc in a preview goes back to the list.

The calls and the console entries you chose are saved in the run's `files/` folder and listed in the report under the step.

![Short clip: in the Fail panel, open API calls, show the ×14 group, search 500, preview the masked POST /api/cart/items 500, tick it, open Console (2 of 3 included), Attach, then save the Fail](guide/videos/F11-fail-panel-api.gif)

Finding, previewing and attaching the failing API call. [Watch the full video (MP4)](guide/videos/F11-fail-panel-api.mp4)

If no browser is connected, the tab says why:

- No extension anywhere: "Install the browser extension to record API calls." with **How to install**.
- The extension is installed but not connected, for example "Google Chrome: The extension is not connected. Open the browser, or click Try again in the extension."
- Testmate could not read the calls: "Could not read the API calls: …" with the reason.

There is nothing to attach then, so the Attach row is hidden.

---

## 11. Use Testmate with an AI app

An AI app on your computer, such as Claude Desktop, Claude Code, VS Code with Copilot, Cursor, Codex or Gemini CLI, can work with Testmate while you test. It can list your test cases and runs, start a run, take screenshots during a run you allowed, and mark steps. You stay in charge: you allow each app, you allow each run it starts or controls, and you check its results before they count as confirmed.

This is optional and **off by default**. Testmate works the same without it.

Testmate uses the Model Context Protocol (MCP), the open standard most AI apps use to connect to tools. You don't need to know anything about it: Testmate gives you the setup text to copy.

![Settings → AI apps with Let AI apps use Testmate on, the three points and the warning, one allowed app connected now, and the Connect an AI app list](guide/images/settings-ai-apps.png)

### What an AI app can do, and what it can't

| An AI app can | An AI app can't |
| --- | --- |
| Read your test cases, your runs and their steps, results and notes | Delete anything: runs, steps or screenshots |
| Start a run, after you allow it | Upload to Jira or create a bug by itself. It can only open Testmate's privacy check, and nothing is sent until you confirm there. |
| Take screenshots and mark steps in a run you allowed | Take a screenshot outside a run you allowed |
| Add a step, and add a test case to the **Agent cases** file | See the screenshots it takes, API call bodies, report files or file paths |
| Finish and export a run when every result is confirmed | Confirm or reject results, or use **Export anyway**. Only you can, in Testmate. |
| Ask Testmate's status ("What is Testmate's status?") | Change your settings, your hotkeys, or whether AI apps are allowed |

Testmate must be open. An AI app can't start Testmate; if it is closed, the AI app is told "Open Testmate and turn on Settings → AI apps."

### Turn it on

1. Open **⚙ Settings → AI apps**.
2. Read the three points under **Let AI apps use Testmate**: what AI apps can do, what they receive, and what they never get. They are quoted in full in [What is shared](#what-is-shared).
3. Read the warning under it, then turn on **Let AI apps use Testmate**.
4. Optional but recommended: set a **Pause AI apps** key. There is no default key. Click **Change** next to **Pause AI apps key** (it opens the Hotkeys list in **Settings → Capture**). The same rules as every other hotkey apply: one key, one action (see [The hotkey rule](#the-hotkey-rule)).

Turn it on only while you use it. When you turn it off, every AI app is disconnected at once: "AI apps are off. Connected apps were disconnected."

This is a personal setting. A team `testmate.yml` or a `--config` file can't turn it on, and can't change the list of allowed apps, the pause, or the **Pause AI apps** key.

If Testmate can't open the connection, Settings shows "Couldn't open the connection for AI apps: {reason}. Turn it off and on again." The reason is one of: another copy of Testmate is using it; Testmate can't write to its data folder; an unexpected system error.

### Connect your AI app

Under **Connect an AI app**, each AI app has its own row and button. Testmate puts the real path to Testmate on your computer into the setup text, with `--mcp` after it. Paste it where the row says, then restart the AI app. The table shows the Mac file names; on Windows the rows say `%USERPROFILE%\.cursor\mcp.json` and so on, the same files in your user folder.

| AI app | Button | Where it goes |
| --- | --- | --- |
| Claude Desktop | **Save .mcpb file…** or **Copy JSON** | Open the saved `.mcpb` file to add Testmate. Or paste the JSON into `claude_desktop_config.json` (in Claude Desktop: Settings → Developer → Edit Config). |
| Claude Code | **Copy command** | Run it once in a terminal. It adds Testmate for your user, in every project. |
| VS Code (Copilot agent mode) | **Add to VS Code** or **Copy JSON** | **Add to VS Code** asks VS Code to install it: check what VS Code shows, then choose **Install**. Or paste the JSON into `~/.copilot/mcp-config.json` (VS Code's **Copilot Global** file), then start a new chat. |
| Cursor | **Add to Cursor** or **Copy JSON** | **Add to Cursor** asks Cursor to install it: check what Cursor shows, then choose **Install**. Or paste the JSON into `~/.cursor/mcp.json`. |
| Codex | **Copy TOML** | `~/.codex/config.toml` |
| Gemini CLI | **Copy JSON** | `~/.gemini/settings.json` |
| ChatGPT | none | "ChatGPT can't connect to apps on your computer yet." |

After **Copy**, Testmate tells you the next step and how to check it, for example "Copied. Paste it into ~/.cursor/mcp.json. Cursor loads it; if Testmate doesn't show, restart Cursor. Ask it: “What is Testmate's status?”" (Claude Code: "Copied. Run it in a terminal, then start a new Claude Code session. …"; VS Code: "… then start a new chat (or restart VS Code). …"). If the copy fails, it says "Couldn't copy. The setup is selected below: press ⌘C / Ctrl+C." and shows the text in a box, already selected.

After **Add to VS Code** or **Add to Cursor**, Testmate says "VS Code is opening. Check what it shows, then choose Install." The AI app shows its own install screen; Testmate's new-app prompt still comes the first time the app uses Testmate. If the app doesn't open, Testmate says "Couldn't open Cursor: it may not be installed. Use Copy JSON." The link carries the same setup as **Copy JSON**: the path to Testmate and `--mcp`, nothing else.

What the setup looks like on a Mac (Testmate fills in your real path; on Windows it is the path where Testmate is installed):

Claude Code:

```sh
claude mcp add --scope user testmate -- "/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence" --mcp
```

VS Code (`~/.copilot/mcp-config.json`):

```json
{
  "mcpServers": {
    "testmate": {
      "type": "stdio",
      "command": "/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence",
      "args": ["--mcp"],
      "tools": ["*"]
    }
  }
}
```

Claude Desktop (JSON), Cursor and Gemini CLI:

```json
{
  "mcpServers": {
    "testmate": {
      "command": "/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence",
      "args": ["--mcp"]
    }
  }
}
```

If the file already has other entries, add only the `"testmate": { … }` part inside the existing `mcpServers` (or `servers`) block. In VS Code, `"tools": ["*"]` offers all of Testmate's tools; VS Code still asks before it runs one.

Codex:

```toml
[mcp_servers.testmate]
command = "/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence"
args = ["--mcp"]
```

Good to know:

- **Use your user settings, not a project's file.** "This contains the path to Testmate on this computer. Don't commit it to a shared project." The setup never contains a password, key or token.
- **Mac: run Testmate from Applications.** If Testmate runs from Downloads or a disk image, every button is off: "Copy is off: Testmate is running from Downloads or a disk image. Move it to Applications, then open it again."
- **The `.mcpb` file** starts Testmate from where it is installed now: **Applications** or your own **Applications** folder (`~/Applications`) on a Mac, the install folder on Windows. Save it again if you move Testmate. If Testmate can't tell where it runs from, the button says "Testmate can't make this file on this computer. Use Copy JSON." The file contains no program, only the setup. The files published with each release (with SHA-256 checksums) are for the usual install folders. Known limit: the file is checked with the published MCPB validator (version 2.1.2); if your Claude Desktop won't open it, use **Copy JSON**.
- **After an update**, open Testmate once yourself before your AI app uses it. Testmate builds are not signed yet (see [Why you see a security warning](#why-you-see-a-security-warning)), so the system may hold a new version until you open it. On Windows 11 with Smart App Control on, unsigned apps are blocked, including Testmate itself.
- **Check that it works.** Ask your AI app: "What is Testmate's status?" Settings shows "Last connection: “{app}”, {time}." or "No AI app has connected yet."
- **ChatGPT** is not supported in this version. If set up anyway through OpenAI's tunnel, every tool call and result goes through OpenAI's servers and your workspace.

### The permission prompts

Testmate asks you before an AI app does anything new. Every prompt shows "(name not verified)": the name is what the app says about itself, and Testmate can't check it.

| Prompt | When | Where |
| --- | --- | --- |
| "An AI app calling itself “{app}” wants to use Testmate" | The first time an app you haven't answered asks for anything | The main window. During a run, the bar shows a line with **Open**. |
| "“{app}” wants to start a run" | The app wants to start a run. The box shows the test case, file and number of steps. | The main window. An app can't start a run while one is open. |
| "“{app}” wants to control this run" (second line: "Name not verified.") | The app's first screenshot or change in a run you started | The capture bar |

![The capture bar asking: “Claude Code” wants to control this run, Name not verified, with Not now, Don't allow, Allow and 45 s left](guide/images/ai-control-prompt.png)

![The new-app prompt: An AI app calling itself “Claude Code” (name not verified) wants to use Testmate, ending It will ask you again before it starts or controls a run, with You have 45 seconds to answer, Not now, Don't allow and Allow](guide/images/ai-new-app-prompt.png)

The new-app prompt says what the app can do, that what it reads is sent to its AI provider, and that it will ask you again before it starts or controls a run.

Each prompt has three buttons:

- **Allow**: lets the app go ahead. No button is selected when the prompt opens, so a key you were typing in another app can't answer it. To allow, click **Allow**, or press Tab until **Allow** is selected and then press Enter or Space. Allow works only 1 second after the prompt appears (and after Testmate's window comes to the front); before that you see "Wait a second, then choose."
- **Don't allow**: refuses. Testmate remembers it for that app name until you change it in **Settings → AI apps**. After you choose **Don't allow** 3 times in 10 minutes, Testmate stops asking about new apps until you click **Ask about new apps again** in Settings. An app can report a different name, so this is a convenience, not a lock.
- **Not now**: decide later. **Esc** does the same. Nothing is remembered; the app can ask again after a minute.

In the main window, **More time** appears in the last 20 seconds when the AI app can wait longer. Each click adds 45 seconds. On the bar, press your **Focus bar** key first to answer with the keyboard ("Press the Focus bar key to answer with the keyboard.").

You have 45 seconds to answer ("You have 45 seconds to answer."; you hear "10 seconds left to answer." once). With no answer, the app is not allowed this time: "No answer, so “{app}” was not allowed this time. It can ask again in a minute." Testmate shows one prompt at a time, and waits while you have another question open in the bar or a screenshot is being taken.

If Testmate is behind other windows when a prompt opens, it doesn't take the focus. The Dock icon bounces (Mac) or the taskbar button flashes (Windows) once. Watch for it: Testmate sends no system notification.

With **Hide Testmate from screenshots and screen sharing** on, the prompts show on your screen but not in screen shares.

### While an AI app works

During a run, a line under the bar buttons shows what AI apps are doing:

| Line | Meaning |
| --- | --- |
| ● “{app}” connected | The app used Testmate in the last minute. |
| ● “{app}” and 2 more connected | More than one app is connected. |
| ● “{app}” is controlling this run | You allowed it to take screenshots and mark steps in this run. |
| ‖ AI apps paused **Resume** | You paused AI apps. |

While AI apps are allowed, the bar is one line taller during a run, so it doesn't jump when the line appears.

- **The bar stays on your step.** When an app marks another step, the line says, for example, "“Claude Code” set step 4 to Fail", and the bar stays where you are.
- **Screenshots by an AI app** are marked: a thin outline shows on the captured screen for 1 second (it is not in the screenshot), then "Saved Fig 2.1 · by “{app}”" with **Remove** for 8 seconds. With **Hide Testmate from screenshots and screen sharing** off, Testmate's windows are hidden for a moment during each of these screenshots.
- **Only one AI app controls a run.** Others can read it but not change it.
- **Your text is never overwritten.** While you have the Fail panel, a reason prompt or a saved draft open on a step, an AI app can't change that step. The panel shows "“{app}” tried to change this step while you were editing. Your text is kept."

![The capture bar with the line “Claude Code” is controlling this run and the Pause AI apps button](guide/images/ai-bar-controlling.png)

### Pause AI apps

**Pause AI apps** stops every AI app at once, for reads and changes. Use the **Pause AI apps** button on the bar, the **Pause** button on Home, or your **Pause AI apps** key. It works immediately, even in the middle of a screenshot.

- While paused, AI apps can't read or change anything; they are only told they are paused. Settings shows "AI apps are paused. They can't read or change anything until you resume."
- Pausing stays on after you restart Testmate.
- The key only pauses. Pressing it again says "AI apps are already paused. Resume from the bar or Settings."
- To resume, click **Resume** on the bar or on Home, or **Resume AI apps** in Settings: "AI apps resumed."

While **Let AI apps use Testmate** is on, Home shows a line under the header: "● AI apps on · “{app}” connected" (or "No AI app connected", or "“{app}” and 2 more connected") with **Pause**. While paused it says "‖ AI apps paused. They can't read or change anything until you resume." with **Resume**. The line is not shown when the setting is off.

![Home with the line ● AI apps on · “Claude Code” connected and the Pause button, above Open a test case file](guide/images/ai-home-status.png)

To stop an app for good, turn off **Let AI apps use Testmate**, or click **Remove** next to it under **Allowed apps**.

### Manage allowed apps

**Settings → AI apps → Allowed apps** lists every app that asked, with **First seen**, **Last used** and its state: **Allowed**, **Not allowed** or **● Connected now**. "Names are what each app says about itself. They don't prove which app it is."

- **Remove** means "ask me again next time". On a **● Connected now** row, Testmate first asks "Remove “{app}”? It stops controlling this run now." with **Cancel** selected. Other rows show **Undo** for 8 seconds.
- A **Not allowed** row has **Allow**.
- An app that doesn't report a name shows as "Unknown AI app".

### Check its work

Results set by an AI app don't count as confirmed until you confirm them in **Review**.

- The Review header shows, for example, "3 results set by AI apps need your check", with **Next to check** and **Confirm all…**. **Next to check** goes through the results one by one in step order, selects that step's **Confirm**, and starts again after the last ("Step 4: result 2 of 3 to check.").
- Each such step has the tag "◆ Set by AI app “{app}”, not confirmed", with **Confirm** and **Reject**.
  - **Confirm**: the tag becomes "Set by AI app “{app}”, confirmed in Testmate".
  - **Reject**: the step goes back to its status and note from before the app changed it, with **Undo** for 8 seconds.
  - If you change the status yourself, the result is yours.
  - If the app changes the step again after you confirmed it, it needs your check again.
- **Confirm all…** asks "Confirm these 3 results set by AI apps?" and lists every step first, with what you are confirming: "Step 3 · Fail · **no screenshot** · note: “Checkout total shows 0.00” · set by “{app}”". "no screenshot" shows only when the step has none, and "no note" when the app gave no text. **Cancel** is selected.
- Notes, steps and screenshots from an app are marked too: "Note from AI app “{app}”", "Added by AI app “{app}”", and a caption ending "captured by AI app “{app}”". Test cases an app writes go to the **Agent cases** file, marked "Written by AI app “{app}”".
- **AI app activity (n)** under the steps lists what AI apps did and what Testmate refused, newest first. The same refusal repeated within a minute is one row with a count, such as ×12. It stores the action, step and app name only, never the text the app sent.

![Review with 1 result set by AI apps needs your check, step 3 tagged Set by AI app “Claude Code”, not confirmed, with Next to check, Confirm and Reject, and AI app activity open](guide/images/ai-review.png)

An AI app can't finish or export a run while results are not confirmed or steps are Not run; it is told to let you decide. You can: Export shows "3 results from AI apps are not confirmed. The report will mark them "not confirmed"." with **Back to review** and **Export anyway**.

### Jira: the AI app asks, you send

An AI app can't upload to Jira or create a bug. It can only ask Testmate to open the same screen you open yourself:

- **Upload a run**: Testmate opens **Check before upload** for that run (or first asks for the issue key, if the run has none).
- **Log a bug for a failed or blocked step**: Testmate opens **Log a bug for step {n}**. During a run the window grows for it, and goes back to the bar when you close it.

A message says "“{app}” opened this check. Nothing is sent to Jira until you confirm." You check the files and text, tick the box that says you checked them for personal data, and send, or press **Cancel**. The app is only told that the check opened, and it never gets your Jira site, email or token. When it reads the run later, it sees the issue key of a bug you created, like any Jira issue key.

If you already have a Jira screen, a prompt or the Fail panel open, Testmate opens nothing and the app is told "Testmate is busy with this run. Try again in a moment." You are told too, for 8 seconds (on the bar, in the AI apps line): "“{app}” asked to open Log bug for step 4. Finish this first, then use Log bug in Jira." or "“{app}” asked to open the Jira check. Finish this first, then use Upload to Jira." A step that didn't fail gets "No failed step with that ID."

### In the report

When an AI app acted in a run, the Word and PDF report says so:

- **Cover**: for example "AI app actions: 5 results (4 confirmed in Testmate, 1 not confirmed), 3 screenshots." (1 result, 1 screenshot when there is one) and "AI apps: “Claude Code”. Names are as each app reported them."
- **Each step it set**: "Result set by AI app “Claude Code”; confirmed in Testmate." or "Result set by AI app “Claude Code”; **NOT** confirmed in Testmate."
- **Screenshots**: the caption and the alt text end with "captured by AI app “Claude Code”".
- **AI app actions**: a table at the end with Time, App, Action and Step.

A run with no AI app actions has none of this. These markers record what Testmate saw; they are not a signature, and they don't prove who clicked a button.

<!-- TODO(screenshot): report cover and one step from a QA-123 demo run with an AI app result. Not from the mock UI: render the PDF made by the P5 report code (export of a demo run with agent events), once that lands. -->

### What is shared

Settings shows this text under **Let AI apps use Testmate**:

- **Can:** list your test cases and runs, start a run, take screenshots during a run you allowed, mark steps.
- **Receive:** step text, results, notes, test case, run and file names, figure captions, Jira issue keys, masked API call summaries, timestamps, the Testmate version; your name and environment only if they ask. Their AI provider receives the same.
- **Never get:** screenshots, API call bodies, report files, file paths, your computer user name, your Jira site, email or token.

Anything Testmate gives an AI app goes to that app and to its AI provider, under that provider's terms. Nothing goes to Jira unless you check it and confirm in Testmate's privacy check.

**Safety.** Text from pages, APIs or Jira can steer an agent. Any AI-app tool can send what Testmate returns elsewhere. Turn on agents only with clients and tools you trust.

- App names in the list are what each app says about itself.
- Testmate marks text from your files, pages and Jira as "untrusted" for the AI app. This helps a careful app, but it does not stop a page from trying to steer it.
- The connection is only for your user on this computer. Other user accounts and other computers can't use it. A program running as you on this computer could use it, the same as you can, so turn AI apps on only while you use them.
- If your AI app can see or control your screen, it can read Testmate and press its buttons, including Allow and Confirm. **Hide Testmate from screenshots and screen sharing** keeps Testmate out of the AI app's screenshots, not out of its clicks.

### AI app messages

These are the messages an AI app gets from Testmate. It usually passes them on to you.

| Message | What to do |
| --- | --- |
| Open Testmate and turn on Settings → AI apps. | Open Testmate and turn on **Let AI apps use Testmate**. |
| The tester said no to “{app}”. They can allow it in Settings → AI apps. | You chose **Don't allow**. To change it, click **Allow** next to the app in **Settings → AI apps**. |
| No answer from the tester. Ask them to watch for the Testmate prompt, then try again. | The prompt timed out, or you chose **Not now**. Ask the app to try again in a minute and watch for the prompt. |
| Waiting for the tester to allow this app in Testmate. | Answer the prompt in Testmate. |
| Another request is waiting for the tester. Try again in a moment. | Answer the open prompt first. |
| Paused by the tester. Wait until they resume AI apps. | Click **Resume** on the bar or in Settings when you are ready. |
| No run is open. Start one with run_start, or ask the tester to start one. | Start a run, or let the app start one. |
| A run is already open. Finish it in Testmate first. | Finish or stop the open run. |
| This run is finished. AI apps can't change it. | Use **Continue testing** in Review if you want more steps. |
| Another AI app is controlling this run. | Only one app can control a run. Remove the other app, or use it instead. |
| The tester said no to controlling this run. | You refused control of this run. Start a new run to be asked again. |
| The tester is editing this step. Try again after they close it. | Close the Fail panel or reason prompt, or save the step. |
| Testmate is busy with this run. Try again in a moment. | Wait for the export, screenshot or prompt to finish, or close the Jira screen or panel you have open. |
| Run changed; read it again. | Nothing; the app reads the run again. |
| Too many requests. Try again in {s} s. | Nothing; the app waits. |
| This run has 300 screenshots from AI apps, the most allowed. | Start a new run for more screenshots. |
| Less than 1 GB free. AI apps can't take screenshots until space is freed. | Free up disk space. |
| {n} AI app results are not confirmed; the tester confirms in Testmate. (1: "1 AI app result is not confirmed …") | Confirm or reject them in **Review**, or use **Export anyway**. |
| {n} steps are Not run. The tester decides in Testmate. (1: "1 step is Not run …") | Mark them, or finish the run yourself. |
| No {kind} with that ID. List them again. | Nothing; the app lists again. |
| {Field} is too long ({n} / {max}). | Nothing; the app shortens its text. |
| Testmate opened its privacy check. Nothing is sent until the tester confirms there. | Check the files in Testmate's privacy check, then send or cancel. |
| Wrong input: {detail}. Fix the input and call again. | Nothing; the app fixes its input. {detail} names the field and what it takes, for example "limit must be from 1 to 50". |
| Testmate can't take screenshots on this computer. Ask the tester to open Testmate's pre-check and allow screen recording, then try again. | Open the pre-check and allow screen recording for Testmate. |
| The tester has no saved region. Use mode "full", or ask the tester to set a region in Testmate. | Set a region in **Settings → Capture**, or let the app take full-screen shots. |
| The tester's saved region no longer fits any screen. Use mode "full", or ask the tester to draw the region again in Testmate. | A screen was removed or changed: draw the region again in **Settings → Capture**, or let the app take full-screen shots. |
| Testmate's file of cases written by AI apps is full. Use the cases already there, or ask the tester to tidy that file. | "Agent cases.md" holds 500 cases or 1 MB. Delete cases you no longer need from it (it is next to the `runs` folder), then the app can add more. |
| Testmate hit an error. Try again. | Try again. If it keeps happening, use **Settings → About → Export diagnostics**. |

---

## 12. Settings reference

Open Settings with **⚙ Settings** on Home. "Changes save as you go." Press **Back** or Esc to leave.

![Short clip: open Settings, type a tester name, choose Selected region and Same region every time, turn the stamp on, edit the file name pattern and watch the preview, then Reset to defaults](guide/videos/F20-settings-tour.gif)

A tour of Settings: every change saves at once, and the preview shows the exact report name. [Watch the full video (MP4)](guide/videos/F20-settings-tour.mp4)

### General

| Option | Default | Notes |
| --- | --- | --- |
| Tester name | Your computer user name | "Printed on every report. Left empty, reports show the computer user." The empty field shows who that is, for example "demo.tester (computer user)". |
| Theme | Follow system | Follow system, Light or Dark. The report is always light. |
| Reset to defaults | – | Asks "Reset every setting to its default, including hotkeys and your name? Jira sign-in, runs and reports are kept. Your old settings are saved as testmate.yml.bak." After the reset, the hotkeys that work are the defaults, plus any keys a `--config` file sets. |

### Capture

| Option | Default | Notes |
| --- | --- | --- |
| What to capture | Full screen | **Full screen**, **Selected region** or **Ask each time**. With **Ask each time**, every Capture shows "Capture:" on the bar with **Full screen [F]** · **Region [R]** · **Cancel**. Press F or R, or click. **Cancel** (or Esc) captures nothing. |
| Region (when Selected region is chosen) | Draw the region every time | **Same region every time (draw it once)** saves the first box you draw and reuses it. Settings shows "Saved region: W × H px". **Draw again** clears it. ⋯ → Region always draws a one-off box and never changes the saved one. If the saved box no longer fits the screen (resolution, scale or monitor changed), the overlay opens with "The screen changed. Draw the region again." and the change is logged in the run. |
| Which screen | Screen with the app under test | Also **All screens** and **Main screen**. "Screen with the app under test" is the screen the bar is not on, else the main one. |
| Hide Testmate from screenshots and screen sharing | **On** | See below. |
| Move to the next step after Pass or Fail | On | Blocked stays on the step. Skip always moves on. |
| Date and time stamp on report images | Off | Drawn on the report copies only, never on the original screenshots. |
| Stamp position | Below the image | Or one of the four corners. |
| Hotkeys | 4 keys set | See section 4. |

**Hide Testmate from screenshots and screen sharing.** The hint under it reads: "On by default: Testmate stays on your screen but is left out of your screenshots and screen shares. Turn it off to demo or share Testmate." It covers every Testmate window, including the region box, from the moment Testmate opens. While it is off, the bar is hidden for a moment at each Capture instead (it comes back without taking the keyboard); turn it back on when you go back to testing. For a demo during a run, **⋯ → Show in shares** is quicker: it lasts only until the run ends. This is a personal setting: a team `testmate.yml` or a `--config` file cannot change it. If saving the setting fails, the box goes back to the value still in force.

On Windows 10 versions before 2004 (1903 and 1909), Windows can't leave single windows out of a capture. There the hint says so: Testmate is hidden only while it captures, and it still shows in screen shares.

![Short clip (illustration, not a real capture): with the setting on, the bar is on your screen but not in the screenshot or share; with it off, the share shows the bar and the bar hides only at each Capture](guide/videos/F21-what-viewers-see.gif)

What others see in your screenshots and shares, with the setting on and off. [Watch the full video (MP4)](guide/videos/F21-what-viewers-see.mp4) · [Turning the setting off and on in Settings (MP4)](guide/videos/F21-setting.mp4)

**Move to the next step after Pass or Fail.** Hint: "Blocked stays on the step. Skip always moves on." Log bug and Link existing bug from the Fail panel follow it too (section 5).

### Output and reports

| Option | Default | Notes |
| --- | --- | --- |
| Save reports to | `~/Testmate QA Evidence Results` | **Change…** picks another folder; **Open folder** opens it. When a team settings file or a `--config` file sets the folder, it shows "Overridden by <path>" and **Change…** is off; **Open folder** still works. |
| Folder for each run | `{date}/{case}` | Or `{case}/{date}`, or **One folder for all runs**. |
| File name pattern | `{case}_{title}_{result}_{date}_{time}` | Tokens: {case} {title} {result} {date} {time} {tester}. The **Preview** shows the exact name. The field saves after you stop typing for a moment, so a half-typed token is not flagged. An unknown token, or a character a file name can't hold (such as `:` or `/`), cannot be saved. A token with no value becomes `NA`. |
| Formats | Word (.docx) and PDF | **PDF archive-safe** means PDF/A-2b (section 7). "At least one stays on." |
| Report image format | PNG (full resolution) | **JPEG 90 (smaller files, some loss of detail)** usually makes the PDF about 40 % smaller. A screenshot that is smaller as PNG (a mostly plain page) stays PNG, so the setting never makes a report bigger. "Originals always stay PNG." |
| Paper size | Automatic | **Automatic** uses Letter in the US, Canada, Mexico, the Philippines and a few other countries that use it, and A4 everywhere else (from the run's language and region). Or choose **A4** or **Letter**. Settings file key: `paperSize: auto | a4 | letter`. |

If the folder syncs to the cloud (OneDrive, iCloud Drive, Dropbox, Google Drive, Box), a warning shows under it: "This folder is synced by OneDrive. Reports may hold customer data: check that your team allows it there." The trust dialog shows the same warning when a team settings file points there.

### API evidence

Lists the browsers and their state (**Connected**, **Not connected**, **Extension not installed**), with **Test** and **Disconnect**. Buttons: **Install browser extension** and **How to install the extension**. See section 10.

### Jira

See section 9. Fields: **Use Jira**, **Site URL**, **Email**, **Token type**, **API token** with **Connect**, **Token expiry date (optional)**, **Bug project (optional)**, **Link type for bugs** (default Relates), **Issue type for bugs** (only when the project has no Bug or Defect type), **Attach** (Report always; **Images as a zip** off; **API and console files, when present** on), **Check issue (optional)** with **Test connection**, and **Remove Jira credentials**.

### AI apps

See section 11. **Let AI apps use Testmate** (off by default), **Allowed apps** with **Remove** and **Allow**, **Pause AI apps key** with **Change**, **Ask about new apps again** (only after you said no 3 times in 10 minutes), and **Connect an AI app** with a copy button per AI app (plus **Add to VS Code** and **Add to Cursor**). These are personal settings: a team `testmate.yml` or a `--config` file can't change them.

### About

Shows the version and has **Run the pre-check**, **Export diagnostics**, **Licences** and **Releases page**. "Diagnostics hold logs only, never screenshots or reports." Send the diagnostics file when you report a problem.

### Team settings file (testmate.yml)

Settings are stored in a text file called `testmate.yml`. A team can share settings with a `testmate.yml` file next to its test case files. When you open a test case file, Testmate looks for `testmate.yml` in the same folder.

![Short clip: open a test case file, the Use this project's settings? dialog shows the file, Trust this file, then Settings marks the values it sets with Overridden by](guide/videos/F20-team-settings-file.gif)

Trusting a team settings file: its values are marked "Overridden by" in Settings. [Watch the full video (MP4)](guide/videos/F20-team-settings-file.mp4)

The first time, Testmate asks **Use this project's settings?** "This file came with your test cases. If you trust it, it can choose where reports are saved, what is captured, how reports look and the default environment in Run setup. Testmate remembers your answer until the file changes. You can change it later in Settings."

Under the file's path, the dialog lists **If you trust it, it changes:** each setting with its Settings name and the value it gets, for example "Save reports to · /Users/demo/QA evidence" and "What to capture · Selected region". The report folder comes first, in warning colours, because it decides where your screenshots go. Values the file sets that Testmate will not use are listed too, with the reason. The list is built from what Testmate actually read, not from the text, so a line that looks harmless can't hide a different value. **Show file** opens the file's full text.

![Use this project's settings? dialog: the path, the list of changes with Save reports to first, Show file, and the Ignore it and Trust this file buttons](guide/images/f20-trust-dialog.png)

Choose **Trust this file** or **Ignore it**. Esc (or closing the dialog) decides nothing: the file is not used, and Testmate asks again the next time you open a test case file from that folder.

**Change your answer later.** Settings shows the project file's state above the tabs, with a button:

| Settings says | Button |
| --- | --- |
| "Project settings file in use: <path>. Values it sets are marked below." | **Stop using it** (at once) |
| "Project settings file ignored: <path>. Its values are not used." | **Use this file…** (opens the dialog) |
| "Project settings file not used yet: <path>. You haven't decided whether to trust it." | **Decide…** (opens the dialog) |

A shared file may only set capture, output and report options, and Run setup defaults:

```yaml
# testmate.yml next to the test case files
captureMode: full              # full | region | ask
captureScreen: appScreen       # appScreen | all | main
stamp: true
stampPosition: below           # below | topLeft | topRight | bottomLeft | bottomRight
folderLayout: dateCase         # dateCase | caseDate | flat
fileNamePattern: "{case}_{title}_{result}_{date}_{time}"
formatDocx: true
formatPdf: true
reportImageFormat: png         # png | jpeg90
paperSize: auto                # auto | a4 | letter
advanceOnPass: true
outputDir: ~/QA evidence       # ~/… or a folder inside this file's folder
run:                           # Run setup defaults
  baseUrl: https://staging.demo.store.test
  browser: Chrome 131
  environment: staging
```

It may also set `regionMode` and `stampClock`. Anything else in a shared file is ignored. This is a safety rule: a file you downloaded can never change your Jira site, your token or your hotkeys. Settings shows what was left out, under the project file's line, with Settings names:

- "Ignored there (only your own settings can set them): …" lists real settings the shared file may not set, for example "Tester name, Jira site, Hotkeys".
- "Not a Testmate setting (check the spelling): …" lists names Testmate does not know, usually a typo, as typed.

**Where a shared file may save reports.** A team settings file or a `--config` file may set **Save reports to** only as:

- a folder in your home folder: `~/QA evidence`, or
- a folder inside the folder that holds the settings file: `evidence` or `reports/2026`.

Any other place is refused: a full path such as `/Users/Shared/drop` or `C:\Evidence`, a network share such as `\\server\share`, `..`, another user's `~name`, and a folder reached through a link. Your own folder is then kept, and a notice says why: "Save reports to in <file>, line 2, wasn't used: a full path isn't allowed. A shared settings file may only use a folder that starts with ~/ or one inside its own folder. Your own setting is used." Your own Settings can pick any folder.

**Run setup defaults.** The `run:` block fills **App base URL**, **Browser** and **Environment** in Run setup when you have no earlier run of the same test case file. The order is: what you type, then your last run of the same file, then the trusted `testmate.yml`, then a `--config` file. A Quick run never takes them from the project file. `baseUrl` must start with `http://` or `https://`; a value that is too long or not text, or a name other than the three above, is named in a notice and not used.

**One project file per run.** The project file a run started with stays with that run: a later export, Review or Resume after a restart uses the same file (if you still trust it and it has not changed). Opening another test case file does not change a run that is already under way. A Quick run uses no project file.

**Which value wins.** Settings are combined key by key. For each setting, the first of these that sets it wins:

1. A file given when starting the app with `--config <path>` (for IT).
2. `testmate.yml` next to the test case file (after you trust it).
3. Your own settings file (what the Settings screen writes).
4. The built-in defaults.

When a higher level sets a value, Settings shows "Overridden by <path>" under it, and you cannot change it there.

A `--config` file can set everything except a few personal settings that only you can set: **Hide Testmate from screenshots and screen sharing**, your saved region, and your Jira token type, token expiry date and site ID. Hotkeys are allowed. Testmate never ignores a line silently. Home and Settings show a notice with **OK**. A notice about a `--config` file stays closed after **OK** until that file changes, because only whoever manages it can fix it:

| Notice | When |
| --- | --- |
| "The team settings file <path> (--config) was not found. Team settings are not applied; your own settings are used." | The `--config` file does not exist. The path is always the full path. The same line is printed on the error output when the app starts. |
| "The team settings file (--config) can't be used: <reason> Team settings are not applied; your own settings are used." | The `--config` file is not a regular file, is larger than 64 KB, can't be read, or has a typing error (the reason names the line). **Show file** shows it in Finder or Explorer. |
| "<path> (--config) can't change these personal settings: Hide Testmate from screenshots and screen sharing, Fixed region. Your own values are used; ask whoever manages that file to remove them." | The `--config` file tried to set a personal setting. The list names the settings it tried. |
| "<path> (--config) has settings Testmate doesn't know: … Ask whoever manages that file to check the spelling." | The `--config` file has a name that is not a setting, such as `formatPfd` or `run.baseURL`. |
| "The project settings file has settings Testmate doesn't know: … Check the spelling." | The trusted `testmate.yml` next to your test cases has such a name. |
| "<Setting> in <file>, line N, wasn't valid, so your own setting is used. Ask whoever manages that file to fix it." | A shared file has a bad value. |

The "doesn't know" notices list up to 5 names, then "and N more".

Your own settings file is in Testmate's settings folder (Mac: `~/Library/Application Support/io.github.testmate.qaevidence/`; Windows: `%APPDATA%\io.github.testmate.qaevidence\`).

**If a settings file has a mistake:**

- A typing error that breaks your own file: Testmate starts with defaults and shows one message, "Fix line N in <file> or Reset." It does not overwrite your file until you fix it or reset.
- A typing error in a shared file: its settings are not used, and Settings names the file and line.
- One bad value: only that setting is left out. In your own file it goes back to its default, Testmate keeps a backup copy and tells you which setting, file and line. In a shared file your own value stays, and the notice says to ask whoever manages the file.
- Two actions with the same key: the first action in the list keeps it, and Testmate tells you which action lost its key.

**What a shared file can't be.** To keep a downloaded file from tricking you or freezing the app, a team settings file or `--config` file is not used, and Settings says why, when it:

- is larger than 64 KB ("… is larger than 64 KB, so its settings are not used.");
- is not a regular file, for example a folder or a pipe ("… is not a regular file …");
- is a link to another file (team `testmate.yml` only; a `--config` file may be a link to a regular file);
- sets the same name twice ("outputDir is set twice"), or uses YAML anchors (`&`), aliases (`*`), tags (`!`), `?` keys or a `{ … }` map for the whole file. These make the text read differently from what applies.

### For IT: check a team settings file before you push it

Give the app a team file with `--config <file>`, as a full path (a relative path is read from the folder the app was started in, which is `/` when it starts from the Dock or a launch agent). Use one `--config`; `--config=<file>` works too.

`config check <file>` reads the file exactly as the app does at start (the same reader, the same rules), without opening a window, and lists every line:

```text
Team settings file: '/Library/Testmate/team.yml'

  Personal  line 2    Hide Testmate from screenshots and screen sharing: only each tester can change this; the tester's own value is used
  Unknown   line 3    formatPfd: not a Testmate setting (check the spelling)
  Invalid   line 4    Save reports to: /tmp/evidence: a full path isn't allowed: use a folder that starts with ~/ or a folder inside the one that holds this file
  OK        line 1    Date and time stamp on report images: true
----------------------------------------
3 problems: Testmate uses 1 setting from this file and ignores the rest.
```

| State | Meaning |
| --- | --- |
| OK | The value is used. For **Save reports to**, the folder it means on this computer is shown too. |
| Personal | A personal setting that a shared file can't change. |
| Unknown | Not a Testmate setting, including a name inside `run:` or `hotkeys:`. |
| Invalid | The value is not allowed, with the reason (for example the output-folder rule above, or a `run:` value). |
| Error / Empty | The file has a typing error (with the line) or no settings: nothing from it is used. |
| Note | Two hotkeys share a key; the first in the list keeps it. Not counted as a problem. |

The verdict is always the last line. Exit codes: 0 no problems, 1 problems found (also when the file is missing or is not a regular file; that message goes to the error output), 3 typed wrongly. On Windows, run it with the app itself, not `testmate-verify.cmd`.

---

## 13. Troubleshooting and FAQ

### Testmate doesn't show in my screen share or screenshot

This is on purpose. **Hide Testmate from screenshots and screen sharing** is on by default, so the bar never appears in your evidence. To show Testmate during a run, use **⋯ → Show in shares** (until the run ends). To share your screen, demo Testmate, or screenshot the app outside a run, turn it off in **Settings → Capture**. Turn it back on before you test again.

### Capture says Screen Recording is off (Mac)

The bar shows a message with **Open pre-check**. Follow [Allow screen recording](#allow-screen-recording-mac-only). If the switch is already on, use **Reset permission**, turn Testmate on again, and restart Testmate. This often happens after installing a new version, because the builds are not signed yet.

### My screenshot is black

Some content blocks screenshots on purpose: streaming video (Netflix, Prime Video and similar), some banking apps, and some remote-desktop windows. Testmate warns "Almost all black: protected content?". This cannot be fixed by Testmate. Describe the step in the actual result instead, or test with content that is not protected.

### A hotkey does nothing

A Capture or Region key that reaches Testmate always shows something: the Saved message, a red error message on the bar, or "Start a quick run?" when no run is open. If nothing shows at all, the key did not reach Testmate:

1. On a laptop, hold **Fn** with the F-key, or switch the top row to F-keys in your keyboard settings.
2. Check **Settings → Capture → Hotkeys**. A row marked **Used by another app** means another program took the key first. Close that program and click **Try again**, or record a different key.
3. Close other screenshot or recording tools and try again.
4. In a full-screen remote desktop or virtual machine window, the keys may go to the remote computer. Use the bar buttons there.
5. Use the alternative set ⌥⇧⌘7, 8, 9 and 0 (Ctrl+Alt+Shift on Windows) by recording them in Settings.

### "Finish" is greyed out

In a Quick run, you must take at least one screenshot first: "Capture at least one screenshot first."

### "Disk almost full"

"Disk almost full: free space to keep capturing; nothing was lost." Free some space and continue. Everything captured so far is saved. Before that, the Saved message warns, for example "Saved Fig 1.1 · Disk low: 80 MB free".

When a step result, a note or a draft can't be saved because the disk is full, the message is "Disk almost full: free some space, then try again. Nothing was lost." The change was not applied; do it again after freeing space.

### "Couldn't save that change"

The disk refused a save for another reason, for example "Couldn't save that change: no permission to write to Testmate's data folder. Nothing before it was lost. Try again." Other reasons: the data folder is on a read-only disk, or the run's folder is missing. The change was not applied. Fix the cause (for example the folder's permissions) and do it again.

When exporting, the message is "Not enough disk space to export. Free about N MB, then click Export report again." The export needs room for the screenshots once more plus once per report format.

### My company blocks the browser extension

Loading an extension yourself needs **Developer mode**, which IT can block with the browser policies `DeveloperToolsAvailability` or `ExtensionInstallBlocklist`. Ask IT to allow it (see section 15). Screenshots and reports still work without the extension.

### The extension says it is not running or not installed

Open Testmate. The extension connects within a few seconds. If it still does not connect, click **Install browser extension** in Settings → API evidence again, then **Try again** in the extension.

### Jira upload fails

See [Jira error messages](#jira-error-messages). The run always stays on your computer, and waits under Recent runs with **Retry now**. If your company uses a proxy, Testmate uses the system's proxy and certificates.

### A test case file will not open

- `.xls` or password-protected: save as `.xlsx` in Excel.
- "no Title column" or "no Step column": rename one of the headers listed after "Found:" to **Title** or **Step**.
- Rows skipped: Run setup lists each row and the reason.

### Where are my files?

| What | Mac | Windows |
| --- | --- | --- |
| Reports and screenshots | `~/Testmate QA Evidence Results` | `%USERPROFILE%\Testmate QA Evidence Results` |
| Browser extension folder | `~/Testmate QA Evidence/Browser extension` | `%USERPROFILE%\Testmate QA Evidence\Browser extension` |
| Your settings (`testmate.yml`) | `~/Library/Application Support/io.github.testmate.qaevidence/` | `%APPDATA%\io.github.testmate.qaevidence\` |
| Runs in progress, removed originals, upload queue | `~/Library/Application Support/io.github.testmate.qaevidence/` | `%LOCALAPPDATA%\io.github.testmate.qaevidence\` |
| Jira token | Keychain | Windows Credential Manager |

### Known limits

- **Jira has not been tried on every kind of Jira site.** Upload, Log bug and Link existing bug are tested against a stand-in for Jira Cloud, not yet on many real sites. Sites with unusual required fields, screens or link types may behave differently. If something fails, the run stays on your computer and waits under Recent runs. Please report what you saw, with **Export diagnostics**.
- **Very large exports use a lot of memory.** Testmate builds the Word and PDF reports in memory before writing them. 200 Retina screenshots need about 400 MB (about 750 MB with the date and time stamp on). A run whose reports come to about 500 MB can need 2 to 3 GB of memory while exporting. For very long runs, choose **JPEG 90 (smaller files)** under **Report image format**, or export only one format.
- **Check against Jira only works for runs Testmate uploaded.** It needs Testmate's own upload comment on the issue. A report someone attached to Jira by hand cannot be checked this way. Use Verify on the folder instead. It works on any computer that has the run folder and can see the issue; it does not need the run in that computer's Recent runs.
- **Screenshot protection is not yet checked on every screen setup.** If Testmate still shows up in a screenshot or a share while **Hide Testmate from screenshots and screen sharing** is on, please report it.
- **Windows 10 1903 and 1909 can't hide Testmate from screen shares.** Testmate hides its windows during each of its own captures instead, so your evidence is clean, but people in a call can see the bar. Windows 10 version 2004 or later and Windows 11 hide it fully.
- **File and folder pickers are system windows.** The Open and Save dialogs show in screen shares, also with protection on.
- **The bar can't yet shrink to a small pill, fade, or snap to screen edges.** These are planned.
- **AI apps are new.** They are tested with a stand-in client, not with every AI app and version. If an app can't connect, check **Settings → AI apps** and send **Export diagnostics**.

### FAQ

**Does Testmate upload anything without asking?**
No. Testmate sends nothing to Jira unless you click Upload or Create bug, after the privacy check. If you turn on AI apps, what an AI app reads from Testmate goes to that app and to its AI provider (see [What is shared](#what-is-shared)).

**Can I use it without Jira, or without a test case file?**
Yes. Quick run needs no file, and every report is saved locally.

**Is Testmate hidden from screen sharing?**
Yes, by default. Turn off **Hide Testmate from screenshots and screen sharing** in Settings → Capture to share or demo it.

**Do I need admin rights?**
No on Mac. On Windows, use the `-setup.exe` installer, which installs for your user only.

**Can I fix a mistake after exporting?**
Yes. Use **Review and edit** or **Review** on Home, make the change and export again. The earlier report is kept, and the new one is version 2.

**Does Testmate change my screenshots?**
Never. Originals are kept as captured. A date stamp, if you turn it on, goes only on the copies inside the report.

**What happens if my laptop crashes mid-run?**
Nothing you saved is lost. Open Testmate and click **Resume** on the run in Recent runs. If anything could not be read back, a notice says so until you click OK. See [If the app or the computer crashes](#if-the-app-or-the-computer-crashes).

**What happens if I open Testmate twice?**
The window that is already open comes to the front. Only one Testmate runs at a time, so a run is never written by two windows.

**Does it work on Linux, or capture phones?**
Not yet. To test a phone, mirror its screen on your computer and capture the mirror window.

**Is there telemetry?**
No. Testmate sends no usage data.

---

## 14. Privacy and security

- **Everything stays local** unless you upload to Jira or turn on AI apps. Runs, screenshots and reports are saved only on your computer. Testmate has no cloud service and no account.
- **Nothing is sent without your action.** Testmate itself only talks to your own Jira site (when you upload, log a bug or test the connection), to the browser extension on the same computer, and, if you turn them on, to the AI apps you allow. Those apps pass what they read to their AI provider.
- **The privacy check** runs before every upload, retry and bug, so you see each screenshot and file first.
- **Your Jira token** is kept in the macOS Keychain or Windows Credential Manager. It is never written to a file or a log, and never shown again after you save it. It is only sent to the Jira site you entered, over HTTPS.
- **API calls are masked in the browser** before they reach Testmate (section 10). Masking does not catch every kind of personal data, so preview before you attach.
- **A shared settings file cannot change Jira or masking settings,** and it is only used after you trust it.
- **Diagnostics** contain logs only, never screenshots or reports.
- **Disk encryption.** Testmate does not encrypt its own files. Turn on FileVault (Mac) or BitLocker (Windows), which most companies already require.
- **Screen sharing.** Testmate hides its own windows from screen sharing by default.
- **AI apps** (off by default). When you turn on **Let AI apps use Testmate**, what Testmate gives an AI app (step text, results, notes, names) goes to that app and to its AI provider. Screenshots, API call bodies, report files and your Jira details are never given to AI apps. See [What is shared](#what-is-shared).

---

## 15. For QA leads

### Rolling Testmate out to a team

1. **Pilot first.** Ask two or three testers to use Testmate on real test cases for a week, on both Mac and Windows if your team has both.
2. **Talk to IT early.** Share these points:
   - The app is open source and the builds are not signed yet. Testers will see the first-open warning described in section 2.
   - On Windows, the `-setup.exe` installs per user with no admin rights; the `.msi` is for machine-wide installs. Downloads can be checked against `SHA256SUMS.txt` on the releases page.
   - On Mac, testers must allow **Screen Recording**.
   - Endpoint security tools may need to allow the app to take screenshots and register global hotkeys.
   - The browser extension needs Developer mode, or IT can add the extension ID `cbjepbfkmfpmphabpaohheklpgohmlfa` to `ExtensionInstallAllowlist`, or force-install it from the folder by policy (`ExtensionSettings`). It talks only to the app on the same computer and sends nothing to the internet.
   - IT can start Testmate with `--config <path>` to give everyone the same settings.
3. **Prepare one shared `testmate.yml`** and put it next to the team's test case files (section 12).
4. **Show the 1-minute flow** in a short session, and point new testers to this guide.

### A shared testmate.yml

Use it to make every report look the same:

- One file name pattern, for example `{case}_{title}_{result}_{date}_{time}`.
- One folder layout.
- Both Word and PDF on, if your auditors want PDF/A.
- The date stamp on, if your process needs a visible time on each image.

- One report folder for the team: `outputDir: ~/QA evidence`, or a folder next to the test cases such as `outputDir: evidence`. A full path or a network share is refused (section 12).
- Run setup defaults in a `run:` block: `baseUrl`, `browser` and `environment`.

Keep the file in the same place as the test cases, for example in your shared repository, so changes are reviewed. Testers see a list of what the file changes and are asked to trust it the first time, and again whenever it changes. They can stop using it later in Settings. Keep it under 64 KB, with each name once and no YAML anchors, aliases or tags.

### Evidence standards you can set

Agree on a few rules and check them in Review:

- **At least one screenshot for every Pass, Fail and Blocked step.** Testmate warns at export when a step has a result but no screenshot.
- **A clear actual result for every Fail and Blocked step:** what happened, not what was expected.
- **Fill in the environment** in Run setup: base URL, build and browser.
- **No passwords** in the test account field, and **untick personal data** in the privacy check.
- **Do not delete evidence after export.** Correct it in Review and export a new version. Earlier versions stay, and the report records what changed.
- **Run Verify** before handing evidence to auditors or clients, and use **Check against Jira** for uploaded runs.
- **Upload to the test case or story issue,** so the report, the comment and any logged bugs sit together.

### Reading a report as a reviewer

- Start with the cover: overall result, counts and environment.
- Use the summary table to jump to failed or blocked steps.
- Check the audit lines: edits in review, deleted steps and reopened runs are all printed.
- For a dispute about whether a file was changed, run Verify on the run folder.

---

## 16. Glossary

| Term | Meaning |
| --- | --- |
| Actual result | What really happened in a step. Required for Fail and Blocked. |
| Agent cases | The test case file (`Agent cases.md`) that AI apps add test cases to. Each case says "Written by AI app". |
| AI app | A program such as Claude Desktop, Claude Code or VS Code that uses Testmate through MCP, with your permission (section 11). |
| API call | One request from a web page to a server, and its response. Recorded by the browser extension. |
| App under test | The app or website you are testing. |
| Attempt | One try at a step. **Retry** adds a new attempt to the same step. |
| Blocked reason | Why a step could not be tested: Environment down, Test data, OTP/Captcha, Third party or Other. |
| Capture bar | The small floating Testmate window you use during a run. |
| Draft | Text you typed in the Fail panel but did not save. Testmate keeps it. |
| Evidence | Anything attached to a step: screenshots, API calls, console logs. |
| Fail panel | The panel that opens when you press Fail, Blocked or Skip. |
| Fingerprint (SHA-256 hash) | A code calculated from a file's contents. Any change to the file changes it. |
| Hotkey | A key combination that works in any app. |
| Log bug / Link bug | Create a Jira bug from a failed step, or connect the step to an existing bug. |
| MCP (Model Context Protocol) | The open standard AI apps use to talk to tools such as Testmate. |
| Manifest (`manifest.json`) | The run's file list with a fingerprint of every file. |
| Not run | A step nobody marked. |
| Not uploaded queue | Runs and bugs waiting to be sent to Jira, listed under Recent runs. |
| Overall result | Passed, Failed, Blocked or Incomplete. Worked out from the step statuses (section 5). |
| PDF/A-2b | An archive version of PDF that keeps fonts and looks the same for years. |
| Pre-check | The check of your computer on first launch. |
| Privacy check | The **Check before upload** window, where you choose what to send. |
| Quick run | A run with no test case file. Each screenshot creates a step. |
| Report version | A later export of the same run, saved as `_v2`, `_v3` and so on. |
| Result menu | A hotkey mode where single letters mark the step (P, F, B, K, N, U). |
| Retest | A new run of a Failed or Blocked test case, linked to the earlier one, with every step reset. Started with **Retest this case**. |
| Run | One test case executed once. |
| Step status | Pass, Fail, Blocked, Skipped or Not run. **Skip** is the button; **Skipped** is the status. |
| Stop run | Ends a run before the last step. |
| testmate.yml | The settings file. Yours, or a shared one next to the test cases. |
| Token (API token) | A password-like key from Atlassian that lets Testmate act as you in Jira. |
| Verify | A check that a run's files have not changed since export. |
