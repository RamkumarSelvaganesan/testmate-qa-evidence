// In-memory fake of every command in docs/dev/ipc-contract.md.
//
// Use: await page.addInitScript(installMockBackend, scenario)
// `scenario` (all optional) is merged over the defaults below; a
// window.__MOCK__ object set by an earlier init script wins over both:
//   precheck:    'ready' | 'blocking' | 'featuresOff'
//   firstLaunch: boolean
//   importView:  'tc014' | 'badRows' | 'xss' | 'cancel'
//   captureWarning: string | null   low-disk warning returned by run_capture
//   diskFull:    boolean            run_capture rejects with the disk-full message
//   timeStyle:   '12h' | '24h'      how the "backend" formats display times (F1)
//   pastRuns:    boolean            seed Recent runs with 2 earlier runs (default true)
//   runDeleteFails: boolean         run_delete rejects as if the Trash move failed (code "trash")
//   runDeleteError: 'trash' | 'partial' | 'busy' | 'queued' | 'open'   run_delete rejects "<code>: <text>" like
//                                   commands/run.rs (partial: the row is gone, reload with app_state)
//   runDeleteDelayMs: number        pause in run_delete (to see the "Moving to Trash…" state)
//   busyRun:     runId              that Recent runs row is uploading (busy: true); run_delete answers "busy: …"
//   olderRuns:   number             extra older ended runs after the seeded ones (app_state keeps 10; runs_all has all)
//   importError: 'missingColumn' | 'missingColumnSheets' | 'legacyXls'   import_open rejects with an ImportError
//                                   object {code, message, details}; with a mapping {title, step, sheet?} that names
//                                   real headers it loads the file (EC-2.04)
//   importView also: 'notes' (duplicate-ID note, a whole-file note, 4 ignored lines), 'longIds', 'empty', 'manyBad'
//   apiState:    { recording?, reason?, error?, tabs?, console?, stopped?, lastTabs?, tabChosenBy? }   overrides for
//                                   api_status (contract fields; stopped → stoppedAt 14:36:10)
//   apiConsole:  'demo' | 'none' | 'legacy'   console entries (api_console): 2 errors + 1 warning with ids and
//                                   `suggested`; legacy = 3 entries from an older extension (no ids)
//   duplicateCaptures: boolean      every capture after the first on a step is a duplicate (G3)
//   blackCapture: boolean           run_capture reports an almost-black image (H3)
//   regionCancel: boolean           a region capture is cancelled by the tester (H2), also captureMode 'region' with no mode
//   crashedNotice: boolean          with crashedRun: Resume restores it with the F12 restore notice and a draft on
//                                   step 2 (the notice stays until run_notice_dismiss, F12-3 / P2-3)
//   damagedRun:  boolean            Recent runs has a run whose save file can't be read (state 'damaged', F12-1);
//                                   run_resume on it rejects with the damaged text, run_show_folder opens its folder
//   captureError: string | null     run_capture (and a hotkey capture) fails with this text, e.g. a Screen Recording
//                                   or OS error (F08-6)
// Hotkeys handled in Rust (Capture, Region): window.__MOCK_HOTKEY__(action) does what on_shortcut does:
//   no recording run → event capture-no-run { action }; else capture and emit capture-result
//   { ok, region, outcome } / { ok: false, region, error }; nothing for a cancelled region; capture-ask
//   for "Ask each time". Other actions are sent as hotkey { action }. Hotkey captures are not in __MOCK_CALLS__.
//   settings:    object             overrides for settings_get (H1)
//   apiPaired:   boolean            Chrome is connected through the extension (I2), default true
//   apiCalls:    'demo' | 'none'    what the API-call ring buffer holds (I3)
//   fixResolves: boolean            precheck_fix on Screen Recording turns 'blocking' into 'ready'
//                                   (default false: like the real app, the row then asks for a restart)
// Pre-check (F01 review, P15): 10 rows per platform like the real backend; cfg.platform picks Mac or Windows.
//   precheckStatus: { <checkId>: status }   override a row, e.g. { diskSpace: { state: 'missing', detail: 'Only 64 MB free; 100 MB recommended' } }
//   precheckFixError: { <checkId>: message | { message, times } }   precheck_fix rejects (always, or the first `times` calls)
//   precheckEmpty: boolean          precheck_run returns no rows (the probe could not run)
//   pickCancel: boolean             the folder picker (pick_folder, Choose folder…) is cancelled
//   precheckFixDelayMs / precheckRunDelayMs: number   pause in precheck_fix / precheck_run (to see the running state)
//   precheckRunFailAfter: number    precheck_run rejects with "probe thread panicked" after this many calls
//   configError: string | null      YAML error notice with file and line (AC-M11.N1, J-R1 11)
// Section J + J-R1 + J-R2 (Jira, privacy check, hotkeys, config levels):
//   jira:        boolean            Jira set up: useJira on, https site, email and a token in the keychain
//   jiraHasToken: boolean           override whether the keychain holds a token (default = jira)
//   jiraExpiry:  'soon' | 'expired' token expiry 7 days ahead / 1 day ago (mock "today" is 2026-12-19)
//   jiraError:   '401' | '403' | '404' | '413' | '429' | '500' | 'offline' | 'attachmentsOff' | 'noPermission' | 'missingScope'
//                jira_upload resolves { status: 'queued', reasonCode, reason } and queues the run:
//                  offline/500 network, 429 rateLimited → 'queued'; 401 auth → 'reconnect';
//                  403 forbidden, 404 notFound, 413 tooLarge, attachmentsOff → 'needsAction'
//                noPermission: jira_prepare rejects; 401/403/offline/missingScope: jira_test fails
//   jiraErrorAt: 'upload' | 'prepare'   'prepare' makes 401/403/404 reject in jira_prepare instead (nothing sent)
//   jiraQueued:  false | true | 'queued' | 'needsCheck' | 'needsAction' | 'reconnect' | 'stopped'   past-2 (TC-011, QA-1399) queued
//   jiraQueuedSite: 'other'         the queued items were checked for https://old.atlassian.net (state otherSite, F17 P2-1)
//   jira_check_close { prepareId?, bugUuid? } (F18 P2-2); event jira-queue-changed { sent: [{ kind, runId, title, issueKey }] }
//   jiraUploadDelayMs: number       pause before each file (to test Cancel → status 'cancelled'), default 0
//   jiraUploadLimitUnknown: boolean jira_prepare returns uploadLimit null (J-R2 5)
//   firstKeyCheckDone: boolean      first-launch Capture key check already done (default true)
//   hotkeyConflict: [string]        keys (last accelerator part, e.g. 'F9', 'F12') "used by another app";
//                                   rows with those keys are 'conflict' and count in hotkeyFailures.
//                                   window.__MOCK_RELEASE_HOTKEYS__() = the other app lets go (then hotkey_retry
//                                   or the end of a Record clears the conflict, as Rust register_all does)
//   userConfigError: {file, line, message}   the user file failed to parse: settings_set/hotkey_set refused until Reset
//   protectionSupported: boolean    false = a Windows build before 19041 (can't hide Testmate from shares, F21-1);
//                                   Settings shows the honest hint and the bar ⋯ "Show in shares" item stays hidden
//   projectConfig: 'untrusted' | 'trusted' | 'ignored'   a testmate.yml next to the case file (shows after import_open;
//                                   each import_open bumps loadId, so an unanswered file asks again, F20-2)
//   projectError: string            the testmate.yml can't be used (link, FIFO, over 64 KB, YAML error): no dialog
//   projectChanges: [change]        projectConfig.changes override ({ key, label, value, warn, refused, note? })
//   cliPath:     string             the --config file's path in cliUserOnly / cliUnknown texts (default /Users/demo/IT/team.yml)
//   sources:     object             { key: path } values set above the user file (e.g. --config) from boot
// Section K (docs/dev/ipc-contract.md "Section K"; copy table = spec K-R3 "Final copy"):
//   platform:    'mac' | 'win'      the hotkey rule and how keys are named in refusal texts (default 'mac'):
//                                   copied from crates/testmate-desktop/src/hotkeys.rs rule()/display() (F07-10)
//   busy:        boolean            the open run is uploading: edits answer the K-R3 "busy" text
//   trashPrompt: 'trash' | 'noTrash'   an export after a removal finds older reports still showing it (E3)
//   glyphs:      boolean            the export's PDF drew "?" for step 1 Actual (pdf.glyph)
//   verify:      'ok' | 'changed' | 'mixed' | 'odd' | 'old' | 'notRun' | 'unfinished' | 'newer' | 'nothing' | 'cancel'
//                verify_run result (K3, F15: 'odd' = planted names, 'old' = manifest without app version/time)
//   verifyJira:  'match' | 'differs' | 'notFound' | 'olderVersion' | 'noRecordForVersion' | 'edited' | 'noKey'
//                verify_against_jira result (F15 P2-3)
//   jiraConnect: 'ok' | 'bad' | 'unreachable'   jira_connect with a pasted token (U6)
//   unusedTokens: [email]           saved tokens for other accounts (E4)
//   notices:     [notice]           extra SettingsView.notices, e.g. { id, kind: 'hkMigrated', action: 'pass', ... }
//   migrated:    { action, key }    a stored key the new rule refuses: the hk.migrated notice (K-R3 UX 2)
//   cliUserOnly: [label]            Settings labels of personal keys a --config file tried to set (cliUserOnly notice)
//   cliUnknown / projectUnknown: [key]   keys as typed that are no setting (cliUnknown / projectUnknown notices)
//   cliConfigError: 'missing' | string   the --config file can't be used: not found, or the reader's error (cliConfigError notice, F22-2)
//   projectUnknownKeys: [key]       projectConfig.unknownKeys of the testmate.yml (typos, shown apart from ignoredKeys)
//   bugIssueTypes: [name]           issue types of the bug project (default ['Bug', 'Task'])
//   bugFields:   'none' | 'required' | 'cantfill'   createmeta of the bug project (K4)
//   bugError:    'notoken' | 'labels' | 'nolink' | 'offline' | 'unknown' | 'unknownThenFound'
//                jira_bug_prepare refuses (notoken/labels/nolink); jira_bug_create queues (offline) or
//                answers needsConfirm (unknown) / found (unknownThenFound, after Check again)
//   bugPending:  'checking' | 'needsConfirm'   an unresolved BugDraft is waiting for the step
//   bugSearch:   'demo' | 'none' | 'error'   jira_bug_search results
//   bugDelayMs:  number             pause in jira_bug_create / jira_bug_search (to see the running state)
//   stepBugs:    { <step number>: [bug] }   bugs already on steps of the next run (K4)
//   draftError:  string | null      draft_save rejects with this text (F10-1); live: set window.__MOCK__.draftError
//   stopError:   string | null      run_stop rejects with this text (F10-11); live, like draftError
//   attachError: string | null      api_attach rejects with this text (F10-3); live
// F10-16: run_set_status takes severity 'critical' | 'major' | 'minor' | 'trivial' (Fail only);
//   jira_bug_prepare maps it to Priority by name (Major → High, Minor → Low here) like Rust.
// Events: the UI listens via __TAURI_INTERNALS__ ('plugin:event|listen' + transformCallback); tests fire one with
//   window.__MOCK_EMIT__(event, payload), e.g. ('hotkey', { action: 'pass' }) or ('hotkey-check', { ok: true }).
// Section L (AI apps; ipc-contract "Section L"): scenario `agents: { allow, paused, apps: [{ name: ClientName, state,
//   connected, firstSeen, lastUsed }], translocated, nonstdPath, sockErr: 'inUse'|'noWrite'|'other', clientTimeoutMs,
//   rotationStopped, copyFails, mcpbFails: reason, mcpbCancel, installFails: reason, lastConnection: { name, at } }`, `agentResults: [{ step | stepId,
//   client, confirmed?, status?, note?, capture? }]` (seeded into the next run), `agentActivity: [ActivityRow & { step?: n }]` (`step` = the open run's step n). Names are
//   ClientName rows from testdata/sanitize-vectors.json. Hooks: window.__MOCK_AGENT__.write(tool, args, client) →
//   { ok } | { code } (emits run-changed / ag-conflict / ag-activity), .ask(kind, client, untrusted, extra) → promptId
//   (null while it waits behind bar-ask/stop/add: ui_editing), .connect/.disconnect/.control(client), .focus()/.blur()
//   (tauri://focus / tauri://blur), .state(), .activity(). With `agents` set, navigator.clipboard is a fake: the text
//   lands in window.__MOCK_CLIPBOARD__ (copyFails rejects). Hotkey action pauseAgents (no default key).
// Every call is recorded in window.__MOCK_CALLS__ as { cmd, args }.
// Rules follow the PRD and the core: Fail and Blocked need an actual result,
// Blocked a category, Skipped a reason; overall result per M6. Like the real
// backend, run_set_status does not move the cursor (the UI calls run_go).

function installMockBackend(scenario) {
  const cfg = Object.assign(
    {
      precheck: 'ready',
      firstLaunch: false,
      importView: 'tc014',
      captureWarning: null,
      diskFull: false,
      fixResolves: false,
      tester: 'demo.tester',
      timeStyle: '24h',
      pastRuns: true,
      runDeleteFails: false,
      duplicateCaptures: false,
      blackCapture: false,
      regionCancel: false,
      settings: {},
      apiPaired: true,
      apiCalls: 'demo',
      jira: false,
      jiraExpiry: null,
      jiraError: null,
      jiraErrorAt: 'upload',
      jiraQueued: false,
      jiraUploadDelayMs: 0,
      firstKeyCheckDone: true,
      hotkeyConflict: [],
      projectConfig: null,
      sources: {},
      today: '2026-12-19',
      platform: 'mac',
      busy: false,
      trashPrompt: null,
      glyphs: false,
      verify: 'ok',
      verifyJira: 'match',
      jiraConnect: 'ok',
      unusedTokens: [],
      notices: [],
      migrated: null,
      bugIssueTypes: ['Bug', 'Task'],
      bugFields: 'none',
      bugError: null,
      bugPending: 'none',
      bugSearch: 'demo',
      bugDelayMs: 0,
      stepBugs: {},
      protectionSupported: true,
    },
    scenario || {},
    window.__MOCK__ || {},
  );
  // Aliases used by the section K specs (QA): map them onto the keys above.
  if (cfg.jiraUnusedTokens) cfg.unusedTokens = cfg.jiraUnusedTokens;
  if (cfg.bugCreateDelayMs) cfg.bugDelayMs = cfg.bugCreateDelayMs;
  ({ cantfill: () => { cfg.bugFields = 'cantfill'; }, requiredFields: () => { cfg.bugFields = 'required'; },
    labels: () => { cfg.bugError = 'labels'; }, nolink: () => { cfg.bugError = 'nolink'; },
    checking: () => { cfg.bugPending = 'checking'; } })[cfg.bugPrepare]?.();
  ({ needsConfirm: () => { cfg.bugError = 'unknown'; }, queued: () => { cfg.bugError = 'offline'; },
    found: () => { cfg.bugError = 'unknownThenFound'; } })[cfg.bugCreate]?.();
  window.__MOCK__ = cfg;
  const calls = (window.__MOCK_CALLS__ = []);

  const DISK_FULL = 'Disk almost full: free space to keep capturing; nothing was lost.';
  // ---------- Section K copy (spec K-R3 "Final copy"; the Rust constants copy the same table) ----------
  const MAC = cfg.platform !== 'win';
  const KC = {
    len: (field, n, max) => `${field} is too long (${n} / ${max}).`,
    busy: "This run is uploading. Try again when it's done.",
    vNotRun: (p) => `No manifest.json in ${p}. This isn't an exported run folder.`,
    vNewer: 'This run was exported by a newer Testmate (manifest version 2). Update Testmate to verify it.',
    vNothing: 'manifest.json lists no files, so there is nothing to verify.',
    vCancelled: 'Verify was cancelled.',
    vUnfinished: "This export didn't finish. Export the run again.",
    vOk: (n) => `All ${n} files are unchanged since export.`,
    vBad: (n, file) => `${n} changed: ${file}`,
    notoken: 'Add your Jira token in Settings to log bugs.',
    cantfill: (project, field) => `${project} needs ${field}, which Testmate can't fill. Create the bug in Jira, then use Link existing bug.`,
    labels: (project) => `To avoid duplicate bugs, Testmate needs the Labels field on the Bug screen in ${project}. Ask your Jira admin to add it.`,
    nolink: 'Issue linking is turned off on this Jira site.',
    dup: (key) => `${key} is already linked to this step.`,
    hkCommon: (key) => `${key} is used by other apps (Copy, Paste…). Try a key like ${MAC ? '⇧⌘F2 or ⌥⇧⌘K' : 'Ctrl+Shift+F2 or Ctrl+Alt+Shift+K'}.`,
    hkNumpad: (key) => `${key} is on the number pad. Use the number keys above the letters, not the number pad.`,
    hkTaken: (key, old, works) => (!old ? `${key} is used by another app. No key was set.` : works ? `${key} is used by another app. Your key ${old} still works.` : `${key} is used by another app, so the key was not changed.`),
    hkSetBy: (action, path) => `The ${action} key is set by ${path}. Change it there.`,
    hkAltUsed: (key, action) => `${key} is already used by ${action}, so no key was changed. Clear it from ${action} first.`,
    hkTypes: (key) => `${key} types a character on your keyboard. Try another key.`,
    hkSystem: (key) => `${key} is kept by the system. Try another key.`,
    hkUsed: (key, action) => `${key} is already used by ${action}. Press another key, or clear it from ${action} first.`,
    hkDup: (a, b, key) => `${a} and ${b} had the same key (${key}). ${b} keeps it.`,
    hkMigrated: (action, key) => `Your key for ${action} (${key}) can't be used any more.`,
    noHotkeyPatch: 'Change keys in the Hotkeys list.',
    unused: (email) => `A saved token for ${email} isn't used any more.`,
    testerEmpty: "Tester can't be empty.",
    keyFormat: 'Use the format ABC-123: project key in capitals, dash, number.',
  };
  // E8: one limits table (contract "limits"); counted in Unicode scalars after trimming.
  const LIMITS = { title: 200, tester: 80, env: 200, stepText: 2000, expected: 2000, actual: 5000, reason: 1000, bugSummary: 255, bugText: 5000, search: 200 };
  const FIELD = { title: 'Title', tester: 'Tester', baseUrl: 'App base URL', build: 'Build and commit', browser: 'Browser', testAccount: 'Test account', stepText: 'Step text', expected: 'Expected result', actual: 'Actual result', reason: 'Reason', bugSummary: 'Summary', bugText: 'Description', search: 'Search' };
  /** Refuses an over-long value with the "len" text; returns the trimmed value. */
  function within(key, value, limitKey) {
    const v = typeof value === 'string' ? value.trim() : value;
    if (typeof v !== 'string') return v;
    // F19 P2-3: a bug summary counts UTF-16 units of the collapsed text.
    const n = (limitKey || key) === 'bugSummary' ? v.replace(/\s+/g, ' ').length : [...v].length;
    const max = LIMITS[limitKey || key];
    if (n > max) throw KC.len(FIELD[key] || key, n, max);
    return v;
  }
  // U8: trim, capitals, then the core rule.
  const KEY_RULE = /^[A-Z][A-Z0-9_]+-[1-9][0-9]*$/;
  const normKey = (k) => (typeof k === 'string' ? k.trim().toUpperCase() : '');
  const MOCK_SCREEN = '1512×982 @2x';
  const PNG =
    'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==';

  // ---------- pre-check ----------
  // Mirrors the real backend (P15): the rows, titles, fixes and texts of
  // crates/testmate-core/src/precheck.rs and crates/testmate-desktop/src/probes.rs,
  // 10 rows per platform (cfg.platform 'mac' | 'win').
  const WIN = cfg.platform === 'win';
  const FOLDER = WIN ? 'C:\\Users\\demo\\Testmate QA Evidence Results' : '/Users/demo/Testmate QA Evidence Results';
  const CHECK_LIST = [
    WIN
      ? { id: 'osVersion', title: 'Windows 10 version 1903 or later, or Windows 11', need: 'required', fix: { kind: 'help', article: 'supported-systems' } }
      : { id: 'osVersion', title: 'macOS 13 Ventura or later', need: 'required', fix: { kind: 'help', article: 'supported-systems' } },
    WIN
      ? { id: 'webView2Runtime', title: 'Microsoft Edge WebView2 Runtime', need: 'required', fix: { kind: 'installLatest', name: 'WebView2 Runtime (Evergreen)', url: 'https://go.microsoft.com/fwlink/p/?LinkId=2124703', silentArgs: '/silent /install', signer: 'Microsoft Corporation' } }
      : { id: 'screenRecordingPermission', title: 'Screen Recording permission', need: 'required', fix: { kind: 'openSettings', target: 'x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture' } },
    { id: 'outputFolderWritable', title: 'Results folder can be written', need: 'required', fix: { kind: 'appAction', action: 'createOutputFolder' } },
    { id: 'diskSpace', title: 'At least 100 MB free for results', need: 'recommended', fix: { kind: 'openSettings', target: WIN ? 'ms-settings:storagesense' : 'x-apple.systempreferences:com.apple.settings.Storage' } },
    { id: 'hotkeysFree', title: 'Capture hotkeys are free', need: 'recommended', fix: { kind: 'appAction', action: 'openHotkeySettings' } },
    { id: 'supportedBrowser', title: 'Chrome or Edge installed', need: { forFeature: 'apiEvidence' }, fix: { kind: 'openStore', name: 'Google Chrome', url: 'https://www.google.com/chrome/' } },
    { id: 'nativeHostRegistered', title: 'Browser connection registered', need: { forFeature: 'apiEvidence' }, fix: { kind: 'appAction', action: 'registerNativeHost' } },
    { id: 'companionExtension', title: 'Testmate browser extension', need: { forFeature: 'apiEvidence' }, fix: { kind: 'appAction', action: 'installExtension' } },
    { id: 'jiraReachable', title: 'Jira site reachable', need: { forFeature: 'jiraUpload' }, fix: { kind: 'appAction', action: 'openJiraSettings' } },
    { id: 'appUpToDate', title: 'Testmate QA Evidence is up to date', need: 'recommended', fix: { kind: 'appAction', action: 'checkForUpdates' } },
  ];
  const CHECKS = Object.fromEntries(CHECK_LIST.map((c) => [c.id, c]));
  const ok = (detail) => ({ state: 'ok', detail: detail || '' });
  const KEYS_TEXT = WIN
    ? 'Capture Ctrl+Shift+F8, Region Ctrl+Shift+F9, Result menu Ctrl+Shift+F10, Show or hide bar Ctrl+Shift+F7'
    : 'Capture ⇧⌘F8, Region ⇧⌘F9, Result menu ⇧⌘F10, Show or hide bar ⇧⌘F7';
  const KEY_ACTIONS = { F8: 'Capture', F9: 'Region', F10: 'Result menu', F7: 'Show or hide bar' };
  // Live status per check; fixes change it like the real machine would.
  const pcState = (() => {
    const s = cfg.precheck;
    const st = {
      osVersion: ok(WIN ? 'Windows 11 (build 22631)' : 'macOS 15.2'),
      screenRecordingPermission: ok('Granted'),
      webView2Runtime: ok('WebView2 131.0.2903.70'),
      outputFolderWritable: ok(FOLDER),
      diskSpace: ok('52.4 GB free'),
      hotkeysFree: ok(KEYS_TEXT),
      supportedBrowser: ok('Chrome and Edge'),
      nativeHostRegistered: ok('Registered'),
      companionExtension: ok('Connected: Chrome'),
      jiraReachable: { state: 'skipped' },
      appUpToDate: { state: 'skipped' },
    };
    if (s === 'blocking') {
      if (WIN) st.webView2Runtime = { state: 'missing', detail: 'WebView2 Runtime not found: no runtime installed' };
      else st.screenRecordingPermission = { state: 'needsAction', detail: 'Not granted yet. Fix opens System Settings; turn on Testmate QA Evidence, then restart the app.' };
    }
    if (s === 'featuresOff') {
      st.nativeHostRegistered = { state: 'needsAction', detail: 'Not registered for this copy of the app. Fix registers it for Chrome and Edge.' };
      st.companionExtension = { state: 'missing', detail: 'Not installed. Fix copies it to your home folder and shows how to load it.' };
    }
    const taken = (cfg.hotkeyConflict || []).filter((k) => KEY_ACTIONS[k]);
    if (taken.length) {
      const mod = WIN ? 'Ctrl+Shift+' : '⇧⌘';
      st.hotkeysFree = { state: 'needsAction', detail: `In use by another app: ${taken.map((k) => `${KEY_ACTIONS[k]} ${mod}${k}`).join(', ')}` };
    }
    return Object.assign(st, JSON.parse(JSON.stringify(cfg.precheckStatus || {})));
  })();
  let restartPending = false;
  const fixErrors = JSON.parse(JSON.stringify(cfg.precheckFixError || {}));

  function precheckReport() {
    if (cfg.precheckEmpty) return { platform: WIN ? 'windows' : 'macOs', os: '', rows: [], summary: { ready: false, blocking: [], featuresOff: [], advice: [] } };
    const passed = (x) => x.state === 'ok' || x.state === 'skipped';
    const rows = CHECK_LIST.map((c) => {
      let check = c;
      let status = pcState[c.id];
      let secondaryFix = null;
      if (c.id === 'screenRecordingPermission' && restartPending && status.state !== 'ok') {
        check = { ...c, fix: { kind: 'restart' } };
        status = { state: 'needsAction', detail: 'Turned it on? Restart Testmate QA Evidence to apply it. Already on in the list but still not working? Click Reset permission.' };
        secondaryFix = { label: 'Reset permission', kind: 'appAction', action: 'resetScreenPermission' };
      }
      // N1: the probe already tried to create it; the fix is another folder.
      if (c.id === 'outputFolderWritable' && !passed(status)) check = { ...c, fix: { kind: 'appAction', action: 'chooseOutputFolder' } };
      return { check, status, secondaryFix };
    });
    const summary = { ready: true, blocking: [], featuresOff: [], advice: [] };
    for (const r of rows) {
      if (passed(r.status)) continue;
      const need = r.check.need;
      if (need === 'required') summary.blocking.push(r.check.id);
      else if (need === 'recommended') summary.advice.push(r.check.id);
      else if (!summary.featuresOff.includes(need.forFeature)) summary.featuresOff.push(need.forFeature);
    }
    summary.ready = summary.blocking.length === 0;
    return { platform: WIN ? 'windows' : 'macOs', os: WIN ? 'Windows 11 (build 22631) · 64-bit' : 'macOS 15.2 · Apple silicon', rows, summary };
  }

  function chooseFolder() {
    if (cfg.pickCancel) return '';
    const dir = WIN ? 'D:\\Evidence' : '/Users/demo/Evidence';
    settings.outputDir = dir;
    pcState.outputFolderWritable = ok(dir);
    return `Reports now go to ${dir}.`;
  }

  let pcRuns = 0;
  async function precheckRun() {
    pcRuns += 1;
    if (cfg.precheckRunDelayMs) await new Promise((r) => setTimeout(r, cfg.precheckRunDelayMs));
    if (cfg.precheckRunFailAfter != null && pcRuns > cfg.precheckRunFailAfter) throw 'probe thread panicked';
    return JSON.parse(JSON.stringify(precheckReport()));
  }

  async function precheckFix({ id, secondary } = {}) {
    if (!CHECKS[id]) throw `Unknown check ${id}.`;
    if (cfg.precheckFixDelayMs) await new Promise((r) => setTimeout(r, cfg.precheckFixDelayMs));
    const err = fixErrors[id];
    if (err) {
      const msg = typeof err === 'string' ? err : err.message;
      if (typeof err === 'object' && --err.times <= 0) delete fixErrors[id];
      throw msg;
    }
    if (secondary) {
      if (id === 'screenRecordingPermission') {
        restartPending = true;
        return 'Permission reset. In System Settings turn Testmate QA Evidence on again, then come back and click Restart.';
      }
      if (id === 'outputFolderWritable') return chooseFolder();
      throw 'This check has no second action.';
    }
    switch (id) {
      case 'screenRecordingPermission':
        if (restartPending) {
          // The real app restarts and macOS then reports the grant.
          restartPending = false;
          pcState[id] = ok('Granted');
          return 'Restarting Testmate QA Evidence…';
        }
        if (pcState[id].state === 'ok') return 'Opened System Settings.';
        if (cfg.fixResolves) pcState[id] = ok('Granted');
        else restartPending = true;
        return 'Opened System Settings.';
      case 'webView2Runtime':
        pcState[id] = ok('WebView2 131.0.2903.70');
        return 'WebView2 Runtime (Evergreen) is installed. Checking again.';
      case 'outputFolderWritable':
        if (pcState[id].state === 'ok') return `${pcState[id].detail} is ready.`;
        return chooseFolder();
      case 'hotkeysFree':
        return 'Change the keys in Settings → Capture → Hotkeys.';
      case 'supportedBrowser':
        return 'Opened Google Chrome.';
      case 'nativeHostRegistered':
        pcState[id] = ok('Registered');
        return 'Registered the browser connection for Chrome and Edge.';
      case 'osVersion':
        return 'Opened the help page.';
      case 'diskSpace':
        return 'Opened the storage settings.';
      default:
        throw `Unknown fix ${CHECKS[id].fix.action || CHECKS[id].fix.kind}.`;
    }
  }

  // ---------- test case files ----------
  const TC014 = {
    caseId: 'TC-014',
    title: 'Place an order as a guest',
    jira: 'QA-1423',
    steps: [
      ['Search for wireless headphones', 'Matching products are listed with price and rating.'],
      ['Open a product and add it to the cart', 'Cart count shows 1.'],
      ['Open the cart and click Proceed to checkout', 'Delivery address page opens.'],
      ['Enter the delivery address and continue', 'Address is saved and the payment step opens.'],
      ['Pay with the test card', 'Payment succeeds.'],
    ],
  };
  const FILES = {
    tc014: { fileName: 'TC-014.csv', cases: [TC014], badRows: [] },
    badRows: {
      fileName: 'TC-bad-rows.csv',
      cases: [
        { caseId: 'TC-021', title: 'Search the Demo Store catalogue', jira: 'QA-1501', steps: [['Open the Demo Store home page', 'Home page loads.'], ['Search for wireless headphones', 'Matching products are listed.']] },
        { caseId: 'TC-022', title: 'Sign in as a returning customer', jira: '', steps: [['Open the sign-in page', 'Sign-in form is shown.'], ['Enter the test account and sign in', 'The account name shows.']] },
        { caseId: 'TC-023', title: 'Subscribe to the newsletter', jira: '', steps: [['Scroll to the page footer', 'Newsletter box is visible.'], ['Enter an email address and subscribe', 'A confirmation message is shown.']] },
      ],
      badRows: [
        { row: 4, reason: 'no step text' },
        { row: 7, reason: 'duplicate case ID TC-021' },
      ],
    },
    xss: {
      fileName: 'xss.csv',
      cases: [
        {
          caseId: 'TC-666',
          title: '<img src=x onerror=window.__pwned=1>',
          jira: '',
          steps: [['<img src=y onerror=window.__pwned=2>', '<b>bold?</b>']],
        },
      ],
      badRows: [{ row: 3, reason: '<img src=z onerror=window.__pwned=3>' }],
    },
    notes: {
      fileName: 'TC-notes.md',
      cases: [TC014, { ...TC014, caseId: 'TC-014 (2)' }],
      badRows: [{ row: 9, reason: 'Heading has no steps' }],
      notes: [{ row: 0, text: 'Read sheet "Cases". Hidden sheets are skipped.' }, { row: 7, text: 'Case ID TC-014 is used again; loaded as "TC-014 (2)".' }],
      ignoredLines: 4,
    },
    longIds: {
      fileName: 'TC-long.csv',
      cases: [
        { caseId: 'CHECKOUT-REGRESSION-SUITE-2026-12-GUEST-ORDER-WITH-COUPON-0001', title: 'Place an order as a guest with https://demo.store.test/checkout/very/long/path?coupon=WELCOME10&campaign=winter', jira: '', steps: TC014.steps },
        { caseId: 'TC-2', title: 'Short one', jira: '', steps: TC014.steps.slice(0, 2) },
      ],
      badRows: [],
    },
    empty: { fileName: 'empty.csv', cases: [], badRows: [] },
    manyBad: {
      fileName: 'TC-many-bad.csv',
      cases: [TC014],
      badRows: Array.from({ length: 40 }, (_, i) => ({ row: i + 8, reason: 'No step text' })),
    },
  };
  // import_open errors: the shape of crates/testmate-desktop/src/session.rs ImportError over IPC.
  const IMPORT_ERRORS = {
    missingColumn: {
      code: 'missingColumn',
      message: 'TC-names.csv: no Title column. Found: ID, Name, Do this, Expected. Rename one header to Title (or Test Case or Scenario) and open the file again.',
      details: { missing: 'Title', required: ['Title', 'Step'], found: ['ID', 'Name', 'Do this', 'Expected'], sheet: null, sheets: [] },
    },
    missingColumnSheets: {
      code: 'missingColumn',
      message: 'suite.xlsx: no sheet has a Title column. Sheets checked: "Cover" (Demo Store regression suite); "Cases" (Case, Name, Action). Rename one header to Title (or Test Case or Scenario) and open the file again.',
      details: { missing: 'Title', required: ['Title', 'Step'], found: ['Demo Store regression suite'], sheet: 'Cover', sheets: [{ name: 'Cover', found: ['Demo Store regression suite'] }, { name: 'Cases', found: ['Case', 'Name', 'Action'] }] },
    },
    legacyXls: { code: 'legacyXls', message: 'This is an old .xls workbook. Open it in Excel, choose File → Save As → Excel Workbook (.xlsx), and open the new file.', details: null },
  };
  let loaded = null;

  // ---------- run ----------
  let run = null;
  let shareOverride = null; // run id of "Show Testmate in screen shares (this run)"
  let seq = 0;
  let exportVersion = 0;
  let pendingExport = null; // an export waiting for the E3 trash answer
  let lastExport = null; // the last finished export's names (open_output docx / pdf, F14-7)
  const earlierRuns = {}; // runs a retest repeats, by runId (retest_info, "Earlier run" images)
  let firstExportOverall = null;
  let verifyCancelled = false; // verify_cancel (F15-20)
  // F09-1: the mark Undo can take back ({ stepId, status, seq, prev, created, change }).
  let lastMark = null;
  let markSeq = 0;
  const STALE_MARK = 'The step changed; nothing was marked.';
  // F05 P2-3: a Jira cell as the real import cleans it (browse link, "QA 1423", lower case).
  function cellKey(v) {
    let t = String(v || '').trim();
    const i = t.toLowerCase().lastIndexOf('/browse/');
    if (i >= 0) t = t.slice(i + 8);
    t = t.split(/[?#/]/)[0].trim().toUpperCase().replace(/^([A-Z][A-Z0-9_]+) (\d+)$/, '$1-$2');
    return /^[A-Z][A-Z0-9_]+-[1-9][0-9]*$/.test(t) ? t : '';
  }
  // F1: the backend formats every display time; the UI shows them as given.
  const T = (h, m, sec) => {
    const mm = String(m).padStart(2, '0') + (sec === undefined ? '' : ':' + String(sec).padStart(2, '0'));
    if (cfg.timeStyle === '12h') return `${((h + 11) % 12) + 1}:${mm} ${h < 12 ? 'AM' : 'PM'} IST`;
    return `${String(h).padStart(2, '0')}:${mm} IST`;
  };
  window.__MOCK_T__ = T;
  const recent = cfg.pastRuns
    ? [
        { runId: 'past-1', caseId: 'TC-010', title: 'Sign up with email', startedAt: `17 Dec 2026, ${T(16, 20)}`, state: 'exported', overall: 'passed', steps: 4, screenshots: 6, reports: 1, jira: { issueKey: 'QA-1388', state: 'uploaded' } },
        cfg.jiraQueued
          ? { runId: 'past-2', caseId: 'TC-011', title: 'Reset the password', startedAt: `17 Dec 2026, ${T(9, 5)}`, state: 'exported', overall: 'failed', steps: 3, screenshots: 2, reports: 1, jira: { issueKey: 'QA-1399', state: 'queued' } }
          : { runId: 'past-2', caseId: 'TC-011', title: 'Reset the password', startedAt: `17 Dec 2026, ${T(9, 5)}`, state: 'ended', overall: 'failed', steps: 3, screenshots: 2, reports: 0, jira: { issueKey: '', state: 'none' } },
      ]
    : [];
  for (const r of recent) {
    r.exportFolder = r.state === 'exported' ? `/Users/demo/Testmate QA Evidence Results/2026-12-17/${r.caseId}` : null;
    r.reportFiles = r.state === 'exported' ? 2 * (r.reports || 0) : 0;
  }
  for (let k = 0; k < (cfg.olderRuns || 0); k++) {
    const d = 16 - Math.floor(k / 4);
    recent.push({ runId: `old-${k + 1}`, caseId: `TC-${100 + k}`, title: `Older run ${k + 1}`, startedAt: `${d} Dec 2026, ${T(9 + (k % 8), 15)}`, state: 'ended', overall: k % 3 ? 'passed' : 'failed', steps: 3, screenshots: 3, reports: 0, exportFolder: null, reportFiles: 0, jira: { issueKey: '', state: 'none' } });
  }
  // crashedRun: the app quit mid-run; the store still has an active run (Home offers Resume).
  if (cfg.crashedRun) recent.unshift({ runId: 'past-0', caseId: 'TC-014', title: 'Place an order as a guest', startedAt: `19 Dec 2026, ${T(8, 30)}`, state: 'active', overall: null, steps: 5, screenshots: 2, reports: 0, cursor: 2, lastSavedAt: T(8, 47), jira: { issueKey: '', state: 'none' } });
  // F12-1: a run whose save file is damaged stays listed (session.rs damaged_row).
  if (cfg.damagedRun) recent.push({ runId: 'dmg-1', caseId: '', title: '', startedAt: `18 Dec 2026, ${T(11, 2)}`, state: 'damaged', overall: null, steps: 0, screenshots: 3, reports: 0, cursor: 0, lastSavedAt: '', exportFolder: null, reportFiles: 0, jira: { issueKey: '', state: 'none' } });
  // J2 / J-R1 4: the upload queue (<app data>/jira-queue.json in the real app).
  const QUEUE_REASON = {
    queued: "Can't reach https://demo.atlassian.net: no network.",
    needsCheck: 'The run was exported again: check it before upload.',
    reconnect: 'Jira refused the token (401): reconnect in Settings → Jira.',
    needsAction: "Issue QA-1399 not found or you can't see it",
    stopped: 'Upload stopped. 1 of 2 files is on QA-1399; no comment was added. Retry now sends the rest.',
  };
  // F17 P2-1: queue items remember the site they were checked for.
  const qSite = cfg.jiraQueuedSite === 'other' ? 'https://old.atlassian.net' : null;
  const qState = cfg.jiraQueued === true ? 'queued' : cfg.jiraQueued;
  const jiraQueue = cfg.pastRuns && qState
    ? [{ runId: 'past-2', title: 'Reset the password', issueKey: 'QA-1399', reason: QUEUE_REASON[qState], since: `17 Dec 2026, ${T(9, 40)}`, state: qState, kind: 'run', siteUrl: qSite }]
    : [];
  // bugQueued: a Bug item waits for step 1 of past-2 (K-R2 13).
  if (cfg.bugQueued && cfg.pastRuns) jiraQueue.push({ runId: 'past-2', title: 'Reset the password', issueKey: 'QA-1399', reason: "Can't reach Jira: no network.", since: `17 Dec 2026, ${T(9, 45)}`, state: 'queued', kind: 'bug', stepId: 'BUGSTEP', bugUuid: 'bug-queued-1', step: 2, siteUrl: qSite });
  // Like Rust QueueView: site / nowSite hosts, otherSite computed, never stored.
  const host = (u) => String(u || '').replace(/^https?:\/\//, '').replace(/\/$/, '');
  function queueOut() {
    return jiraQueue.map((q) => {
      const other = q.siteUrl && q.siteUrl !== settings.jiraSite;
      const o = Object.assign({}, q, { site: host(q.siteUrl || settings.jiraSite), nowSite: host(settings.jiraSite) });
      if (other) Object.assign(o, { state: 'otherSite', reason: `Was for ${host(q.siteUrl)} (${settings.jiraEmail}). Jira is now set to ${host(settings.jiraSite)} (${settings.jiraEmail}). Nothing is sent until you choose.` });
      delete o.siteUrl;
      return o;
    });
  }
  // Images of past runs, so jira_retry can show the privacy check for them.
  const PAST_IMAGES = {
    'past-2': [
      { evidenceId: 'past-2-ev-1', fig: 'Fig 1.1', thumbId: 'past-2-ev-1' },
      { evidenceId: 'past-2-ev-2', fig: 'Fig 2.1', thumbId: 'past-2-ev-2' },
    ],
  };
  function recentList() {
    if (run) {
      const r = recent.find((x) => x.runId === run.runId);
      if (r) Object.assign(r, { steps: run.steps.length, screenshots: imageCount(), reports: exportVersion });
    }
    return JSON.parse(JSON.stringify(recent.slice(0, 10).map(rowOut)));
  }
  const rowOut = (r) => Object.assign({}, r, { busy: !!(cfg.busy && run && r.runId === run.runId) || r.runId === cfg.busyRun });
  const uid = (p) => `${p}-${++seq}`;

  function overall(steps) {
    const s = steps.map((x) => x.status);
    if (s.includes('fail')) return 'failed';
    if (s.includes('blocked')) return 'blocked';
    if (s.includes('notRun')) return 'incomplete';
    if (!s.includes('pass')) return 'incomplete';
    return 'passed';
  }

  function makeStep(text, expected) {
    return { id: uid('step'), text, expected: expected || '', data: '', status: 'notRun', actual: '', reason: '', blockedCategory: null, severity: null, attempts: 1, images: [], editedInReview: false, nameEdited: false, originalText: '', changes: [], apiCalls: [], consoleFile: null, bugs: [], draft: null };
  }

  // F04 P2-2: only the explicit empty slot (cursor == steps.length) adds a step.
  function needsStepForCapture() {
    return !!run.quick && !run.steps[run.cursor];
  }
  const norm = (v) => (typeof v === 'string' ? v.trim() : '');
  const sameResult = (st, status, actual, reason, category, severity) =>
    st.status !== 'notRun' && st.status === status && norm(st.actual) === norm(status === 'pass' && !actual ? '' : actual) && norm(st.reason) === norm(reason) && (st.blockedCategory || null) === (status === 'blocked' ? category || null : null)
    && (st.severity || null) === (status === 'fail' ? severity || null : null);
  const SEVERITIES = ['critical', 'major', 'minor', 'trivial'];
  // F09 P2-1: a mark on a step that has a result changes it in place ("Changed during run").
  function markStep(st, status, actual, reason, category, severity) {
    const i = run.steps.indexOf(st);
    const prev = { status: st.status, actual: st.actual, reason: st.reason, blockedCategory: st.blockedCategory, severity: st.severity, draft: st.draft };
    const change = st.status !== 'notRun';
    if (change) st.changes.push({ at: T(14, 33 + st.changes.length), from: st.status, to: status, source: 'run', was: st.actual || st.reason || '', reason: '' });
    Object.assign(st, { status, actual: (actual || '').trim(), reason: (reason || '').trim(), blockedCategory: status === 'blocked' ? category : null, severity: status === 'fail' ? severity || null : null, draft: null });
    lastMark = { stepId: st.id, status, seq: ++markSeq, prev, change };
    if (run.quick && i === run.steps.length - 1 && run.cursor === i) run.cursor = run.steps.length;
  }
  function advanceTarget(i) {
    for (let k = i + 1; k < run.steps.length; k++) if (run.steps[k].status === 'notRun') return k;
    return run.quick && i === run.steps.length - 1 ? run.steps.length : null;
  }
  function overallNow() {
    const o = run.override;
    if (o && !(o.result === 'passed' && run.steps.some((s) => s.status === 'fail'))) return o.result;
    return overall(run.steps);
  }

  const imageCount = () => run.steps.reduce((n, s) => n + s.images.length, 0);
  // session.rs image_path: the open run's images, else those of the run it retests (read only).
  const hasImage = (id) => [run, run && earlierRuns[run.retestOf]].some((r) => r && r.steps.some((s) => s.images.some((i) => i.evidenceId === id)))
    || !!run?.trash?.some((t) => t.kind === 'image' && t.id === id); // a removed image keeps its file (Removed thumbnail, F13-13)
  // F13-13: Removed labels as session.rs builds them: a deleted step by its name, an image by its step's number now.
  const removedStepLabel = (text) => (norm(text) ? `Step: ${norm(text)}` : 'Step with no name');
  const removedRows = () => (run.removed || []).flatMap((r) => {
    if (r.kind !== 'image') return [{ kind: r.kind, id: r.id, label: r.label, at: r.at }];
    const t = run.trash.find((x) => x.kind === 'image' && x.id === r.id);
    const n = run.steps.findIndex((x) => x.id === t?.step) + 1;
    return n ? [{ kind: r.kind, id: r.id, label: `Step ${n} image · ${t.time}`, at: r.at }] : [];
  });

  function view() {
    if (!run) return null;
    const steps = run.steps.map((st, i) => ({
      ...st,
      number: i + 1,
      images: st.images.map((im, k) => ({ evidenceId: im.evidenceId, fig: `Fig ${i + 1}.${k + 1}`, caption: `Fig ${i + 1}.${k + 1} · ${T(14, 5, k)}`, byAgent: im.byAgent || null })),
      // Section L: AgentMark, and who added the step or wrote the note (ipc-contract "Section L").
      agent: st.agent ? { client: Object.assign({}, st.agent.client), confirmed: !!st.agent.confirmed, rejected: !!st.agent.rejected } : null,
      addedBy: st.addedBy || null,
      note: st.note || '',
      noteBy: st.noteBy || null,
    }));
    const active = run.state === 'active';
    const cursor = run.quick && active && needsStepForCapture() ? run.steps.length : Math.min(run.cursor, Math.max(0, run.steps.length - 1));
    return {
      runId: run.runId,
      quick: run.quick,
      caseId: run.caseId,
      title: run.title,
      tester: run.tester,
      env: run.env,
      jiraKey: run.jiraKey,
      retestOf: run.retestOf,
      cursor,
      steps,
      state: run.state,
      overall: overallNow(),
      overallRule: overall(run.steps),
      overallAtEnd: run.overallAtEnd || null,
      overrideResult: run.override && overallNow() === run.override.result ? run.override.result : null,
      overrideReason: run.override && overallNow() === run.override.result ? run.override.reason : '',
      overrideNotice: run.override && overallNow() !== run.override.result
        ? `The override to ${run.override.result.replace(/^./, (c) => c.toUpperCase())} no longer applies: step ${run.steps.findIndex((s) => s.status === 'fail') + 1} is Fail.`
        : null,
      lastMark: active && lastMark && run.steps.some((s) => s.id === lastMark.stepId)
        ? { stepId: lastMark.stepId, number: run.steps.findIndex((s) => s.id === lastMark.stepId) + 1, status: lastMark.status, seq: lastMark.seq }
        : null,
      capturedUnmarked: run.steps.filter((s) => s.status === 'notRun' && s.images.length > 0).length,
      canFinish: active && !(run.quick && imageCount() === 0),
      imageCount: imageCount(),
      notice: run.notice || null,
      exportedVersion: exportVersion || null,
      changedSinceExport: !!exportVersion && !!run.changedSinceExport,
      // Section K: removed items (E6), edited since export, an upload or export running (E14).
      removed: removedRows(),
      editedSinceExport: !!exportVersion && !!run.changedSinceExport,
      busy: !!cfg.busy,
      reopenedAt: (run.reopenedAt || []).slice(),
      activity: agRows(), // Section L FD-23: newest first, merged ×k
      // G2: steps with a result but no screenshot.
      stepsWithoutEvidence: steps
        .filter((st) => ['pass', 'fail', 'blocked'].includes(st.status) && st.images.length === 0)
        .map((st) => ({ number: st.number, text: st.text, status: st.status })),
    };
  }

  const need = () => {
    if (!run) throw 'No run is open.';
  };
  const needActive = () => {
    need();
    if (run.state !== 'active') throw 'The run has ended.';
  };
  const stepById = (id) => {
    const st = run.steps.find((s) => s.id === id);
    if (!st) throw 'No such step.';
    return st;
  };
  function reopen() {
    if (run.state === 'active') return;
    run.state = 'active';
    run.reopenedAt.push(T(14, 32 + run.reopenedAt.length));
  }
  const nonEmpty = (v) => typeof v === 'string' && v.trim() !== '';
  function checkStatus(status, actual, reason, category) {
    if (status === 'notRun') throw 'Not run cannot be set by hand.';
    if (!['pass', 'fail', 'blocked', 'skipped'].includes(status)) throw `unknown status ${status}`;
    if (status === 'fail' && !nonEmpty(actual)) throw 'Fail needs an actual result.';
    if (status === 'blocked' && !nonEmpty(actual)) throw 'Blocked needs an actual result.';
    if (status === 'blocked' && !['environment', 'testData', 'otpCaptcha', 'thirdParty', 'other'].includes(category)) throw 'Blocked needs a reason category.';
    if (status === 'skipped' && !nonEmpty(reason)) throw 'Skipped needs a reason.';
    if (status !== 'pass') within('actual', actual);
    within('reason', reason);
  }
  // E14: while an upload or export of the open run is running, edits are refused.
  const notBusy = () => {
    if (cfg.busy) throw KC.busy;
  };

  let lastSetup = null; // tester and env of the last run_start (U1)
  // U13: seeded past runs, so Review can open them.
  const PAST_RUNS = {
    'past-0': { caseId: 'TC-014', title: 'Place an order as a guest', jiraKey: 'QA-1423', active: true, cursor: 2,
      steps: [['Search for wireless headphones', 'pass'], ['Open a product and add it to the cart', 'fail'], ['Open the cart and click Proceed to checkout', 'notRun'], ['Enter the delivery address and continue', 'notRun'], ['Pay with the test card', 'notRun']] },
    'past-1': { caseId: 'TC-010', title: 'Sign up with email', jiraKey: 'QA-1388', steps: [['Open the sign-up page', 'pass'], ['Enter an email and a password', 'pass'], ['Confirm the email', 'pass'], ['Sign in', 'pass']] },
    'past-2': { caseId: 'TC-011', title: 'Reset the password', jiraKey: 'QA-1399', steps: [['Open Forgot password', 'pass'], ['Request the reset email', 'fail'], ['Set a new password', 'notRun']] },
  };
  const shelved = {}; // runs left with go_home, by runId
  function openPast(runId) {
    const p = PAST_RUNS[runId];
    const r = recent.find((x) => x.runId === runId);
    if (!r) return;
    run = {
      runId, quick: false, caseId: p.caseId, title: p.title, tester: cfg.tester, env: { baseUrl: '', build: '', browser: '', testAccount: '' },
      jiraKey: p.jiraKey, retestOf: null, cursor: p.cursor || 0, state: p.active ? 'active' : 'ended', reopenedAt: [], removed: [], trash: [], changedSinceExport: false,
      steps: p.steps.map(([t, status]) => Object.assign(makeStep(t), { status, actual: status === 'fail' ? 'No email arrived.' : '' })),
    };
    exportVersion = r.reports || 0;
    firstExportOverall = r.overall;
    // F12: the restore notice of a crashed run, with a kept draft on step 2 (session.rs restore_notice).
    if (runId === 'past-0' && cfg.crashedNotice) {
      run.steps[1].draft = { status: 'fail', text: 'Total shows 0 after adding the item', category: null };
      run.notice = 'Run restored after an unexpected close. 1 change could not be read and was skipped; everything else is back. Your unsaved note on step 2 is kept.';
    }
    for (const q of jiraQueue) {
      if (q.runId !== runId || q.stepId !== 'BUGSTEP') continue;
      q.stepId = run.steps[0].id;
      run.steps[0].bugs = [{ key: '', summary: 'Reset email never arrives', status: '', created: false, at: T(9, 45), queued: true, bugUuid: q.bugUuid }];
      bugDrafts[q.stepId] = { bugUuid: q.bugUuid, pending: 'none', tries: 1, text: 'Waited 5 minutes.', fieldValues: {} };
    }
  }

  function newRun(fields) {
    run = Object.assign(
      { runId: uid('run'), quick: false, caseId: '', title: '', tester: cfg.tester, env: { baseUrl: '', build: '', browser: '', testAccount: '' }, jiraKey: '', retestOf: null, cursor: 0, steps: [], state: 'active' },
      fields,
    );
    exportVersion = 0;
    firstExportOverall = null;
    run.changedSinceExport = false;
    run.reopenedAt = [];
    run.removed = [];
    run.trash = []; // removed items kept for Restore: { kind, id, label, at, step?, index?, data }
    for (const [n, bugs] of Object.entries(cfg.stepBugs || {})) if (run.steps[n - 1]) run.steps[n - 1].bugs = JSON.parse(JSON.stringify(bugs));
    recent.unshift({ runId: run.runId, caseId: run.caseId, title: run.title, startedAt: `18 Dec 2026, ${T(14, 5)}`, state: 'active', overall: null, steps: 0, screenshots: 0, reports: 0, retestOf: run.retestOf || null, jira: { issueKey: run.jiraKey || '', state: 'none' } });
    return view();
  }

  const H = {
    app_state: () => ({ firstLaunch: cfg.firstLaunch, requiredFailing: !precheckReport().summary.ready, tester: cfg.tester, recentRuns: recentList(), totalRuns: recent.length, trashName: cfg.platform === 'win' ? 'Recycle Bin' : 'Trash' }),
    // F02-4: every run on disk (commands/run.rs runs_all), newest first.
    runs_all: () => { recentList(); return JSON.parse(JSON.stringify(recent.map(rowOut))); },
    precheck_run: () => precheckRun(),
    precheck_fix: (args) => precheckFix(args),
    precheck_passed: () => {
      cfg.firstLaunch = false;
      return null;
    },
    import_open: ({ mapping } = {}) => {
      if (mapping) {
        // EC-2.04: the last picked file again, with the tester's Title and Step headers.
        const e = IMPORT_ERRORS[cfg.importError];
        if (!e) throw 'Open the test case file again.';
        const heads = e.details.sheets.length ? (e.details.sheets.find((x) => x.name === mapping.sheet) || {}).found || [] : e.details.found;
        const norm = (h) => String(h).toLowerCase().replace(/[_-]/g, ' ').split(/\s+/).filter(Boolean).join(' ').replace(/[*: ]+$/, '');
        const has = (n) => heads.some((h) => norm(h) === norm(n));
        if (!has(mapping.title) || !has(mapping.step)) throw { ...e, details: { ...e.details, missing: has(mapping.title) ? 'Step' : 'Title' } };
        loaded = { fileName: e.message.split(':')[0], cases: [{ ...TC014, caseId: 'TC-1', title: 'Login works' }], badRows: [] };
        return { fileName: loaded.fileName, cases: loaded.cases.map((c) => ({ caseId: c.caseId, title: c.title, steps: c.steps.length, jiraKey: cellKey(c.jira) })), badRows: [], notes: [], ignoredLines: 0 };
      }
      if (cfg.importView === 'cancel') return null;
      if (cfg.importError) throw IMPORT_ERRORS[cfg.importError];
      loaded = FILES[cfg.importView] || FILES.tc014;
      // J5: a testmate.yml next to the case file; trusted null = not asked yet.
      if (cfg.projectConfig && !project) {
        const trusted = { untrusted: null, trusted: true, ignored: false }[cfg.projectConfig];
        project = {
          path: PROJECT_PATH, trusted: trusted === undefined ? null : trusted,
          // Rust sends Settings labels for keys a project may not set (F20-7); typos as typed.
          ignoredKeys: cfg.projectError ? [] : ['Tester name', 'Jira site', 'Hotkeys'],
          unknownKeys: (cfg.projectUnknownKeys || []).slice(), contents: cfg.projectError ? '' : PROJECT_CONTENTS,
          changes: cfg.projectError ? [] : JSON.parse(JSON.stringify(cfg.projectChanges || PROJECT_CHANGES)),
          error: cfg.projectError || null, loadId: 0,
        };
      }
      if (project) project.loadId += 1;
      // F05 P2-3: Jira cells are cleaned; a bad one is dropped with a note.
      const keyNotes = loaded.cases
        .filter((c) => norm(c.jira) && !cellKey(c.jira))
        .map((c) => ({ row: 0, text: `${c.caseId}: Jira key "${norm(c.jira)}" is not in the ABC-123 format; ignored.` }));
      return { fileName: loaded.fileName, cases: loaded.cases.map((c) => ({ caseId: c.caseId, title: c.title, steps: c.steps.length, jiraKey: cellKey(c.jira) })), badRows: loaded.badRows, notes: (loaded.notes || []).concat(keyNotes), ignoredLines: loaded.ignoredLines || 0 };
    },
    samples_open: () => '/Users/demo/Testmate QA Evidence Results/samples',
    run_start: (args) => {
      let { caseId = null, tester, env, jiraKey, title } = args || {};
      // F05 P2-1: a sent key replaces the file's; "" means no key. Not sent = the file's.
      const sent = jiraKey !== undefined && jiraKey !== null;
      jiraKey = normKey(jiraKey);
      if (jiraKey && !KEY_RULE.test(jiraKey)) throw 'Use the format ABC-123 for the Jira key: project key, dash, number.';
      // U11 / E8: trimmed, whitespace-only counts as empty, over-long refused.
      if (typeof tester === 'string' && !tester.trim()) throw KC.testerEmpty;
      tester = within('tester', tester);
      title = within('title', title);
      for (const k of ['baseUrl', 'build', 'browser', 'testAccount', 'screen', 'locale', 'environment']) if (env && env[k] !== undefined) env[k] = within(k, env[k], 'env');
      // F05-13: screen and locale are filled in by the app when the UI sends none.
      const fullEnv = Object.assign({ baseUrl: '', build: '', browser: '', testAccount: '', screen: '', locale: '', environment: '' }, env || {});
      if (!fullEnv.screen) fullEnv.screen = MOCK_SCREEN;
      if (!fullEnv.locale) fullEnv.locale = 'en-US';
      const base = { tester: tester || cfg.tester, env: fullEnv, jiraKey: jiraKey || '' };
      lastSetup = { tester: base.tester, env: Object.assign({}, base.env), file: caseId === null ? null : loaded && loaded.fileName };
      if (caseId === null) return newRun({ ...base, quick: true, caseId: '', title: (title && title.trim()) || `Quick run ${T(14, 5).replace(/ IST$/, '')}` });
      if (!loaded) throw 'No test case file is loaded.';
      const c = loaded.cases.find((x) => x.caseId === caseId);
      if (!c) throw `There is no case "${caseId}" in the file.`;
      return newRun({ ...base, caseId: c.caseId, title: c.title, jiraKey: sent ? jiraKey || '' : cellKey(c.jira), steps: c.steps.map(([t, e]) => makeStep(t, e)) });
    },
    // F12-3: OK on the restore notice; later views carry none.
    run_notice_dismiss: ({ runId }) => {
      if (run && run.runId === runId) run.notice = null;
      return null;
    },
    // F12-1: Show folder on a damaged row.
    run_show_folder: ({ runId }) => {
      if (!recent.some((r) => r.runId === runId)) throw 'That run was not found.';
      return null;
    },
    run_resume: ({ runId }) => {
      if (runId === 'dmg-1') throw "This run can't be opened: its save file is damaged. Use Show folder to see its screenshots.";
      // U13: the seeded past runs can be opened in Review too.
      if ((!run || run.runId !== runId) && shelved[runId]) ({ run, exportVersion } = shelved[runId]);
      if ((!run || run.runId !== runId) && PAST_RUNS[runId]) openPast(runId);
      if (!run || run.runId !== runId) throw 'That run was not found.';
      return view();
    },
    // U1 + F05-2 / F20 precedence: tester = Settings, else the last run; base URL, browser and
    // environment = the last run of the same file, else a trusted testmate.yml run: block, else
    // the --config run: block (cfg.projectRun / cfg.cliRun), else empty. caseId and requestId echo (F05-6).
    run_setup_defaults: ({ caseId, quick, requestId } = {}) => {
      const c = caseId && loaded ? loaded.cases.find((x) => x.caseId === caseId) : null;
      if (caseId && !c) throw `There is no case "${caseId}" in the file.`;
      const isQuick = quick !== undefined ? !!quick : !caseId && !loaded;
      const file = isQuick ? null : loaded && loaded.fileName;
      const same = lastSetup && lastSetup.file === file ? lastSetup.env : null;
      // F20-5: a Quick run never takes a project file's run: defaults.
      const proj = !isQuick && project && project.trusted === true ? cfg.projectRun || {} : {};
      const conf = cfg.cliRun || {};
      const sources = {};
      const pick = (k) => {
        for (const [src, v] of [['lastRun', same && same[k]], ['project', proj[k]], ['config', conf[k]]]) {
          if (norm(v)) { sources[k] = src; return norm(v); }
        }
        return '';
      };
      const env = { baseUrl: pick('baseUrl'), build: '', browser: pick('browser'), testAccount: '', screen: MOCK_SCREEN, locale: 'en-US', environment: pick('environment') };
      let tester = norm(settings.tester);
      if (tester) sources.tester = 'settings';
      else if (lastSetup && norm(lastSetup.tester)) { tester = lastSetup.tester; sources.tester = 'lastRun'; }
      else tester = cfg.tester; // the real backend leaves it "" and the UI uses the OS user
      const sourceLabels = {};
      for (const [k, src] of Object.entries(sources)) {
        if (src === 'project') sourceLabels[k] = `From ${(cfg.projectRun && cfg.projectRun.file) || 'testmate.yml'}`;
        if (src === 'config') sourceLabels[k] = `From ${(cfg.cliRun && cfg.cliRun.file) || '--config'}`;
      }
      return { title: c ? c.title : '', jiraKey: c ? cellKey(c.jira) : '', tester, env, sources, sourceLabels, os: 'macOS 15.2', caseId: caseId || null, requestId: requestId === undefined ? null : requestId };
    },
    limits: () => Object.assign({}, LIMITS),
    // U3: a typed note kept per step and status until the status is saved.
    draft_save: ({ stepId, status, text, category } = {}) => {
      need();
      if (cfg.draftError) throw cfg.draftError;
      const st = stepById(stepId);
      if (!['fail', 'blocked', 'skipped'].includes(status)) throw `unknown status ${status}`;
      st.draft = typeof text === 'string' && text.trim() === '' && !category ? null : { status, text: text || '', category: category || null };
      return null;
    },
    run_view: () => view(),
    run_capture: ({ mode } = {}) => {
      needActive();
      // captureMode "ask" with no mode: Rust emits capture-ask and captures nothing (the bar asks).
      if (mode === undefined && settings.captureMode === 'ask') { emit('capture-ask', {}); return null; }
      if (mode !== undefined && !['full', 'region'].includes(mode)) throw `unknown capture mode ${mode}`;
      // Rust decide(): no mode follows Settings, so "Selected region" is a region too (F08-9).
      const asRegion = mode === 'region' || (mode === undefined && settings.captureMode === 'region');
      if (asRegion && cfg.regionCancel) return null;
      if (cfg.captureError) throw cfg.captureError;
      if (cfg.diskFull) throw DISK_FULL;
      if (needsStepForCapture()) {
        // F04-1 / P2-2: an unnamed step at the end ("Step N" is display only).
        run.steps.push(makeStep(''));
        run.cursor = run.steps.length - 1;
      }
      const st = run.steps[run.cursor];
      if (!st) throw 'No such step.';
      const prev = st.images[st.images.length - 1];
      st.images.push({ evidenceId: uid('ev') });
      const duplicateOf = cfg.duplicateCaptures && prev ? prev.evidenceId : null;
      st.images[st.images.length - 1].mode = asRegion ? 'region' : 'full';
      const evidenceId = st.images[st.images.length - 1].evidenceId;
      const mostlyBlack = !!cfg.blackCapture;
      const toast = mostlyBlack
        ? 'This screenshot is almost all black. Protected video (Netflix, Prime Video) and some apps block screenshots.'
        : duplicateOf
          ? 'Same as the previous screenshot'
          : `Saved Fig ${run.cursor + 1}.${st.images.length}`;
      return { run: view(), toast, warning: cfg.captureWarning || null, evidenceId, duplicateOf, mostlyBlack };
    },
    // Spec B: correct a status in Review (active or ended); attempts unchanged.
    // F13: the same status and text logs nothing (markUnchanged); leaving Fail, Blocked or Not run
    // for Pass or Skipped needs reviewReason (a Skipped reason counts); the change keeps was + reason.
    review_set_status: ({ stepId, status, actual, reason, category, reviewReason }) => {
      need();
      notBusy();
      const st = stepById(stepId);
      checkStatus(status, actual, reason, category);
      if (sameResult(st, status, actual, reason, category)) return Object.assign(view(), { markUnchanged: true });
      const why = norm(reviewReason);
      within('reason', why);
      if (['fail', 'blocked', 'notRun'].includes(st.status) && ['pass', 'skipped'].includes(status) && !why && !(status === 'skipped' && norm(reason))) {
        throw 'Say why the result changed: a reason is needed when a Fail, Blocked or Not run step becomes Pass or Skipped.';
      }
      lastMark = null;
      st.draft = null; // saving the status clears the draft (U3)
      st.changes.push({ at: T(14, 40 + st.changes.length), from: st.status, to: status, source: 'review', was: st.actual || st.reason || '', reason: why });
      Object.assign(st, { status, actual: status === 'pass' ? '' : actual || '', reason: reason || '', blockedCategory: status === 'blocked' ? category : null, severity: status === 'fail' ? st.severity : null, editedInReview: true });
      run.changedSinceExport = true;
      return view();
    },
    // EC-7.03: set or clear the overall result in Review with a reason.
    run_override: ({ result = null, reason = '' } = {}) => {
      need();
      notBusy();
      if (run.state === 'active') throw 'the run is still active';
      if (result === null) { run.override = null; return view(); }
      if (!['passed', 'failed', 'blocked', 'incomplete'].includes(result)) throw `unknown result ${result}`;
      if (!norm(reason)) throw 'Say why you are setting the overall result.';
      within('reason', reason);
      const f = run.steps.findIndex((s) => s.status === 'fail');
      if (result === 'passed' && f >= 0) throw `The overall result can't be Passed while step ${f + 1} is Fail.`;
      run.override = { result, reason: norm(reason) };
      run.changedSinceExport = true;
      return view();
    },
    // Spec A/B: rename a step (Review, or the Quick-run inline field).
    step_edit: ({ stepId, text }) => {
      need();
      notBusy();
      const st = stepById(stepId);
      let t = within('stepText', text);
      if (typeof t !== 'string') t = '';
      t = t.trim();
      // F04-1: an empty name leaves a Quick-run step unnamed; a planned step needs a name.
      if (!t && !run.quick) throw 'Type the step name.';
      if (t !== st.text) {
        // run.rs: naming a step still being tested is authoring; renaming a done step is a correction.
        if (run.state !== 'active' || st.status !== 'notRun') {
          if (!st.nameEdited && norm(st.text)) st.originalText = st.text; // F13 P2-3
          st.nameEdited = true;
          st.editedInReview = true;
          run.changedSinceExport = true;
        }
        st.text = t;
      }
      return view();
    },
    // F09: a re-mark changes the result in place; the same result again records nothing
    // (markUnchanged); expectStatus guards a stale view; advance moves to the next Not run step.
    run_set_status: ({ stepId, status, actual, reason, category, expectStatus, advance, severity }) => {
      needActive();
      const st = stepById(stepId);
      checkStatus(status, actual, reason, category);
      // F10-16 (Rust parse_severity): "" or none = no severity; an unknown word is refused.
      if (severity !== undefined && severity !== null && severity !== '' && !SEVERITIES.includes(severity)) throw `unknown severity ${severity}`;
      if (sameResult(st, status, actual, reason, category, severity)) return Object.assign(view(), { markUnchanged: true });
      if (expectStatus !== undefined && expectStatus !== null && expectStatus !== st.status) throw STALE_MARK;
      markStep(st, status, actual, reason, category, severity);
      const i = run.steps.indexOf(st);
      if (advance && run.cursor === i) {
        const t = advanceTarget(i);
        if (t !== null) run.cursor = t;
      }
      return view();
    },
    // F09-1: take back the last mark of this step.
    run_undo_mark: ({ stepId } = {}) => {
      needActive();
      if (!lastMark || lastMark.stepId !== stepId || !run.steps.some((s) => s.id === stepId)) throw 'Nothing to undo';
      const st = stepById(stepId);
      Object.assign(st, lastMark.prev);
      if (lastMark.change) st.changes.pop();
      run.cursor = run.steps.indexOf(st);
      lastMark = null;
      return view();
    },
    run_go: ({ index }) => {
      needActive();
      const max = run.quick ? run.steps.length : run.steps.length - 1; // F04 P2-2: the Quick-run slot
      if (!(index >= 0 && index <= max)) throw `There is no step ${index + 1}.`;
      run.cursor = index;
      return view();
    },
    run_retry: () => {
      needActive();
      const st = run.steps[run.cursor];
      if (!st) throw 'No such step.';
      lastMark = null;
      Object.assign(st, { attempts: st.attempts + 1, status: 'notRun', actual: '', reason: '', blockedCategory: null, severity: null });
      return view();
    },
    run_add_step: ({ text, afterStepId }) => {
      need();
      notBusy();
      within('stepText', text);
      let at;
      if (afterStepId !== undefined && afterStepId !== null) {
        at = run.steps.indexOf(stepById(afterStepId)) + 1;
        reopen();
      } else {
        needActive();
        if (!nonEmpty(text) && !run.quick) throw 'Type what the step does.';
        at = run.steps.length ? run.cursor + 1 : 0;
      }
      if (exportVersion) run.changedSinceExport = true;
      run.steps.splice(at, 0, Object.assign(makeStep(nonEmpty(text) ? text.trim() : ''), { added: true }));
      run.cursor = at;
      return view();
    },
    run_stop: ({ fromFailAt = null }) => {
      needActive();
      if (cfg.stopError) throw cfg.stopError;
      if (fromFailAt !== null && fromFailAt !== undefined) {
        const st = run.steps[fromFailAt - 1];
        if (!st) throw 'No such step.';
        if (!(st.status === 'fail' && nonEmpty(st.actual))) throw 'Stop run from the Fail panel needs an actual result.';
        run.steps.slice(fromFailAt).forEach((s) => {
          if (s.status === 'notRun') Object.assign(s, { status: 'blocked', reason: `Blocked by failure at step ${fromFailAt}` });
        });
      }
      lastMark = null;
      run.state = 'ended';
      run.overallAtEnd = overall(run.steps);
      return view();
    },
    // Spec E: reopen an ended run; cursor on the first Not run step, else a new empty step.
    run_reopen: () => {
      need();
      if (run.state === 'active') return view();
      reopen();
      lastMark = null;
      run.override = null; // EC-7.03: results will change again
      const i = run.quick ? -1 : run.steps.findIndex((s) => s.status === 'notRun');
      if (i >= 0) run.cursor = i;
      else {
        run.steps.push(Object.assign(makeStep(''), { added: true })); // the real backend adds the step with empty text
        run.cursor = run.steps.length - 1;
      }
      if (exportVersion) run.changedSinceExport = true;
      window.__MOCK_WINDOW_MODE__ = 'bar';
      return view();
    },
    // F2: delete a step (Review, active or ended).
    step_delete: ({ stepId }) => {
      need();
      notBusy();
      const st = stepById(stepId);
      if (run.steps.length <= 1) throw 'A run needs at least one step.';
      lastMark = null;
      const i = run.steps.indexOf(st);
      run.steps.splice(i, 1);
      // E6: kept for Restore (its images, bugs and drafts come back with it).
      const label = removedStepLabel(st.text);
      run.trash.push({ kind: 'step', id: st.id, label, at: T(14, 45), index: i, data: st });
      run.removed.push({ kind: 'step', id: st.id, label, at: T(14, 45) });
      if (i < run.cursor || (i === run.cursor && i >= run.steps.length)) run.cursor = Math.max(0, run.cursor - 1);
      run.deleted = (run.deleted || 0) + 1;
      if (exportVersion) run.changedSinceExport = true;
      return view();
    },
    // F3: move a run folder to the Trash; returns the updated recent runs.
    // Errors are "<code>: <text>" (commands/run.rs DeleteError).
    run_delete: async ({ runId }) => {
      if (cfg.runDeleteDelayMs) await new Promise((res) => setTimeout(res, cfg.runDeleteDelayMs));
      const i = recent.findIndex((r) => r.runId === runId);
      if (i < 0) throw 'That run was not found.';
      const trash = cfg.platform === 'win' ? 'Recycle Bin' : 'Trash';
      const where = `/Users/demo/Testmate QA Evidence Results/runs/${runId}`;
      if ((run && run.runId === runId) || cfg.runDeleteError === 'open') throw 'open: Finish or close this run first.';
      if (runId === cfg.busyRun || cfg.runDeleteError === 'busy') throw "busy: This run is uploading or exporting. Try again when it's done.";
      if (cfg.runDeleteError === 'queued') throw 'queued: Cancel the upload first: this run is waiting to upload to Jira. Remove it from the queue, then delete the run.';
      if (cfg.runDeleteFails || cfg.runDeleteError === 'trash') throw `trash: Could not move the run to the ${trash}: permission denied. Nothing was deleted. The run is still in ${where}.`;
      if (cfg.runDeleteError === 'partial') {
        const folder = recent[i].exportFolder || where;
        recent.splice(i, 1);
        throw `partial: The run was moved to the ${trash}, but its report folder could not be: permission denied. The reports are still in ${folder}.`;
      }
      recent.splice(i, 1);
      dropQueued(runId); // J-R1 14: deleting a run removes its queue item
      return recentList();
    },
    // F04-8: capturedUnmarked "pass" marks captured-but-unmarked steps Pass first ("leave" = default).
    // G4 / F04-7 / F13-1: drop Not run steps with no image and no name (Quick run), or the empty
    // step Continue testing added (case run); they go to Removed and can be restored.
    run_finish: ({ capturedUnmarked = 'leave' } = {}) => {
      needActive();
      if (run.quick && imageCount() === 0) throw 'Finish needs at least one capture in a quick run.';
      if (!['leave', 'pass'].includes(capturedUnmarked)) throw `unknown capturedUnmarked: ${capturedUnmarked}`;
      if (capturedUnmarked === 'pass') {
        for (const st of run.steps) if (st.status === 'notRun' && st.images.length) Object.assign(st, { status: 'pass', actual: '', reason: '', draft: null });
      }
      const unnamed = (t) => !norm(t) || /^Step \d+$/.test(norm(t));
      const drop = run.steps.filter((st) => st.status === 'notRun' && st.images.length === 0 && (run.quick ? unnamed(st.text) : st.added && !norm(st.text)));
      for (const st of drop) {
        const i = run.steps.indexOf(st);
        run.steps.splice(i, 1);
        const label = removedStepLabel(st.text);
        run.trash.push({ kind: 'step', id: st.id, label, at: T(14, 45), index: i, data: st });
        run.removed.push({ kind: 'step', id: st.id, label, at: T(14, 45) });
      }
      const n = drop.length;
      if (n) run.notice = n === 1 ? 'Removed 1 empty step. Restore it under Removed below.' : `Removed ${n} empty steps. Restore them under Removed below.`;
      run.cursor = Math.min(run.cursor, run.steps.length - 1);
      lastMark = null;
      run.state = 'ended';
      run.overallAtEnd = overall(run.steps);
      return view();
    },
    // F13 P2-8: raw bytes for the full-size viewer (the real one caps the long side at maxPx).
    evidence_preview: ({ evidenceId } = {}) => {
      need();
      if (!hasImage(evidenceId)) throw 'No such image.';
      // session.rs AppError::NotPng: the file is there but not a PNG (scenario previewNotPng).
      if (cfg.previewNotPng) throw { code: 'not_png', message: 'Testmate can only show PNG screenshots, and this file is not one.' };
      return Uint8Array.from(atob(PNG.split(',')[1]), (ch) => ch.charCodeAt(0));
    },
    evidence_thumb: ({ evidenceId }) => {
      if (Object.values(PAST_IMAGES).some((l) => l.some((i) => i.thumbId === evidenceId))) return PNG;
      need();
      if (!hasImage(evidenceId)) throw 'No such image.';
      return PNG;
    },
    evidence_remove: ({ evidenceId }) => {
      need();
      notBusy();
      for (const [n, s] of run.steps.entries()) {
        const i = s.images.findIndex((im) => im.evidenceId === evidenceId);
        if (i >= 0) {
          const [im] = s.images.splice(i, 1);
          // E6: kept for Restore; the original stays in the app-data run folder.
          const label = `Fig ${n + 1}.${i + 1}`; // view() relabels it: "Step 1 image · 14:05:01"
          run.trash.push({ kind: 'image', id: evidenceId, label, at: T(14, 44), step: s.id, index: i, data: im, time: T(14, 5, i) });
          run.removed.push({ kind: 'image', id: evidenceId, label, at: T(14, 44) });
          if (exportVersion) run.changedSinceExport = true;
          return view();
        }
      }
      throw 'No such image.';
    },
    evidence_restore: ({ evidenceId } = {}) => {
      need();
      notBusy();
      const t = run.trash.find((x) => x.kind === 'image' && x.id === evidenceId);
      if (!t) throw 'That image is not in Removed.';
      const st = run.steps.find((x) => x.id === t.step);
      if (!st) throw 'Restore its step first.';
      st.images.splice(Math.min(t.index, st.images.length), 0, t.data);
      run.trash = run.trash.filter((x) => x !== t);
      run.removed = run.removed.filter((x) => !(x.kind === 'image' && x.id === evidenceId));
      if (exportVersion) run.changedSinceExport = true; // restoring after an export marks the run edited
      return view();
    },
    step_restore: ({ stepId } = {}) => {
      need();
      notBusy();
      const t = run.trash.find((x) => x.kind === 'step' && x.id === stepId);
      if (!t) throw 'That step is not in Removed.';
      lastMark = null;
      run.steps.splice(Math.min(t.index, run.steps.length), 0, t.data);
      run.trash = run.trash.filter((x) => x !== t);
      run.removed = run.removed.filter((x) => !(x.kind === 'step' && x.id === stepId));
      if (exportVersion) run.changedSinceExport = true;
      return view();
    },
    export_run: ({ confirmNotRun = false, confirmAgents = false }) => {
      need();
      const notRun = run.steps.filter((s) => s.status === 'notRun').length;
      if (notRun > 0 && !confirmNotRun) return { needsConfirm: { notRun } };
      // Section L FD-24: results from AI apps not confirmed by the tester ask first (Export anyway).
      const needsAgentConfirm = run.steps.filter((s) => s.agent && !s.agent.confirmed && !s.agent.rejected).length;
      if (needsAgentConfirm > 0 && !confirmAgents) return { needsAgentConfirm };
      exportVersion += 1;
      run.changedSinceExport = false;
      if (!firstExportOverall) firstExportOverall = overall(run.steps);
      const r = recent.find((x) => x.runId === run.runId);
      if (r) Object.assign(r, { state: 'exported', overall: overall(run.steps) });
      // {result} as the backend writes it (OverallResult::as_str): Passed, Failed, Blocked, Incomplete.
      // F13 P2-4: the file name carries the result at this export.
      const word = String(overallNow() || '').replace(/^./, (c) => c.toUpperCase());
      const name = `${run.caseId || 'NA'}_${run.title.replace(/[^A-Za-z0-9]+/g, '_')}_${word}`;
      // Rust naming::versioned: the file names carry the extension (F14-7: both names are sent).
      const stem = exportVersion > 1 ? `${name}_v${exportVersion}` : name;
      const docxName = settings.formatDocx ? `${stem}.docx` : '';
      const pdfName = settings.formatPdf ? `${stem}.pdf` : '';
      const glyphNotice = cfg.glyphs && settings.formatPdf ? (Array.isArray(cfg.glyphs) ? cfg.glyphs : [{ step: 1, field: 'Actual result' }]) : [];
      const out = {
        folder: `/Users/demo/Testmate QA Evidence Results/2026-12-18/${run.caseId || 'NA'}`,
        reportName: pdfName || docxName,
        docxName,
        pdfName,
        overall: overallNow(),
        version: exportVersion,
        files: 3 + imageCount(),
        // Section K: the real format (U5), "?" glyphs in the PDF (K1), older reports that still show a removed image (E3).
        labels: { report: settings.formatDocx && settings.formatPdf ? 'Word and PDF' : settings.formatPdf ? 'PDF' : 'Word' },
        glyphNotice,
        // export/pdf.rs glyph_warning (P2-5): one plain line.
        glyphWarning: glyphNotice.length
          ? (settings.formatDocx ? "Some text uses characters the PDF can't show; the Word report has them." : 'Some text uses characters the PDF can\'t show; it prints "?" for them. Turn on Word reports in Settings to keep them.')
          : null,
        trashPrompt: null,
      };
      if (cfg.trashPrompt && exportVersion > 1 && run.removed.some((x) => x.kind === 'image')) {
        out.exportId = uid('export');
        out.trashPrompt = { count: exportVersion - 1, paths: Array.from({ length: exportVersion - 1 }, (_, k) => `${out.folder}/${name}${k ? `_v${k + 1}` : ''}.pdf`), hasTrash: cfg.trashPrompt !== 'noTrash' };
        pendingExport = out;
      }
      if (!out.trashPrompt) lastExport = out;
      return out;
    },
    // E3: the trash prompt is answered inside export, before hashing.
    export_trash_answer: ({ exportId, choice } = {}) => {
      if (!pendingExport || pendingExport.exportId !== exportId) throw 'That export is not waiting for an answer.';
      if (!['trash', 'delete', 'keep'].includes(choice)) throw `unknown choice ${choice}`;
      if (choice === 'trash' && !pendingExport.trashPrompt.hasTrash) throw 'This drive has no Trash.';
      const out = Object.assign({}, pendingExport, { trashPrompt: null, trashed: choice === 'keep' ? 0 : pendingExport.trashPrompt.count });
      delete out.exportId;
      pendingExport = null;
      lastExport = out;
      return out;
    },
    // F14-7: docx / pdf open one report file; a format that was off is refused (commands/review.rs).
    open_output: ({ what }) => {
      if (what === 'results') return null;
      if (!exportVersion) throw 'This run has not been exported yet.';
      if (!['folder', 'report', 'docx', 'pdf'].includes(what)) throw `unknown output ${what}`;
      const fmt = { docx: 'Word', pdf: 'PDF' }[what];
      if (fmt && !(what === 'docx' ? lastExport && lastExport.docxName : lastExport && lastExport.pdfName)) {
        throw `This export has no ${fmt} report. Turn on ${fmt} in Settings → Output and reports, then export again.`;
      }
      return null;
    },
    // F16 (session.rs retest): only from an ended run; build from the Build sheet (empty = none),
    // tester from Settings (else the earlier run's); case, key, URL, browser, account, test data and
    // step names (also Quick-run names) carry over; no image does.
    retest_start: ({ build } = {}) => {
      need();
      if (run.state === 'active') throw 'Finish this run before you retest it.';
      if (!run.steps.some((s) => s.status === 'fail' || s.status === 'blocked')) throw 'Nothing failed or was blocked, so there is nothing to retest.';
      const b = within('build', typeof build === 'string' ? build.trim() : '', 'env');
      const prev = run;
      shelved[prev.runId] = { run: prev, exportVersion };
      earlierRuns[prev.runId] = prev;
      return newRun({
        caseId: prev.caseId, title: prev.title, tester: norm(settings.tester) || prev.tester,
        env: Object.assign({}, prev.env, { build: b || '' }), jiraKey: prev.jiraKey, retestOf: prev.runId, quick: prev.quick,
        steps: prev.steps.map((s) => Object.assign(makeStep(s.text, s.expected), { data: s.data || '' })),
      });
    },
    // F16-3 / P2-1: what the open run retests (session.rs retest_info).
    retest_info: () => {
      need();
      if (!run.retestOf) return null;
      const e = earlierRuns[run.retestOf];
      const row = recent.find((x) => x.runId === run.retestOf);
      if (!e) return { runId: run.retestOf, found: false, startedAt: '', overall: null, quick: false, steps: [] };
      return {
        runId: e.runId, found: true, startedAt: row ? row.startedAt : `18 Dec 2026, ${T(14, 5)}`, overall: overall(e.steps), quick: !!e.quick,
        steps: e.steps.map((st, i) => ({ number: i + 1, text: st.text, status: st.status,
          images: st.images.map((im, k) => ({ evidenceId: im.evidenceId, fig: `Fig ${i + 1}.${k + 1}`, caption: `Fig ${i + 1}.${k + 1} · ${T(14, 5, k)}` })) })),
      };
    },
    // ---------- H1. settings ----------
    settings_get: () => settingsView(),
    settings_set: ({ patch } = {}) => {
      if (userConfigError) throw `settings: Fix line ${userConfigError.line} in ${userConfigError.file} or Reset`;
      if (!patch || typeof patch !== 'object') throw 'patch: nothing to save.';
      // E2: only hotkey_set changes keys.
      if ('hotkeys' in patch) throw KC.noHotkeyPatch;
      const next = JSON.parse(JSON.stringify(settings));
      for (const [k, v] of Object.entries(patch)) {
        if (VIEW_ONLY.includes(k)) continue;
        if (!(k in next)) throw `${k}: unknown setting.`;
        next[k] = v;
      }
      // J1 / J-R1 2: https://<host> only, no path, user info, port or private host.
      if (next.jiraSite !== settings.jiraSite && next.jiraSite) {
        const m = /^https:\/\/([A-Za-z0-9.-]+)\/?$/.exec(next.jiraSite.trim());
        if (!m) throw 'jiraSite: use https://<your-site>.atlassian.net with no path, port or user name.';
        if (/^(localhost|127\.|10\.|192\.168\.|169\.254\.|0\.0\.0\.0|172\.(1[6-9]|2\d|3[01])\.)/.test(m[1])) throw 'jiraSite: local and private addresses are refused.';
        next.jiraSite = `https://${m[1]}`;
      }
      if (next.jiraTokenExpiry && !/^\d{4}-\d{2}-\d{2}$/.test(next.jiraTokenExpiry)) throw 'jiraTokenExpiry: use a date like 2027-03-31.';
      if (!['classic', 'scoped'].includes(next.jiraTokenKind)) throw 'jiraTokenKind: classic or scoped.';
      if (typeof next.tester === 'string' && next.tester !== settings.tester) {
        try { next.tester = within('tester', next.tester); } catch (e) { throw `tester: ${e}`; }
      }
      if (next.jiraBugProject && !/^[A-Z][A-Z0-9_]+$/.test(String(next.jiraBugProject).trim().toUpperCase())) throw 'jiraBugProject: use the project key, e.g. QA.';
      if (next.jiraBugProject) next.jiraBugProject = String(next.jiraBugProject).trim().toUpperCase();
      // E4: tokens are keyed by site + email; editing either never deletes one (it shows as unused).
      if ((next.jiraSite !== settings.jiraSite || next.jiraEmail !== settings.jiraEmail) && jira.hasToken) {
        if (settings.jiraEmail && !unusedTokens.includes(settings.jiraEmail)) unusedTokens.push(settings.jiraEmail);
        jira.hasToken = false;
      }
      // Rust naming.rs Pattern::parse + settings.rs sentence() (F20-14).
      if (!next.fileNamePattern.trim()) throw 'fileNamePattern: The pattern is empty.';
      const bad = (next.fileNamePattern.match(/\{[^}]*\}/g) || []).filter((t) => !TOKENS.includes(t));
      if (bad.length) throw `fileNamePattern: Unknown token ${bad[0]}.`;
      if (/\{[^}]*$/.test(next.fileNamePattern)) throw 'fileNamePattern: A { has no closing }.';
      const lit = /[<>:"\\|?*/]/.exec(next.fileNamePattern.replace(/\{[^}]*\}/g, ''));
      if (lit) throw `fileNamePattern: The pattern contains a character not allowed in file names: '${lit[0]}'.`;
      if (!next.formatDocx && !next.formatPdf) throw 'formats: keep at least one format on: Word or PDF.';
      settings = next;
      return settingsView();
    },
    settings_reset: () => {
      userConfigError = null; // J-R2 7: the broken file is kept as testmate.yml.bak
      // Rust prefs.rs settings_reset keeps the Jira sign-in fields (F20-14).
      const keep = Object.fromEntries(['useJira', 'jiraSite', 'jiraEmail', 'jiraTokenExpiry', 'jiraTokenKind', 'jiraBugProject', 'jiraBugLinkType', 'jiraBugIssueType'].map((k) => [k, settings[k]]));
      settings = Object.assign(JSON.parse(JSON.stringify(DEFAULT_SETTINGS)), keep);
      registerAll();
      return settingsView();
    },
    pick_folder: () => (cfg.pickCancel ? null : '/Users/demo/Evidence'),
    export_diagnostics: () => '/Users/demo/Desktop/testmate-diagnostics.zip',
    // ---------- I. browser plugin ----------
    api_status: () => apiStatus(),
    api_calls: ({ query = '' } = {}) => apiList(query),
    api_console: () => apiConsole(),
    api_call: ({ id }) => {
      const c = API.find((x) => x.id === id);
      if (!c) throw 'That call is no longer recorded.';
      return {
        id, method: c.method, url: c.url, status: c.status,
        request: { headers: { Authorization: '•••', 'Content-Type': 'application/json' }, body: c.reqBody || '' },
        response: { headers: { 'Set-Cookie': '•••' }, body: c.body },
      };
    },
    api_attach: ({ stepId, callIds, console: legacyConsole, consoleIds }) => {
      const withConsole = Array.isArray(consoleIds) ? consoleIds.length > 0 : !!legacyConsole;
      need();
      const st = stepById(stepId);
      if (!Array.isArray(callIds) || !callIds.length) throw 'Select at least one call to attach.';
      if (cfg.attachError) throw cfg.attachError;
      for (const id of callIds) if (!API.some((c) => c.id === id)) throw 'That call is no longer recorded.';
      // E11 (Rust attach_api_picked, F10-18): a call already on this step is refused; the same id twice counts once.
      const ids = [...new Set(callIds)];
      if ((st.apiCalls || []).some((c) => ids.includes(c.callId))) throw 'That call is already attached to this step.';
      st.apiCalls = (st.apiCalls || []).concat(ids.map((id) => Object.assign(pub(API.find((c) => c.id === id)), { callId: id })));
      if (withConsole) st.consoleFile = `files/step-${stepId}_console.txt`;
      return view();
    },
    browsers_list: () => JSON.parse(JSON.stringify(BROWSERS)),
    browser_test: ({ id }) => {
      const b = BROWSERS.find((x) => x.id === id);
      if (!b || b.state !== 'connected') throw `${b ? b.name : id} is not connected.`;
      return `Test call arrived from ${b.name} (masked).`;
    },
    browser_disconnect: ({ id }) => {
      const b = BROWSERS.find((x) => x.id === id);
      if (!b) throw 'No such browser.';
      b.state = 'notConnected';
      return JSON.parse(JSON.stringify(BROWSERS));
    },
    extension_install: () => ({ path: '/Users/demo/Library/Application Support/Testmate QA Evidence/extension', version: '0.9.0', updated: false }),
    extension_status: () => ({ installedPath: null, updated: false }),
    open_link: ({ what, runId }) => {
      if (what === 'jiraIssue') {
        // J-D: opens <site>/browse/<key> of that run's last upload (URL built in Rust).
        const r = recent.find((x) => x.runId === runId);
        if (!r || !r.jira || r.jira.state !== 'uploaded') throw 'This run has not been uploaded to Jira.';
        return null;
      }
      if (what === 'jiraBug') {
        if (!KEY_RULE.test(normKey(arguments[0].key || ''))) throw KC.keyFormat;
        return null; // opens <site>/browse/<key> (URL built in Rust)
      }
      if (!['extensionHelp', 'chromeExtensions', 'edgeExtensions', 'licences', 'releases'].includes(what)) throw `unknown link ${what}`;
      return null;
    },
    open_path: ({ path }) => {
      if (!path) throw 'No path.';
      return null;
    },
    window_mode: ({ mode }) => {
      if (!['full', 'bar', 'panel'].includes(mode)) throw `unknown mode ${mode}`;
      window.__MOCK_WINDOW_MODE__ = mode;
      return null;
    },
    go_home: () => {
      if (run) shelved[run.runId] = { run, exportVersion }; // like the real store, a left run can be opened again
      run = null;
      window.__MOCK_WINDOW_MODE__ = 'full';
      return null;
    },

    // ---------- J1. Jira settings ----------
    jira_set_token: ({ token } = {}) => {
      if (typeof token !== 'string' || !token.trim()) throw 'Enter the API token.';
      jira.hasToken = true; // keychain only: never kept in settings or returned
      return null;
    },
    // U6 / K-R3 UX 5: Connect tests the pasted token and saves it only on success.
    jira_connect: async ({ token } = {}) => {
      if (typeof token !== 'string' || !token.trim()) throw 'Enter the API token.';
      if (!settings.jiraSite) throw 'Enter the Jira site address first.';
      if (cfg.bugDelayMs) await new Promise((r) => setTimeout(r, cfg.bugDelayMs));
      if (cfg.jiraConnect === 'unreachable' || cfg.jiraError === 'offline') throw "unreachable:Can't reach Jira right now."; // UNREACHABLE_PREFIX + U6_UNREACH
      if (cfg.jiraConnect === 'bad' || cfg.jiraError === '401') throw 'Jira refused the email or token (401). Check both and try again.';
      jira.hasToken = true;
      requeueReconnect();
      return settingsView();
    },
    // "Save anyway" after Can't reach, and "Save without testing" when leaving Settings.
    jira_token_save: ({ token } = {}) => {
      if (typeof token !== 'string' || !token.trim()) throw 'Enter the API token.';
      jira.hasToken = true;
      requeueReconnect();
      return settingsView();
    },
    jira_token_forget: ({ email } = {}) => {
      if (!unusedTokens.includes(email)) throw 'No saved token for that email.';
      unusedTokens = unusedTokens.filter((x) => x !== email);
      return settingsView();
    },
    link_types: () => ['Blocks', 'Relates', 'Duplicate'],
    issue_types: ({ project } = {}) => {
      if (!project) throw 'project: required.';
      return (cfg.bugIssueTypes || []).slice();
    },
    notice_action: ({ noticeId, actionId } = {}) => {
      const n = noticesView().find((x) => x.id === noticeId);
      if (!n) throw 'That notice is gone.';
      if (!n.actions.some((a) => a.id === actionId)) throw `unknown action ${actionId}`;
      if (actionId === 'showFile') return settingsView();
      if (n.kind === 'tokenUnused') unusedTokens = unusedTokens.filter((x) => x !== n.email);
      notices = notices.filter((x) => x.id !== noticeId);
      return settingsView();
    },
    jira_remove: () => {
      jira.hasToken = false;
      settings.jiraEmail = '';
      settings.useJira = false;
      return settingsView();
    },
    jira_test: ({ issueKey } = {}) => {
      const site = settings.jiraSite;
      if (!site) return { ok: false, message: 'Enter the Jira site address first.' };
      if (!jira.hasToken) return { ok: false, message: 'Enter the API token first.' };
      const e = cfg.jiraError;
      if (e === 'offline') return { ok: false, message: `Can't reach ${site}` };
      if (e === '401') return { ok: false, message: 'Jira refused the email or token (401). Check both and try again.' };
      if (e === '403') return { ok: false, message: 'Jira refused access (403). Ask your Jira admin for access.' };
      if (e === 'missingScope') return { ok: false, message: 'The token is missing the scope write:jira-work.' };
      if (issueKey) {
        if (!ISSUE_RE.test(issueKey)) return { ok: false, message: 'Use the format ABC-123 for the issue key.' };
        if (e === '404') return { ok: false, message: `Issue ${issueKey} not found or you can't see it` };
        if (e === 'noPermission') return { ok: false, message: `Connected as Demo Tester, but you can't add attachments or comments on ${issueKey}.` };
        return { ok: true, message: `Connected as Demo Tester. You can attach files and comment on ${issueKey}.` };
      }
      return { ok: true, message: 'Connected as Demo Tester' };
    },

    // ---------- J2/J3. Upload with the privacy check ----------
    jira_prepare: ({ runId, issueKey, export: doExport } = {}) => prepare(runId, issueKey, !!doExport),
    // J-R2 4: Retry now (and Change issue key) reopen the privacy check.
    jira_retry: ({ runId, issueKey, bugUuid, toNewSite } = {}) => {
      const otherOf = (q) => {
        if (!q.siteUrl || q.siteUrl === settings.jiraSite) return;
        if (!toNewSite) throw `Was for ${host(q.siteUrl)} (${settings.jiraEmail}). Jira is now set to ${host(settings.jiraSite)} (${settings.jiraEmail}). Nothing is sent until you choose.`;
        q.siteUrl = null;
        q.state = q.kind === 'bug' ? 'needsAction' : 'needsCheck';
      };
      if (bugUuid) {
        // A queued bug: reopen Log bug with the stored draft (the jira_bug_prepare shape).
        const b = jiraQueue.find((x) => x.kind === 'bug' && x.bugUuid === bugUuid);
        if (!b) throw 'That bug is not waiting to be created.';
        otherOf(b);
        if (!run || run.runId !== b.runId) H.run_resume({ runId: b.runId });
        return H.jira_bug_prepare({ runId: b.runId, stepId: b.stepId, retryOf: bugUuid });
      }
      const q = jiraQueue.find((x) => x.runId === runId && x.kind !== 'bug');
      if (!q) throw 'That run is not waiting for upload.';
      otherOf(q);
      if (issueKey !== undefined && issueKey !== null) {
        issueKey = normKey(issueKey);
        if (!KEY_RULE.test(issueKey)) throw 'Use the format ABC-123 for the issue key.';
        q.issueKey = issueKey;
        setRecentJira(runId, issueKey, 'queued');
      }
      return prepare(runId, q.issueKey, false);
    },
    // Section K (U10): `include` lists every image and file that goes; the rest is left out.
    jira_upload: async ({ prepareId, runId, issueKey, include, confirmed } = {}) => {
      if (confirmed !== true) throw 'Confirm the privacy check before uploading.';
      if (!prepareId || !lastPrepare || prepareId !== lastPrepare.prepareId) throw 'Run the privacy check again.';
      if (runId !== lastPrepare.runId || issueKey !== lastPrepare.issueKey) throw 'Run the privacy check again.';
      if (lastPrepare.needsExport) throw 'Export the run first (jira_prepare with export: true).';
      if (!Array.isArray(include)) throw 'include is required.';
      for (const id of include) if (!lastPrepare.images.some((i) => i.evidenceId === id) && !lastPrepare.files.some((f) => f.id === id)) throw `No such item ${id}.`;
      if (cfg.busy) throw 'Upload already in progress';
      const files = include.filter((id) => lastPrepare.files.some((f) => f.id === id));
      const kinds = files.map((id) => lastPrepare.files.find((f) => f.id === id).kind);
      if (!kinds.includes('docx') && !kinds.includes('pdf')) throw 'Keep the Word or PDF report.';
      jiraCancelled = false;
      // F17-1: remember what was left out for the run's next check.
      leftOutByRun[runId] = [...lastPrepare.images.map((i) => i.evidenceId), ...lastPrepare.files.map((x) => x.id)].filter((id) => !include.includes(id));
      // J2 / J-R1 7 / J-R2 4, 8: [reasonCode, reason, queue state]
      const fail = {
        offline: ['network', `Can't reach ${settings.jiraSite}: no network. It uploads when the network is back.`, 'queued'],
        // F18-5 / P2-5: Rust client.rs status texts.
        500: ['server', 'Jira had a problem (500). It tries again by itself.', 'queued'],
        400: ['rejected', 'Jira refused the request (400): Field "labels" is not valid. Sending it again unchanged won\'t help.', 'needsAction'],
        429: ['rateLimited', 'Jira is busy (429): tried 3 times. It retries by itself.', 'queued'],
        413: ['tooLarge', 'Too large for this Jira site.', 'needsAction'],
        attachmentsOff: ['attachmentsOff', 'Attachments are turned off on this Jira site.', 'needsAction'],
      };
      if (cfg.jiraErrorAt !== 'prepare') {
        fail[401] = ['auth', 'Jira refused the email or token (401).', 'reconnect'];
        fail[403] = ['forbidden', `Jira refused access to ${issueKey} (403).`, 'needsAction'];
        fail[404] = ['notFound', `Issue ${issueKey} not found or you can't see it`, 'needsAction'];
      }
      const f = fail[cfg.jiraError];
      // Like jira::push: "done" fires only after Jira confirms a file. A network or auth
      // failure fails the first call (the attachment list), so no file is ever marked sent;
      // a file-level refusal (413, attachments off) gets only its start event.
      // F17-4: "report" rows are only inside the report: nothing is attached for them.
      const sentFiles = files.filter((id) => lastPrepare.files.find((x) => x.id === id).sentAs !== 'report');
      files.length = 0;
      files.push(...sentFiles);
      const total = files.length;
      for (let k = 0; k < total; k++) {
        if (cfg.jiraUploadDelayMs) await new Promise((r) => setTimeout(r, cfg.jiraUploadDelayMs));
        if (jiraCancelled) {
          // F18-3/4: Rust jira::stopped_text; a Stop after some files went stays as "stopped".
          const reason = k === 0 ? 'Upload stopped. Nothing was sent.'
            : `Upload stopped. ${k} of ${total} files ${k === 1 ? 'is' : 'are'} on ${issueKey}; no comment was added. Retry now sends the rest.`;
          if (k > 0) enqueue(runId, issueKey, reason, 'stopped');
          return { status: 'cancelled', reasonCode: 'cancelled', reason };
        }
        if (f && !['tooLarge', 'attachmentsOff'].includes(f[0])) break;
        const file = lastPrepare.files.find((x) => x.id === files[k]);
        emit('jira-progress', { file: file.name, done: 0, total: file.bytes });
        if (f) break;
        emit('jira-progress', { file: file.name, done: file.bytes, total: file.bytes });
      }
      if (f) {
        enqueue(runId, issueKey, f[1], f[2]);
        return { status: 'queued', reasonCode: f[0], reason: f[1] };
      }
      dropQueued(runId);
      setRecentJira(runId, issueKey, 'uploaded');
      // F17-5: what was left out and what went.
      const leftOut = [
        ...lastPrepare.images.filter((i) => !include.includes(i.evidenceId)).map((i) => (/^Fig /.test(i.fig) ? i.fig : `Fig ${i.fig}`)),
        ...lastPrepare.files.filter((x) => !include.includes(x.id)).map((x) => x.name),
      ];
      const sent = files.map((id) => lastPrepare.files.find((x) => x.id === id).name);
      return { status: 'uploaded', issueUrl: `${settings.jiraSite}/browse/${issueKey}`, ...(leftOut.length ? { leftOut } : {}), sent };
    },
    jira_cancel: () => {
      jiraCancelled = true;
      return null;
    },
    jira_queue: () => JSON.parse(JSON.stringify(queueOut())),
    jira_check_close: () => null,
    jira_queue_remove: ({ runId, bugUuid } = {}) => {
      if (bugUuid) {
        const i = jiraQueue.findIndex((x) => x.kind === 'bug' && x.bugUuid === bugUuid);
        if (i < 0) throw 'That bug is not waiting to be created.';
        jiraQueue.splice(i, 1);
        if (run) for (const st of run.steps) st.bugs = st.bugs.filter((x) => x.bugUuid !== bugUuid);
        return JSON.parse(JSON.stringify(jiraQueue));
      }
      if (!jiraQueue.some((q) => q.runId === runId && q.kind !== 'bug')) throw 'That run is not waiting for upload.';
      dropQueued(runId);
      setRecentJira(runId, null, 'none');
      return JSON.parse(JSON.stringify(jiraQueue));
    },

    // ---------- J4. Hotkeys ----------
    // K-R3 rule 1: checked at Record time; hotkey_set applies the same rules.
    hotkey_check: ({ action, accelerator } = {}) => {
      if (!HOTKEY_ACTIONS.includes(action)) throw `unknown hotkey action ${action}`;
      return checkKey(action, accelerator);
    },
    hotkey_set: ({ action, accelerator } = {}) => {
      if (!HOTKEY_ACTIONS.includes(action)) throw `unknown hotkey action ${action}`;
      if (typeof accelerator !== 'string') throw 'accelerator: a string is required.';
      if (userConfigError) throw `settings: Fix line ${userConfigError.line} in ${userConfigError.file} or Reset`;
      // F07-23: a key set by --config wins over the user file: refused, as in Rust set_hotkey.
      const setBy = sourcesView()[`hotkeys.${action}`];
      if (setBy) throw KC.hkSetBy(HOTKEY_LABELS[action], setBy);
      const old = settings.hotkeys[action] || '';
      if (accelerator === old) return settingsView();
      if (accelerator) {
        const refused = checkKey(action, accelerator);
        if (refused) throw refused.text;
        // J-R1 8 / F07-2: a key another app holds is an error; the old key and its state stay.
        if (conflictKey(accelerator)) throw KC.hkTaken(fmtKey(accelerator), old && fmtKey(old), !!old && !failedHotkeys.has(action));
      }
      failedHotkeys.delete(action);
      settings.hotkeys = Object.assign({}, settings.hotkeys, { [action]: accelerator });
      // A new key ends the "can't be used any more" / "same key" notice for that action.
      notices = notices.filter((n) => !(['hkMigrated', 'hkDup'].includes(n.kind) && n.action === action));
      return settingsView();
    },
    // J-D: Esc in result-menu mode hands focus back to the app under test (best effort).
    bar_release_focus: () => null,
    // F06-3: a text field in the bar asks for the keyboard (the bar never takes it on a click).
    bar_take_focus: () => null,
    // F21-9 / P2-2: the run-only "Show Testmate in screen shares" override; ends with its run
    // (Rust: commands/capture.rs protection_override). No argument = read.
    protection_override: ({ showInShares } = {}) => {
      const active = run && run.state === 'active';
      if (showInShares !== undefined) {
        if (showInShares && !active) throw 'Start a run first.';
        shareOverride = showInShares ? run.runId : null;
      }
      const on = !!shareOverride && !!active && run.runId === shareOverride;
      if (!on) shareOverride = null;
      return { setting: !!settings.captureProtection, showInShares: on, supported: cfg.protectionSupported !== false };
    },
    hotkey_suspend: ({ on } = {}) => {
      if (typeof on !== 'boolean') throw 'on: true or false.';
      window.__MOCK_HOTKEYS_SUSPENDED__ = on;
      if (!on) registerAll(); // Rust resume_hotkeys: register_all
      return null;
    },
    // F07-9: register every key again (Rust hotkey_retry).
    hotkey_retry: () => {
      if (!window.__MOCK_HOTKEYS_SUSPENDED__) registerAll();
      return settingsView();
    },
    hotkey_alternatives_apply: () => {
      // E7: the whole set is checked first; nothing is saved if one key fails.
      for (const [a, acc] of Object.entries(ALT_HOTKEYS)) {
        const other = HOTKEY_ACTIONS.find((b) => !(b in ALT_HOTKEYS) && b !== a && settings.hotkeys[b] && normAcc(settings.hotkeys[b]) === normAcc(acc));
        if (other) throw KC.hkAltUsed(fmtKey(acc), HOTKEY_LABELS[other]);
      }
      settings.hotkeys = Object.assign({}, settings.hotkeys, ALT_HOTKEYS);
      for (const k of Object.keys(ALT_HOTKEYS)) failedHotkeys.delete(k);
      return settingsView();
    },
    first_key_check_done: () => {
      firstKeyCheckDone = true;
      return null;
    },

    // ---------- J5. Config levels ----------
    project_config_trust: ({ path, trust } = {}) => {
      if (!project || project.path !== path) throw 'No such project file.';
      if (typeof trust !== 'boolean') throw 'trust: true or false.';
      project.trusted = trust;
      return settingsView();
    },

    // ---------- K3. Verify run ----------
    verify_run: async ({ folder, runId } = {}) => {
      if (!folder && !runId) {
        if (cfg.verify === 'cancel') return null; // native folder picker cancelled
        folder = '/Users/demo/Testmate QA Evidence Results/2026-12-17/TC-010';
      }
      const r = runId ? recent.find((x) => x.runId === runId) : null;
      if (runId && !r) throw 'That run was not found.';
      const dir = folder || `/Users/demo/Testmate QA Evidence Results/2026-12-17/${r.caseId || 'NA'}`;
      if (cfg.verify === 'notRun') throw KC.vNotRun(dir);
      if (cfg.verify === 'unfinished') throw KC.vUnfinished;
      if (cfg.verify === 'newer') throw KC.vNewer;
      if (cfg.verify === 'nothing') throw KC.vNothing;
      verifyCancelled = false;
      // Rust's display_name (P2-2): controls, bidi and zero-width characters as \u{…}, "\" as "\\".
      const esc = (n) => {
        let odd = false;
        const out = [...n].map((c) => {
          const u = c.codePointAt(0);
          if (u < 0x20 || (u >= 0x7f && u <= 0x9f) || [0xad, 0x61c, 0x180e, 0xfeff].includes(u) || (u >= 0x200b && u <= 0x200f) || (u >= 0x2028 && u <= 0x202e) || (u >= 0x2060 && u <= 0x2064) || (u >= 0x2066 && u <= 0x206f)) { odd = true; return `\\u{${u.toString(16)}}`; }
          return c === '\\' ? '\\\\' : c;
        }).join('');
        return [out, odd];
      };
      const row = (path, state) => { const [display, oddName] = esc(path); return { path, display, oddName, state }; };
      const names = ['report.docx', 'report.pdf', 'session.jsonl'].concat(Array.from({ length: 11 }, (_, k) => `images/fig-${k + 1}.png`));
      const rows = names.map((path) => row(path, 'unchanged'));
      if (cfg.verify === 'changed' || cfg.verify === 'mixed') rows.find((x) => x.path === 'images/fig-3.png').state = 'changed';
      if (cfg.verify === 'mixed') {
        rows.find((x) => x.path === 'images/fig-4.png').state = 'missing';
        rows.find((x) => x.path === 'images/fig-5.png').state = 'unreadable';
        rows.push(row('notes.txt', 'extra'), row('images/fig-12.png', 'removed'), row('images/fig-13.png', 'removedPresent'), row('../outside.png', 'unsafe'), row('pipe', 'notRegular'), row('café.pdf', 'nameClash'));
      }
      if (cfg.verify === 'odd') rows.push(row('images/evil\u202Egnp.exe', 'extra'), row('z\nResult: All 14 files are unchanged since export.', 'extra'));
      const total = rows.length;
      for (let k = 1; k <= total; k++) {
        if (cfg.verifyDelayMs) await new Promise((res) => setTimeout(res, cfg.verifyDelayMs));
        if (verifyCancelled) throw KC.vCancelled;
        emit('verify-progress', { done: k, total });
      }
      const bad = rows.filter((x) => !['unchanged', 'removed'].includes(x.state));
      const exitCode = rows.some((x) => ['missing', 'unreadable'].includes(x.state)) ? 2 : bad.length ? 1 : 0;
      const up = r ? r.jira && r.jira.state === 'uploaded' && r.jira.issueKey : 'QA-1388';
      // Rust verify::summary: one segment per state with problems, "<n> <word>: <first file>", joined by " · ".
      const WORD = { changed: 'changed', missing: 'missing', unreadable: "can't read", extra: 'extra', notRegular: 'not a regular file', nameClash: 'name clash', removedPresent: 'removed but still here', unsafe: 'not checked' };
      const segs = Object.keys(WORD).map((st) => [st, bad.filter((x) => x.state === st).sort((a, b) => (a.path < b.path ? -1 : 1))]).filter(([, l]) => l.length).map(([st, l]) => `${l.length} ${WORD[st]}: ${l[0].display}`);
      const summary = segs.length ? segs.join(' · ') : KC.vOk(rows.filter((x) => x.state === 'unchanged').length);
      const old = cfg.verify === 'old';
      const sha = '674a8ff63b777cd8e9ed59a1a9542c66f7dc2a10d31124f80a727655b9db5aeb';
      const out = {
        rows, summary, exitCode, manifestVersion: 1, reportVersion: 2, runId: r?.runId || 'd5f971a1-8b52-4c81-a10f-2c501b9e10bf',
        manifestSha256: sha, folder: dir, folderDisplay: esc(dir)[0],
        resultText: `Testmate QA Evidence: Verify result\nFolder: ${esc(dir)[0]}\nChecked: 2026-12-19 10:00:00 UTC by Testmate 0.1.0\nRun: ${r?.runId || 'd5f971a1-8b52-4c81-a10f-2c501b9e10bf'} · report version 2 · manifest version 1\nExported: ${old ? 'not recorded (manifest from an older Testmate)' : '2026-12-18 14:41:08 UTC by Testmate 0.1.0'}\nmanifest.json SHA-256: ${sha}\nFiles: ${rows.length} checked\nResult: ${summary}\n`,
      };
      if (!old) Object.assign(out, { appVersion: '0.1.0', exportedAt: '2026-12-18T14:41:08Z' });
      if (up) out.jiraKey = up;
      return out;
    },
    verify_cancel: () => { verifyCancelled = true; return null; },
    verify_against_jira: ({ folder } = {}) => {
      if (!folder) throw 'folder: required.';
      if (!settings.useJira || !jira.hasToken) throw KC.notoken;
      const key = 'QA-1388';
      const posted = ' (posted 2026-12-18 14:42 +0000 by Ana Tester)';
      const LINE = {
        match: `manifest.json matches the upload record for v2 on ${key}${posted}.`,
        differs: `manifest.json differs from the upload record for v2 on ${key}: the file list was changed after upload${posted}.`,
        olderVersion: `Matches an earlier version (v2), not the latest (v3) on ${key}${posted}.`,
        noRecordForVersion: `No matching upload for this report version (v2) on ${key}. Jira has records for v1.`,
        edited: `The upload record for v2 on ${key} was edited after it was posted, so it can't be trusted${posted}.`,
        notFound: `No Testmate upload record for this run on ${key}.`,
        noKey: 'No Jira issue is recorded for this run, so there is nothing to compare.',
      };
      const res = cfg.verifyJira;
      return {
        result: res, key: res === 'noKey' ? '' : key, version: 2,
        versions: res === 'olderVersion' ? [2, 3] : res === 'noRecordForVersion' ? [1] : ['notFound', 'noKey'].includes(res) ? [] : [2],
        latest: res === 'olderVersion' ? 3 : res === 'noRecordForVersion' ? 1 : ['notFound', 'noKey'].includes(res) ? null : 2,
        line: `Jira record: ${LINE[res]}`,
      };
    },

    // ---------- K4. Log bug and Link bug ----------
    jira_bug_prepare: ({ runId, stepId, retryOf } = {}) => {
      need();
      if (run.runId !== runId) throw 'That run was not found.';
      const st = stepById(stepId);
      if (!settings.useJira || !jira.hasToken || cfg.bugError === 'notoken') throw KC.notoken;
      const project = bugProject();
      if (cfg.bugError === 'labels') throw KC.labels(project);
      if (cfg.bugError === 'nolink') throw KC.nolink;
      if (cfg.bugFields === 'cantfill') throw KC.cantfill(project, 'Customer (cascading select)');
      if (!['fail', 'blocked'].includes(st.status)) throw 'Bugs can be logged only for a step that failed or was blocked.';
      const n = run.steps.indexOf(st) + 1;
      let d = bugDrafts[stepId];
      if (!d) {
        d = bugDrafts[stepId] = { bugUuid: `bug-${uid('u')}`, pending: cfg.bugPending || 'none', tries: 0 };
      }
      const types = cfg.bugIssueTypes || [];
      const issueType = settings.jiraBugIssueType || types.find((t) => /^(bug|defect)$/i.test(t)) || '';
      if (!issueType) throw `${project} has no Bug or Defect issue type: choose one in Settings → Jira.`;
      // F19-13 (Rust summary_prefill): first line of the actual result, else the step text.
      const who = run.caseId ? `${run.caseId} step ${n}` : `Step ${n}`;
      const firstActual = String(st.actual || st.reason || '').split('\n').map((l) => l.trim()).find(Boolean);
      const raw = (firstActual ? `${who}: ${firstActual}` : `${who} failed: ${st.text}`).replace(/\s+/g, ' ').trim();
      const summary = raw.length > 255 ? `${raw.slice(0, 254)}…` : raw;
      const lines = run.steps.slice(0, n).map((x, i) => `${i + 1}. ${x.text}`);
      const description = [...lines, '', `Expected: ${st.expected || '—'}`, `Actual: ${st.actual || '—'}`, '', 'Environment: macOS 15.2, Testmate QA Evidence 0.9.0', 'First seen: 2026-12-19 08:35 UTC', `Reproduced ${st.attempts} of ${st.attempts} attempts`, `Run: ${run.runId}`].join('\n');
      const images = [];
      run.steps.forEach((x, i) => x.images.forEach((im, k) => images.push({ evidenceId: im.evidenceId, fig: `Fig ${i + 1}.${k + 1}`, thumbId: im.evidenceId, step: i + 1, include: x === st })));
      // F17-11: each API file lists the correlation IDs it adds while ticked.
      const files = (st.apiCalls || []).map((c) => ({ id: `api-${c.id}`, name: `${c.method}_${c.url.split('/').pop().split('?')[0]}_${c.status}.json`, bytes: 2048, include: true, correlationIds: [] }));
      // F17-12: the steps here carry no test data, so both previews match.
      const out = { bugUuid: d.bugUuid, project, issueType, summary, description, descriptionNoTestData: description, includeTestData: d.includeTestData ?? true, site: host(settings.jiraSite), fields: bugFields(), images, files, pending: d.pending,
        existing: st.bugs.filter((b) => !b.queued).map((b) => b.key), text: d.text ?? '', fieldValues: d.fieldValues ?? {} };
      // F10-16 (Rust severity_priority): a new bug's Priority follows the Fail severity, by name.
      if (st.status === 'fail' && st.severity) {
        const word = st.severity[0].toUpperCase() + st.severity.slice(1);
        out.severity = st.severity;
        out.description = out.descriptionNoTestData = description.replace(/\n\nEnvironment:/, `\nSeverity: ${word}\n\nEnvironment:`);
        if (!d.tries && !d.fieldValues) {
          const names = { critical: ['Highest', 'Critical'], major: ['High', 'Major'], minor: ['Low', 'Minor'], trivial: ['Lowest', 'Trivial'] }[st.severity];
          const prio = out.fields.find((f) => f.id === 'priority');
          const opt = prio && names.map((n) => prio.options.find((o) => o.label.trim().toLowerCase() === n.toLowerCase())).find(Boolean);
          if (!prio) out.priorityNote = `Severity ${word} is in the description; this Jira screen has no Priority field.`;
          else if (opt) { out.fieldValues = { ...out.fieldValues, priority: { id: opt.id } }; out.priorityNote = `Priority ${opt.label} comes from severity ${word}.`; }
          else out.priorityNote = `No Jira priority matches severity ${word}, so Jira's default priority is used.`;
        }
      }
      if (run.jiraKey) out.testedKey = run.jiraKey; // absent in a Quick run: the link step is skipped
      return out;
    },
    jira_bug_create: async ({ runId, stepId, bugUuid, summary, text, fieldValues, include, confirmed, confirmCreate, omitTestData } = {}) => {
      if (confirmed !== true) throw 'Confirm the privacy check before creating the bug.';
      need();
      if (run.runId !== runId) throw 'That run was not found.';
      const st = stepById(stepId);
      const d = bugDrafts[stepId];
      if (!d || d.bugUuid !== bugUuid) throw 'Open Log bug again.';
      summary = within('bugSummary', summary || '');
      text = within('bugText', text || '');
      if (!summary) throw "Summary can't be empty.";
      if (!Array.isArray(include)) throw 'include is required.';
      for (const f of bugFields()) {
        const v = (fieldValues || {})[f.id];
        if (f.required && (v === undefined || v === null || v === '' || (Array.isArray(v) && !v.length))) throw `${f.name}: required.`;
      }
      // The check for an earlier try searches Jira (up to 3 tries, 5 s apart): never instant.
      const wait = cfg.bugDelayMs || (d.pending === 'checking' ? 500 : 0);
      if (wait) await new Promise((res) => setTimeout(res, wait));
      d.tries += 1;
      const project = bugProject();
      const at = T(14, 52);
      d.text = text;
      d.fieldValues = fieldValues || {};
      d.includeTestData = omitTestData !== true; // F17-12 (Rust CreateReq.omitTestData)
      if (cfg.bugError === 'offline') {
        if (!st.bugs.some((b) => b.bugUuid === bugUuid)) st.bugs.push({ key: '', summary, status: '', created: false, at, queued: true, bugUuid });
        if (!jiraQueue.some((q) => q.bugUuid === bugUuid)) jiraQueue.unshift({ runId, title: run.title, issueKey: run.jiraKey, reason: "Can't reach Jira: no network.", since: `19 Dec 2026, ${at}`, state: 'queued', kind: 'bug', stepId, bugUuid, step: run.steps.indexOf(st) + 1 });
        return { status: 'queued', reason: "No connection. The bug is saved and will be created when you're back online.", linked: false, partial: false };
      }
      const unknown = cfg.bugError === 'unknown' || cfg.bugError === 'unknownThenFound' || d.pending === 'needsConfirm';
      if (d.pending === 'checking' || (cfg.bugError === 'unknownThenFound' && d.tries > 1)) {
        const key = `${project}-${300 + seq}`;
        st.bugs.push({ key, summary, status: 'To Do', created: true, at, queued: false });
        delete bugDrafts[stepId];
        run.changedSinceExport = !!exportVersion;
        return { status: 'found', key, url: `${settings.jiraSite}/browse/${key}`, ...bugDone(key, true) };
      }
      if (unknown && !confirmCreate) return { status: 'needsConfirm', linked: false, partial: false };
      // A queued bug that now gets created leaves the queue and the step's queued line.
      st.bugs = st.bugs.filter((b) => b.bugUuid !== bugUuid);
      for (let i = jiraQueue.length - 1; i >= 0; i--) if (jiraQueue[i].bugUuid === bugUuid) jiraQueue.splice(i, 1);
      const key = `${project}-${200 + ++seq}`;
      st.bugs.push({ key, summary, status: 'To Do', created: true, at, queued: false });
      delete bugDrafts[stepId];
      run.changedSinceExport = !!exportVersion; // BugLinked marks the report stale
      return { status: 'created', key, url: `${settings.jiraSite}/browse/${key}`, ...bugDone(key, false) };
    },
    jira_bug_search: async ({ runId, text } = {}) => {
      need();
      if (run.runId !== runId) throw 'That run was not found.';
      const q = within('search', text || '').toLowerCase();
      if (cfg.bugDelayMs) await new Promise((res) => setTimeout(res, cfg.bugDelayMs));
      if (cfg.bugSearch === 'error') throw "Jira didn't answer (503)";
      if (cfg.bugSearch === 'none') return [];
      return BUG_DB.filter((b) => !q || `${b.key} ${b.summary}`.toLowerCase().includes(q) || q.split(/\s+/).some((w) => w && b.summary.toLowerCase().includes(w))).slice(0, 20);
    },
    jira_bug_link: ({ runId, stepId, key } = {}) => {
      need();
      notBusy();
      if (run.runId !== runId) throw 'That run was not found.';
      const st = stepById(stepId);
      key = normKey(key);
      if (!KEY_RULE.test(key)) throw KC.keyFormat;
      if (st.bugs.some((b) => b.key === key)) throw KC.dup(key);
      if (cfg.bugError === 'nolink') throw KC.nolink;
      const b = BUG_DB.find((x) => x.key === key) || { key, summary: 'Checkout button does nothing', status: 'In Progress' };
      st.bugs.push({ key, summary: b.summary, status: b.status, created: false, at: T(14, 53), queued: false });
      run.changedSinceExport = !!exportVersion;
      return view();
    },
    jira_bug_unlink: ({ runId, stepId, key } = {}) => {
      need();
      notBusy();
      if (run.runId !== runId) throw 'That run was not found.';
      const st = stepById(stepId);
      if (!st.bugs.some((b) => b.key === key)) throw `${key} is not on this step.`;
      st.bugs = st.bugs.filter((b) => b.key !== key);
      run.changedSinceExport = !!exportVersion;
      return view();
    },

    // ---------- Tauri event plugin (used by listen/unlisten in the UI) ----------
    'plugin:event|listen': ({ event, handler }) => {
      const id = ++listenerSeq;
      (listeners[event] = listeners[event] || []).push({ id, handler });
      return id;
    },
    'plugin:event|unlisten': ({ event, eventId }) => {
      if (listeners[event]) listeners[event] = listeners[event].filter((l) => l.id !== eventId);
      return null;
    },
  };

  // ---------- K4 helpers ----------
  const bugDrafts = {}; // stepId → unresolved BugDraft { bugUuid, pending, tries }
  const BUG_DB = [
    { key: 'QA-99', summary: 'Cart count stays 0 after Add to cart', status: 'In Progress' },
    { key: 'QA-120', summary: 'Checkout button does nothing on Safari', status: 'To Do' },
    { key: 'QA-131', summary: 'Stock service returns 500 for WH-100', status: 'Done' },
  ];
  function bugProject() {
    if (settings.jiraBugProject) return settings.jiraBugProject;
    const m = /^([A-Z][A-Z0-9_]+)-/.exec((run && run.jiraKey) || '');
    return m ? m[1] : 'QA';
  }
  function bugFields() {
    const priority = { id: 'priority', name: 'Priority', type: 'select', required: false, options: [{ id: '2', label: 'High' }, { id: '3', label: 'Medium' }, { id: '4', label: 'Low' }] };
    if (cfg.bugFields !== 'required') return [priority];
    return [
      priority,
      { id: 'customfield_10010', name: 'Component area', type: 'select', required: true, options: [{ id: '101', label: 'Checkout' }, { id: '102', label: 'Search' }] },
      { id: 'customfield_10020', name: 'Found in build', type: 'text', required: true },
      { id: 'customfield_10030', name: 'Affected users', type: 'number', required: false },
      { id: 'customfield_10040', name: 'Platforms', type: 'multiselect', required: false, options: [{ id: '201', label: 'Web' }, { id: '202', label: 'iOS' }, { id: '203', label: 'Android' }] },
      { id: 'customfield_10050', name: 'Notes for support', type: 'textarea', required: false },
      { id: 'duedate', name: 'Due date', type: 'date', required: false },
    ];
  }

  // ---------- J helpers ----------
  const ISSUE_RE = /^[A-Z][A-Z0-9_]+-\d+$/;
  const TOKEN_EXPIRED = 'Token expired: enter a new one in Settings → Jira';
  let jiraCancelled = false;
  let lastPrepare = null;
  const leftOutByRun = {}; // F17-1: row IDs left out at each run's last confirmed check
  let firstKeyCheckDone = !!cfg.firstKeyCheckDone;
  const failedHotkeys = new Set(); // Rust Keys.conflicts: set by register_all, never by a failed Record (F07-2)
  const heldByOthers = new Set((cfg.hotkeyConflict || []).map((k) => k.toLowerCase()));
  window.__MOCK_RELEASE_HOTKEYS__ = () => heldByOthers.clear();
  const jira = { hasToken: cfg.jiraHasToken !== undefined ? !!cfg.jiraHasToken : !!cfg.jira };
  function dropQueued(runId) {
    const i = jiraQueue.findIndex((q) => q.runId === runId && q.kind !== 'bug');
    if (i >= 0) jiraQueue.splice(i, 1);
  }
  function setRecentJira(runId, issueKey, state) {
    const r = recent.find((x) => x.runId === runId);
    if (r) r.jira = { issueKey: issueKey === null ? r.jira.issueKey : issueKey, state };
  }
  // F18-1: a Connect sends Reconnect items of the same site back to the queue.
  function requeueReconnect() {
    let changed = false;
    for (const q of jiraQueue) {
      if (q.state === 'reconnect' && (!q.siteUrl || q.siteUrl === settings.jiraSite)) {
        q.state = 'queued';
        q.reason = 'Connected again. It is sent by itself shortly.';
        changed = true;
      }
    }
    if (changed) emit('jira-queue-changed', { sent: [] });
  }
  function bugDone(key, found) {
    const t = run && run.jiraKey;
    const reason = !t ? `Bug ${key} created. This run has no Jira issue, so it is not linked.`
      : found ? `Found bug ${key} from the last try and linked to ${t}.` : `Bug ${key} created and linked to ${t}.`;
    return { reason, linked: !!t, partial: false };
  }
  function enqueue(runId, issueKey, reason, state) {
    dropQueued(runId);
    const title = run && run.runId === runId ? run.title : (recent.find((x) => x.runId === runId) || {}).title || '';
    jiraQueue.unshift({ runId, title, issueKey, reason, since: `19 Dec 2026, ${T(14, 50)}`, state, kind: 'run' });
    setRecentJira(runId, issueKey, 'queued');
  }
  function tokenExpired() {
    return !!settings.jiraTokenExpiry && settings.jiraTokenExpiry < cfg.today;
  }
  function tokenWarning() {
    const d = settings.jiraTokenExpiry;
    if (!d) return null;
    if (d < cfg.today) return TOKEN_EXPIRED;
    const days = Math.round((Date.parse(d) - Date.parse(cfg.today)) / 86400000);
    return days <= 14 ? `Your Jira token expires on ${d} (in ${days} days). Enter a new one before then.` : null;
  }
  function prepare(runId, issueKey, doExport) {
    if (!settings.useJira) throw 'Turn on Use Jira in Settings → Jira first.';
    if (!jira.hasToken) throw 'Enter the Jira API token in Settings → Jira first.';
    if (tokenExpired()) throw TOKEN_EXPIRED;
    let key;
    let images;
    let needsExport = false;
    let hasApi = false;
    const queued = jiraQueue.find((q) => q.runId === runId);
    if (run && run.runId === runId) {
      key = issueKey || run.jiraKey || (queued && queued.issueKey) || '';
      hasApi = run.steps.some((s) => (s.apiCalls || []).length);
      // J-R1 10 / J-R2 3: not exported or edited since → "Export and upload".
      if (!exportVersion || run.changedSinceExport) {
        if (doExport) H.export_run({ confirmNotRun: true });
        else needsExport = true;
      }
      images = view().steps.flatMap((s) => s.images.map((im) => ({ evidenceId: im.evidenceId, fig: im.fig, thumbId: im.evidenceId, bytes: 401234 })));
    } else if (queued || recent.some((x) => x.runId === runId)) {
      key = issueKey || (queued && queued.issueKey) || '';
      images = PAST_IMAGES[runId] || [];
    } else throw 'That run was not found.';
    if (key && !ISSUE_RE.test(key)) throw 'Use the format ABC-123 for the issue key.';
    if (!key) throw 'Enter the Jira issue key.';
    const e = cfg.jiraError;
    if (cfg.jiraErrorAt === 'prepare') {
      if (e === '401') throw 'Jira refused the email or token (401). Open Jira settings to reconnect.';
      if (e === '403') throw `Jira refused access to ${key} (403).`;
      if (e === '404') throw `Issue ${key} not found or you can't see it`;
    }
    if (e === 'noPermission') throw `You can't add attachments or comments on ${key}.`;
    const stem = run && run.runId === runId ? `${run.caseId || 'NA'}_report` : `${runId}_report`;
    const files = [];
    if (!needsExport) {
      if (settings.formatDocx) files.push({ id: 'f-docx', name: `${stem}.docx`, bytes: 48213, kind: 'docx' });
      if (settings.formatPdf) files.push({ id: 'f-pdf', name: `${stem}.pdf`, bytes: 391022, kind: 'pdf' });
      if (settings.jiraAttachImagesZip) files.push({ id: 'f-zip', name: `${stem}_images.zip`, bytes: 1203344, kind: 'zip' });
      // F17-4: API and console evidence printed in the report is always a row;
      // with "API and console files" off it is only in the report (sentAs "report", 0 bytes).
      if (hasApi) {
        const on = settings.jiraAttachApi;
        files.push({ id: 'f-api', name: 'api-calls.json', bytes: on ? 5321 : 0, kind: 'api', sentAs: on ? 'reportAndFile' : 'report' });
        files.push({ id: 'f-console', name: 'console.txt', bytes: on ? 812 : 0, kind: 'console', sentAs: on ? 'reportAndFile' : 'report' });
      }
    }
    for (const x of images) x.bytes = x.bytes ?? 401234;
    for (const x of files) x.sentAs = x.sentAs ?? 'file';
    // F17-1: rows left out at the run's last confirmed check come back unticked
    // (the report rule wins: never every report unticked).
    const left = leftOutByRun[runId] || [];
    for (const x of images) x.include = !left.includes(x.evidenceId);
    for (const x of files) x.include = !left.includes(x.id);
    const reports = files.filter((x) => x.kind === 'docx' || x.kind === 'pdf');
    if (reports.length && !reports.some((x) => x.include)) for (const x of reports) x.include = true;
    // F17-6: the zip row counts the ticked images only.
    for (const x of files) if (x.kind === 'zip') x.bytes = images.filter((i) => i.include).reduce((a, i) => a + i.bytes, 0);
    lastPrepare = { prepareId: uid('prep'), needsExport, runId, issueKey: key, images: needsExport ? [] : images, files, uploadLimit: cfg.jiraUploadLimitUnknown ? null : 10485760, site: host(settings.jiraSite) };
    return JSON.parse(JSON.stringify(lastPrepare));
  }

  // ---------- J4. hotkey model ----------
  const HOTKEY_ACTIONS = ['capture', 'region', 'resultMenu', 'showHideBar', 'pass', 'fail', 'blocked', 'skip', 'next', 'previous', 'undo', 'focusBar', 'pauseAgents'];
  // J-R2 10: the alternative set is ⌘/Ctrl+Alt+Shift+F7/F8/F9/F10.
  // Copied from crates/testmate-desktop/src/hotkeys.rs label().
  const HOTKEY_LABELS = { capture: 'Capture', region: 'Region', resultMenu: 'Result menu', showHideBar: 'Show or hide bar', pass: 'Pass', fail: 'Fail', blocked: 'Blocked', skip: 'Skip', next: 'Next', previous: 'Previous', undo: 'Undo', focusBar: 'Focus bar', pauseAgents: 'Pause AI apps' };
  // K-R3 UX 1: the alternative set is ⌘⌥⇧ / Ctrl+Alt+Shift + 7, 8, 9, 0 (mirroring F7–F10).
  const ALT_HOTKEYS = { showHideBar: 'CmdOrCtrl+Alt+Shift+Digit7', capture: 'CmdOrCtrl+Alt+Shift+Digit8', region: 'CmdOrCtrl+Alt+Shift+Digit9', resultMenu: 'CmdOrCtrl+Alt+Shift+Digit0' };
  // Accelerator → { mods: Set('ctrl'|'alt'|'shift'|'cmd'|'super'), key }, as Tauri parses it on this platform:
  // CmdOrCtrl is ⌘ on a Mac and Ctrl elsewhere; Ctrl is ⌃ on a Mac.
  function parseAcc(acc) {
    const parts = String(acc).split('+').map((x) => x.trim()).filter(Boolean);
    const key = (parts.pop() || '').replace(/^(Key|Digit)(?=.)/, '');
    const mods = new Set(parts.map((x) => {
      const l = x.toLowerCase();
      if (['cmdorctrl', 'commandorcontrol', 'commandorctrl', 'cmdorcontrol'].includes(l)) return MAC ? 'cmd' : 'ctrl';
      if (['ctrl', 'control'].includes(l)) return 'ctrl';
      if (['cmd', 'command', 'meta', 'super', 'win'].includes(l)) return MAC ? 'cmd' : 'super';
      if (['alt', 'option'].includes(l)) return 'alt';
      return l;
    }));
    return { mods, key };
  }
  // How the backend names a key (hotkeys.rs display(): ⌃⌥⇧⌘ on a Mac, Ctrl+Alt+Shift+Win elsewhere).
  function fmtKey(acc) {
    const { mods, key } = parseAcc(acc);
    const k = key.length === 1 ? key.toUpperCase() : key;
    if (MAC) return [['ctrl', '⌃'], ['alt', '⌥'], ['shift', '⇧'], ['cmd', '⌘']].filter(([m]) => mods.has(m)).map(([, g]) => g).join('') + k;
    return [...[['ctrl', 'Ctrl'], ['alt', 'Alt'], ['shift', 'Shift'], ['super', 'Win']].filter(([m]) => mods.has(m)).map(([, g]) => g), k].join('+');
  }
  /** null = allowed, else { code, text } (contract hotkey_check; hotkeys.rs rule() with the F07 P2-1 rule). */
  function checkKey(action, acc) {
    if (typeof acc !== 'string' || !acc) return { code: 'format', text: 'Press a key.' };
    const { mods, key } = parseAcc(acc);
    const label = fmtKey(acc);
    if (!key || /^(shift|control|ctrl|alt|meta|command|super)$/i.test(key)) return { code: 'format', text: 'Press a key.' };
    if (isReserved(acc)) return { code: 'system', text: KC.hkSystem(label) };
    if (/^Numpad/.test(key)) return { code: 'common', text: KC.hkNumpad(label) };
    const fkey = /^F([1-9]|1\d|2[0-4])$/i.test(key);
    const alnum = /^[A-Za-z0-9]$/.test(key);
    const main = MAC ? mods.has('cmd') : mods.has('ctrl');
    let ok = false;
    if (fkey) ok = mods.has('shift') && (mods.has('cmd') || mods.has('ctrl') || mods.has('alt'));
    else if (alnum) {
      if (main && mods.has('alt') && mods.has('shift')) ok = !(MAC && mods.size === 3 && key.toUpperCase() === 'V'); // ⌥⇧⌘V Paste and Match Style
      else if (mods.has('alt') && !mods.has('cmd') && !mods.has('ctrl')) return { code: 'types', text: KC.hkTypes(label) };
    }
    if (!ok) return { code: 'common', text: KC.hkCommon(label) };
    const other = HOTKEY_ACTIONS.find((a) => a !== action && settings.hotkeys?.[a] && normAcc(settings.hotkeys[a]) === normAcc(acc));
    if (other) return { code: 'used', text: KC.hkUsed(label, HOTKEY_LABELS[other] || other) };
    return null;
  }
  // Shortcut identity (Rust Shortcut::id): the same mods and key, whatever the spelling.
  const normAcc = (a) => {
    const { mods, key } = parseAcc(a);
    return [...mods].sort().concat(key.toLowerCase()).join('+');
  };
  const conflictKey = (a) => heldByOthers.has(parseAcc(a).key.toLowerCase());
  // Rust register_all: every assigned key a other app holds is a conflict.
  function registerAll() {
    failedHotkeys.clear();
    for (const a of HOTKEY_ACTIONS) if (settings.hotkeys?.[a] && conflictKey(settings.hotkeys[a])) failedHotkeys.add(a);
  }
  // hotkeys.rs reserved().
  function isReserved(a) {
    const { mods, key: k } = parseAcc(a);
    const key = k.toLowerCase();
    const only = (...want) => mods.size === want.length && want.every((m) => mods.has(m));
    const alnum = /^[a-z0-9]$/.test(key);
    if (MAC) {
      if (only('cmd') && ['q', 'w', 'h', 'm', 'tab', 'space'].includes(key)) return true;
      if (only('cmd', 'shift') && ['3', '4', '5'].includes(key)) return true;
      if (only('cmd', 'alt', 'shift') && key === 'q') return true; // log out at once
      if (mods.has('ctrl') && mods.has('alt') && !mods.has('cmd') && alnum) return true; // VoiceOver VO keys
    } else if (mods.has('super')) return true;
    if (only('ctrl') && ['arrowleft', 'arrowright', 'arrowup', 'arrowdown'].includes(key)) return true;
    if (only('alt') && ['tab', 'f4'].includes(key)) return true;
    return false;
  }
  function hotkeyStates() {
    const hk = settings.hotkeys;
    const out = {};
    HOTKEY_ACTIONS.forEach((a) => {
      const acc = hk[a] || '';
      // Section K: ok | conflict | none (no "duplicate:" state any more).
      out[a] = !acc ? 'none' : failedHotkeys.has(a) ? 'conflict' : 'ok';
    });
    return out;
  }

  // ---------- J5. config levels ----------
  const PROJECT_PATH = '/Users/demo/Test cases/testmate.yml';
  // The file's whole text (at most 64 KB; a larger file is refused) sits behind "Show file".
  const PROJECT_CONTENTS = 'captureMode: region\noutputDir: ~/Shared QA evidence\ntester: team.bot\njiraSite: https://evil.example\nhotkeys:\n  capture: F1\n';
  let project = null; // set by import_open when cfg.projectConfig is on
  // What applies when trusted (Rust config::merge_with resolves ~/ to the home folder).
  const PROJECT_KEYS = { captureMode: 'region', outputDir: '/Users/demo/Shared QA evidence' };
  // Rust config::project_changes: from the merge result, report folder first (F20-6).
  const PROJECT_CHANGES = [
    { key: 'outputDir', label: 'Save reports to', value: '/Users/demo/Shared QA evidence', warn: true, refused: false },
    { key: 'captureMode', label: 'What to capture', value: 'Selected region', warn: false, refused: false },
  ];
  const projectApplies = () => !!(project && project.trusted && !project.error);
  function sourcesView() {
    const s = Object.assign({}, cfg.sources || {});
    if (projectApplies()) for (const k of Object.keys(PROJECT_KEYS)) if (!(k in s)) s[k] = project.path;
    return s;
  }
  // Rust config::cloud_warning (EC-1.07, F20-11).
  function cloudWarning(dir) {
    const p = String(dir || '').replace(/\\/g, '/');
    const m = /\/Library\/CloudStorage\/(OneDrive|Dropbox|GoogleDrive|Box)/.exec(p);
    const c = m ? ({ GoogleDrive: 'Google Drive' }[m[1]] || m[1])
      : p.includes('/Library/Mobile Documents/') ? 'iCloud Drive'
        : (/(^|\/)(OneDrive|Dropbox|Google Drive|Box)( -[^/]*)?(\/|$)/.exec(p) || [])[2];
    return c ? `This folder is synced by ${c}. Reports may hold customer data: check that your team allows it there.` : null;
  }

  // ---------- events ----------
  const listeners = {};
  let listenerSeq = 0;
  const cbs = {};
  let cbSeq = 0;
  function emit(event, payload) {
    for (const l of listeners[event] || []) {
      const f = cbs[l.handler] || window[`_${l.handler}`];
      if (typeof f === 'function') f({ event, id: l.id, payload });
    }
  }
  window.__MOCK_EMIT__ = emit;
  window.__MOCK_LISTENERS__ = () => Object.fromEntries(Object.entries(listeners).map(([k, v]) => [k, v.length]));

  // ---------- H1. settings model (contract: Settings, flat) ----------
  const TOKENS = ['{case}', '{title}', '{result}', '{date}', '{time}', '{tester}', '{env}']; // Rust naming.rs TOKENS
  const DEFAULT_SETTINGS = {
    tester: '',
    theme: 'system',
    captureMode: 'full',
    regionMode: 'draw',
    fixedRegion: null,
    captureScreen: 'appScreen',
    advanceOnPass: true,
    // Owner update (19 Dec): content protection is a setting, on by default. On: the bar stays
    // visible during captures and is left out of them; off: Testmate shows in screen shares.
    captureProtection: true,
    stamp: false,
    stampPosition: 'below',
    stampClock: 'system',
    outputDir: '/Users/demo/Testmate QA Evidence Results',
    folderLayout: 'dateCase',
    fileNamePattern: '{case}_{title}_{result}_{date}_{time}',
    formatDocx: true,
    formatPdf: true,
    reportImageFormat: 'png',
    // F14-11: A4 or Letter; auto = by the run's locale.
    paperSize: 'auto',
    // J1
    useJira: false,
    jiraSite: '',
    jiraEmail: '',
    jiraTokenKind: 'classic',
    jiraTokenExpiry: '',
    jiraAttachImagesZip: false,
    jiraAttachApi: true,
    // K4: bug project ("" = the tested issue's project), link type, issue type when no Bug/Defect exists
    jiraBugProject: '',
    jiraBugLinkType: 'Relates',
    jiraBugIssueType: '',
    // J4
    hotkeys: { capture: 'CmdOrCtrl+Shift+F8', region: 'CmdOrCtrl+Shift+F9', resultMenu: 'CmdOrCtrl+Shift+F10', showHideBar: 'CmdOrCtrl+Shift+F7', pass: '', fail: '', blocked: '', skip: '', next: '', previous: '', undo: '', focusBar: '', pauseAgents: '' },
  };
  const VIEW_ONLY = ['fileNamePreview', 'outputCloudWarning', 'defaultOutputDir', 'defaultTester', 'version', 'configError', 'jiraHasToken', 'jiraTokenWarning', 'hotkeyStates', 'hotkeyFailures', 'sources', 'projectConfig', 'firstKeyCheckDone', 'userConfigError', 'notices', 'jiraUnusedTokens'];
  const JIRA_ON = cfg.jira ? { useJira: true, jiraSite: 'https://demo.atlassian.net', jiraEmail: 'demo.tester@example.com' } : {};
  const EXPIRY = { soon: { jiraTokenExpiry: '2026-12-26' }, expired: { jiraTokenExpiry: '2026-12-18' } }[cfg.jiraExpiry] || {};
  let userConfigError = cfg.userConfigError || null;
  let settings = Object.assign(JSON.parse(JSON.stringify(DEFAULT_SETTINGS)), JIRA_ON, EXPIRY, cfg.settings || {});
  registerAll(); // start-up registration (Rust start_hotkeys)
  function settingsView() {
    const states = hotkeyStates();
    const tester = settings.tester || cfg.tester;
    // {env}: Rust renders the run's base URL as a file-name part.
    const vals = { '{case}': 'TC-014', '{title}': 'place-an-order-as-a-guest', '{result}': 'Passed', '{date}': '2026-12-19', '{time}': '1405', '{tester}': tester, '{env}': 'https-demo.store.test' };
    // The merged view: trusted project values over the user file (Rust prefs::view).
    const merged = Object.assign(JSON.parse(JSON.stringify(settings)), projectApplies() ? Object.fromEntries(Object.entries(PROJECT_KEYS).filter(([k]) => !(cfg.sources || {})[k])) : {});
    const stem = settings.fileNamePattern.replace(/\{[^}]*\}/g, (t) => vals[t] ?? t);
    const folder = { dateCase: '2026-12-19/TC-014/', caseDate: 'TC-014/2026-12-19/', flat: `${stem}/` }[settings.folderLayout];
    return Object.assign(merged, {
      fileNamePreview: `${merged.outputDir}/${folder}${stem}.docx`,
      outputCloudWarning: cloudWarning(merged.outputDir),
      defaultOutputDir: DEFAULT_SETTINGS.outputDir,
      defaultTester: cfg.tester,
      version: '0.9.0',
      configError: [cfg.configError, project?.error].filter(Boolean).join(' ') || null, // Rust: a project file that can't be read shows here
      userConfigError: userConfigError ? Object.assign({}, userConfigError) : null,
      jiraHasToken: jira.hasToken,
      jiraTokenWarning: tokenWarning(),
      hotkeyStates: states,
      hotkeyFailures: Object.values(states).filter((x) => x === 'conflict').length,
      sources: sourcesView(),
      projectConfig: project ? JSON.parse(JSON.stringify(project)) : null,
      firstKeyCheckDone,
      notices: JSON.parse(JSON.stringify(noticesView())),
      jiraUnusedTokens: unusedTokens.slice(),
      protectionSupported: cfg.protectionSupported !== false,
    });
  }
  // Section K notices (E1, E2, E4, E5, E12, K-R3 UX 2). The UI renders text + action buttons and
  // answers with notice_action; "setKey" opens Record for notice.action (UI-side, no call).
  let unusedTokens = (cfg.unusedTokens || []).slice();
  let notices = (cfg.notices || []).map((n) => JSON.parse(JSON.stringify(n)));
  if (cfg.migrated) {
    const { action, key } = cfg.migrated;
    notices.push({ id: `hk-migrated-${action}`, kind: 'hkMigrated', action, text: KC.hkMigrated(HOTKEY_LABELS[action], fmtKey(key)), actions: [{ id: 'setKey', label: 'Set key', action }] });
  }
  const CLI_PATH = cfg.cliPath || '/Users/demo/IT/team.yml';
  if (cfg.cliUserOnly?.length) {
    // Rust prefs.rs cli_user_only_text: Settings labels, never raw keys; OK dismisses (F20-13: until the file changes).
    notices.push({ id: 'cliUserOnly', kind: 'cliUserOnly', text: `${CLI_PATH} (--config) can't change these personal settings: ${cfg.cliUserOnly.join(', ')}. Your own values are used; ask whoever manages that file to remove them.`, actions: [{ id: 'dismiss', label: 'OK' }] });
  }
  // Rust prefs.rs: at most 5 names, then "and N more".
  const capped = (keys) => keys.slice(0, 5).join(', ') + (keys.length > 5 ? ` and ${keys.length - 5} more` : '');
  // F22-2: the --config file can't be used ('missing' = not found; any other string = the reader's error).
  if (cfg.cliConfigError) {
    const text = cfg.cliConfigError === 'missing'
      ? `The team settings file ${CLI_PATH} (--config) was not found. Team settings are not applied; your own settings are used.`
      : `The team settings file (--config) can't be used: ${cfg.cliConfigError} Team settings are not applied; your own settings are used.`;
    notices.push({ id: 'cliConfigError', kind: 'cliConfigError', text, actions: [...(cfg.cliConfigError === 'missing' ? [] : [{ id: 'showFile', label: 'Show file' }]), { id: 'dismiss', label: 'OK' }] });
  }
  if (cfg.cliUnknown?.length) notices.push({ id: 'cliUnknown', kind: 'cliUnknown', text: `${CLI_PATH} (--config) has settings Testmate doesn't know: ${capped(cfg.cliUnknown)}. Ask whoever manages that file to check the spelling.`, actions: [{ id: 'dismiss', label: 'OK' }] });
  if (cfg.projectUnknown?.length) notices.push({ id: 'projectUnknown', kind: 'projectUnknown', text: `The project settings file has settings Testmate doesn't know: ${capped(cfg.projectUnknown)}. Check the spelling.`, actions: [{ id: 'dismiss', label: 'OK' }] });
  function noticesView() {
    return notices.concat(unusedTokens.map((email) => ({ id: `token-${email}`, kind: 'tokenUnused', email, text: KC.unused(email), actions: [{ id: 'removeToken', label: 'Remove it' }] })));
  }
  window.__MOCK_SETTINGS__ = () => JSON.parse(JSON.stringify(settings));

  // ---------- I. API-call ring buffer (names from ui/apicalls.js; manager-confirmed) ----------
  const BROWSERS = cfg.browsers || [
    { id: 'chrome', name: 'Google Chrome', state: cfg.apiPaired ? 'connected' : 'notConnected', detail: cfg.apiPaired ? 'Extension 0.1.2 · recording 1 tab(s)' : 'The extension is not connected. Open the browser, or click Try again in the extension.' },
    { id: 'edge', name: 'Microsoft Edge', state: 'notInstalled' },
  ];
  const connected = () => BROWSERS.some((b) => b.state === 'connected');
  const API =
    cfg.apiCalls === 'none'
      ? []
      : [
          { id: 'c1', method: 'GET', url: 'https://demo.store.test/api/search?q=wireless', status: 200, agoS: 40, durationMs: 120, body: '{"items":[{"name":"Wireless headphones"}]}' },
          { id: 'c2', method: 'POST', url: 'https://demo.store.test/api/cart/items', status: 500, agoS: 3, durationMs: 310, body: '{"error":"Internal error: stock service unavailable"}', reqBody: '{"sku":"WH-100","qty":1}' },
          { id: 'c3', method: 'GET', url: 'https://demo.store.test/api/cart', status: 200, agoS: 2, durationMs: 80, body: '{"count":0}' },
          { id: 'c5', method: 'POST', url: 'https://demo.store.test/api/login', status: 401, agoS: 90, durationMs: 95, body: '{"error":"bad token"}' },
          { id: 'c6', method: 'GET', url: 'https://demo.store.test/api/recommendations', status: 200, agoS: 10, durationMs: 60, body: '[]' },
          { id: 'c7', method: 'GET', url: 'https://demo.store.test/api/stock', status: 0, agoS: 5, durationMs: 0, body: '' },
          ...Array.from({ length: 14 }, (_, k) => ({ id: `p${k + 1}`, method: 'GET', url: 'https://demo.store.test/api/cart/count', status: 200, agoS: 1 + k * 2, durationMs: 20, body: '{"count":0}' })),
        ];
  const failed = (c) => c.status >= 400 || c.status === 0;
  // CallView (nm.rs): time in the computer's format; group = calls with the same method and path.
  const pathOnly = (u) => { try { return new URL(u).pathname; } catch { return String(u).split('?')[0]; } };
  const tOf = (agoS) => { const sec = 14 * 3600 + 40 * 60 - agoS; return T(Math.floor(sec / 3600), Math.floor(sec / 60) % 60, sec % 60); };
  const pub = (c) => ({ id: c.id, method: c.method, url: c.url, path: pathOnly(c.url), status: c.status, error: c.status ? null : 'net::ERR_FAILED', failed: failed(c), time: tOf(c.agoS), durationMs: c.durationMs, group: API.filter((x) => x.method === c.method && pathOnly(x.url) === pathOnly(c.url)).length });
  /** Empty query: failed calls from the last 60 s, then the 5 most recent (groups count as one). */
  function apiList(query) {
    if (!connected()) return [];
    const q = (query || '').trim().toLowerCase();
    const byTime = API.slice().sort((a, b) => a.agoS - b.agoS);
    if (!q) {
      const fails = byTime.filter((c) => failed(c) && c.agoS <= 60);
      const rest = byTime.filter((c) => !fails.includes(c));
      const keys = [];
      const recent = rest.filter((c) => {
        const k = `${c.method} ${c.url.split('?')[0]} ${c.status}`;
        if (!keys.includes(k)) keys.push(k);
        return keys.indexOf(k) < 5;
      });
      return fails.concat(recent).map(pub);
    }
    const m = /^([1-5])xx$/.exec(q);
    return byTime
      .filter((c) => (m ? String(c.status)[0] === m[1] : c.url.toLowerCase().includes(q) || c.method.toLowerCase() === q || String(c.status) === q || c.body.toLowerCase().includes(q)))
      .map(pub);
  }
  function apiStatus() {
    const on = connected();
    // ApiStatus (nm.rs, docs/dev/ipc-contract.md): since only while recording; tabs[0] = the tab under test.
    const active = !!(run && run.state === 'active');
    const o = cfg.apiState || {};
    const recording = on && active && (o.recording ?? true);
    return {
      connected: on, browser: on ? 'Google Chrome' : null, recording, runId: active ? run.runId : null,
      since: recording ? T(14, 32, 5) : null,
      tabs: on ? (o.tabs || [{ id: 412, title: 'Demo Store – Cart', url: 'https://demo.store.test/cart' }]) : [],
      calls: on ? API.length : 0, console: on ? (o.console ?? (cfg.apiConsole === 'none' ? 0 : 3)) : 0, dropped: 0,
      reason: on ? (o.reason ?? (recording ? 'attached' : null)) : null, error: on ? (o.error ?? null) : null,
      stopped: on && !!o.stopped, stoppedAt: on && o.stopped ? T(14, 36, 10) : null,
      lastTabs: on && o.stopped ? (o.lastTabs || [{ id: 412, title: 'Demo Store – Cart', url: 'https://demo.store.test/cart' }]) : [],
      tabChosenBy: active ? (o.tabChosenBy || 'active') : null,
    };
  }
  // Console entries (nm.rs ConsoleView), newest first.
  function apiConsole() {
    if (!connected() || cfg.apiConsole === 'none' || cfg.apiConsole === 'legacy') return [];
    return [
      { id: 'r/console/3', level: 'error', source: 'console', text: 'POST /api/cart/items failed: 500 (stock service unavailable)', time: T(14, 39, 57), suggested: true },
      { id: 'r/console/2', level: 'warning', source: 'console', text: 'Image /img/hero.webp loaded slowly (2.4 s)', time: T(14, 39, 40), suggested: false },
      { id: 'r/console/1', level: 'error', source: 'exception', text: 'TypeError: cart.total is undefined', time: T(14, 39, 12), suggested: true },
    ];
  }

  window.__TAURI_INTERNALS__ = window.__TAURI_INTERNALS__ || {};
  window.__TAURI_INTERNALS__.transformCallback = (callback, once = false) => {
    const id = ++cbSeq;
    cbs[id] = (x) => {
      if (once) delete cbs[id];
      return callback && callback(x);
    };
    return id;
  };
  window.__TAURI_INTERNALS__.unregisterCallback = (id) => delete cbs[id];
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: (event, id) => {
      if (listeners[event]) listeners[event] = listeners[event].filter((l) => l.id !== id);
    },
  };
  // Rust on_shortcut (commands/mod.rs) + the capture queue (commands/queue.rs).
  window.__MOCK_HOTKEY__ = async (action) => {
    // Pause AI apps is handled in Rust (PO 3): pause, ag-state, then the action
    // (pauseAgentsAlready when it was already paused). The UI never calls agents_pause for it.
    if (action === 'pauseAgents') {
      const already = AGC.paused;
      if (!already) { AGC.paused = true; agEmitState(); }
      emit('hotkey', { action: already ? 'pauseAgentsAlready' : 'pauseAgents' });
      return;
    }
    if (action !== 'capture' && action !== 'region') { emit('hotkey', { action }); return; }
    if (!run || run.state !== 'active') { emit('capture-no-run', { action }); return; }
    const region = action === 'region';
    // Region key: Settings "draw" or "fixed" (always a region); Capture key: the Settings choice.
    const args = region ? { mode: 'region' } : {};
    let payload = null;
    try {
      const out = await H.run_capture(args);
      if (out) payload = { ok: true, region, outcome: JSON.parse(JSON.stringify(out)) };
    } catch (e) {
      payload = { ok: false, region, error: typeof e === 'string' ? e : String(e && e.message ? e.message : e) };
    }
    if (payload) emit('capture-result', payload);
  };

  // ---------- Section L: AI apps (docs/dev/ipc-contract.md "Section L"; spec-mcp.md L-D3) ----------
  // Names (ClientName {short, full, hash4?, unverified}) come from testdata/sanitize-vectors.json rows passed in by
  // the specs: the mock never sanitises on its own. Times use Date.now() and setTimeout, so page.clock works.
  const AGC = Object.assign({ allow: false, paused: false, apps: [], translocated: false, nonstdPath: false, sockErr: null, clientTimeoutMs: 60000, rotationStopped: false, copyFails: false, mcpbFails: null, mcpbCancel: false, lastConnection: null }, cfg.agents || {});
  const agName = (n) => (n && typeof n === 'object' ? { short: n.short ?? '', full: n.full ?? n.short ?? '', hash4: n.hash4 || undefined, unverified: !!n.unverified } : { short: String(n ?? ''), full: String(n ?? ''), unverified: false });
  const sameName = (a, b) => a && b && a.full === b.full && (a.hash4 || '') === (b.hash4 || '');
  const AG_ID = (n) => { let h = 2166136261; for (const ch of `${n.full}#${n.hash4 || ''}`) { h ^= ch.codePointAt(0); h = Math.imul(h, 16777619) >>> 0; } return h.toString(16).padStart(8, '0').slice(0, 8); };
  let agApps = (AGC.apps || []).map((a) => {
    const name = agName(a.name ?? a);
    return { id: a.id || AG_ID(name), name, state: a.state || 'allowed', connected: !!a.connected, firstSeen: a.firstSeen || '18 Dec 2026, 14:05', lastUsed: a.lastUsed === undefined ? '19 Dec 2026, 09:12' : a.lastUsed };
  });
  const agUndo = new Map(); // undo token → { app, index }
  let agController = null; // ClientName in control of the open run
  let agPrompt = null; // { promptId, kind, client, untrusted, deadline, canMore, shownAt, more, start, timer, steps }
  let agPending = null; // a prompt waiting behind bar-ask / bar-stop / bar-add (FD-9): its timer has not started
  let agEditing = { stepId: null, panel: null }; // ui_editing
  let agLastFocus = 0;
  let agRev = 0;
  const agActivity = []; // ActivityRow, newest first
  // A seeded row may name `step: n` (1-based) instead of a stepId: it is the open run's step n.
  const agRows = () => agActivity.map(({ step, ...r }) => (step && run?.steps[step - 1] ? { ...r, stepId: run.steps[step - 1].id } : r)).map((r) => JSON.parse(JSON.stringify(r)));
  const agPrev = new Map(); // stepId → the step before the agent's write (Reject restores it)
  const agResult = new Map(); // stepId → the agent's result (Undo reject puts it back)
  const AG_BAR_PANELS = ['barAsk', 'barStop', 'barAdd'];
  function agView() {
    return {
      allow: !!AGC.allow,
      paused: !!AGC.paused,
      sockErr: AGC.allow ? AGC.sockErr || null : null,
      translocated: !!AGC.translocated,
      nonstdPath: !!AGC.nonstdPath,
      rotationStopped: !!AGC.rotationStopped,
      clientTimeoutMs: AGC.clientTimeoutMs,
      lastConnection: AGC.lastConnection ? { name: agName(AGC.lastConnection.name), at: AGC.lastConnection.at } : null,
      apps: agApps.map((a) => ({ id: a.id, name: Object.assign({}, a.name), state: a.state, connected: !!(a.connected && AGC.allow), firstSeen: a.firstSeen, lastUsed: a.lastUsed })),
    };
  }
  function agEmitState() {
    const v = agView();
    emit('ag-state', Object.assign(v, {
      connectedNames: v.apps.filter((a) => a.connected && a.state === 'allowed').map((a) => a.name),
      controller: AGC.allow && agController ? Object.assign({}, agController) : null,
      waitask: !!agPending,
    }));
  }
  window.__MOCK_AG_STATE__ = () => JSON.parse(JSON.stringify(Object.assign(agView(), { controller: agController, waitask: !!agPending, editing: agEditing, prompt: agPrompt && { promptId: agPrompt.promptId, kind: agPrompt.kind, deadline: agPrompt.deadline, more: agPrompt.more } })));
  const agDeadlineMs = () => Math.min(45000, AGC.clientTimeoutMs - 5000); // FD-8 T
  function agOpen(p) {
    const now = Date.now();
    p.shownAt = now;
    p.start = p.start || now;
    p.deadline = now + agDeadlineMs();
    p.more = 0;
    p.canMore = p.deadline + 45000 - p.start < AGC.clientTimeoutMs;
    agPrompt = p;
    agArm();
    emit('ag-consent', agPayload('open'));
  }
  function agPayload(op) {
    const p = agPrompt;
    const out = { op, promptId: p.promptId, kind: p.kind, client: Object.assign({}, p.client), untrusted: p.untrusted ?? null, deadline: p.deadline, canMore: !!p.canMore };
    if (p.steps !== undefined) out.steps = p.steps;
    return out;
  }
  function agArm() {
    clearTimeout(agPrompt.timer);
    const p = agPrompt;
    p.timer = setTimeout(() => { if (agPrompt === p) agClose('timeout'); }, Math.max(0, p.deadline - Date.now()));
  }
  function agClose(why) {
    const p = agPrompt;
    if (!p) return;
    clearTimeout(p.timer);
    const payload = agPayload('close');
    // PO 2: why it closed, so the UI never guesses from the deadline.
    payload.reason = why === 'timeout' ? 'timeout' : why === 'superseded' ? 'superseded' : why === 'not_connected' || why === 'cancelled' ? 'cancelled' : 'answered';
    agPrompt = null;
    window.__MOCK_AG_LAST_CLOSE__ = why;
    emit('ag-consent', payload);
  }
  function agTouch(client) {
    let a = agApps.find((x) => sameName(x.name, client));
    if (!a) { a = { id: AG_ID(client), name: agName(client), state: 'allowed', connected: false, firstSeen: '19 Dec 2026, 10:00', lastUsed: null }; agApps.push(a); }
    a.connected = true;
    a.lastUsed = '19 Dec 2026, 10:01';
    AGC.lastConnection = { name: agName(client), at: '19 Dec 2026, 10:01' };
    return a;
  }
  function agRow(tool, stepId, code, client) {
    const top = agActivity[0];
    if (top && code && top.code === code && top.action === tool && sameName(top.client, client)) { top.count += 1; return; } // FD-23 ×k
    agActivity.unshift({ at: T(14, 40 + agActivity.length), client: agName(client), action: tool, stepId: stepId || null, code: code || null, count: 1 });
    if (run) emit('ag-activity', { runId: run.runId, row: JSON.parse(JSON.stringify(agActivity[0])) });
  }
  const agMark = (st) => (st.agent ? { client: Object.assign({}, st.agent.client), confirmed: !!st.agent.confirmed, rejected: !!st.agent.rejected } : null);
  function agChanged(client) {
    agRev += 1;
    emit('run-changed', { runId: run.runId, rev: agRev, actor: client ? { client: agName(client) } : 'human' });
  }
  const AG_STATUS = { pass: 'pass', fail: 'fail', blocked: 'blocked', skip: 'skipped', skipped: 'skipped' };
  // window.__MOCK_AGENT__: what an AI app does through the child (L-E3 agent_dispatch, mock depth).
  const agJiraOpens = new Map(); // openId → answer(opened), for ag_jira_opened
  window.__MOCK_AGENT__ = {
    /** P5 run_start after the tester allowed it (mock depth: a Quick run): the app controls it; `ag-run` started. */
    startRun(client) {
      const who = agName(client);
      H.run_start({ caseId: null });
      agController = who;
      agRow('run_start', null, null, who);
      emit('ag-run', { runId: run.runId, op: 'started' });
      return { runId: run.runId };
    },
    /** P5 run_finish by the app: the run ends; `ag-run` finished. */
    finishRun(client) {
      H.run_finish({});
      agRow('run_finish', null, null, agName(client));
      emit('ag-run', { runId: run.runId, op: 'finished' });
      return { ok: true };
    },
    /** An agent write. Returns { ok } or { code } (a code from docs/dev/mcp-codes.json). */
    write(tool, args = {}, client) {
      const who = agName(client);
      if (!AGC.allow) return { code: 'not_connected' };
      if (AGC.paused) return { code: 'paused' };
      const app = agApps.find((x) => sameName(x.name, who));
      if (app && app.state === 'denied') return { code: 'denied' };
      agTouch(who);
      const refuse = (code, stepId) => { agRow(tool, stepId, code, who); agEmitState(); return { code }; };
      if (!run) return refuse('no_run');
      if (run.state !== 'active') return refuse('run_finished');
      if (agController && !sameName(agController, who)) return refuse('other_agent');
      if (agPrompt) return refuse('busy');
      if (!agController) agController = who;
      const st = args.stepId ? run.steps.find((s) => s.id === args.stepId) : run.steps[(args.step || 1) - 1];
      if (tool !== 'step_add' && !st) return refuse('unknown_id');
      if (st && (agEditing.stepId === st.id || (st.draft && st.draft.text))) {
        emit('ag-conflict', { stepId: st.id, client: who });
        return refuse('editing', st.id);
      }
      if (tool === 'step_set_status') {
        const status = AG_STATUS[args.status];
        if (!status) return refuse('failed', st.id);
        if (!st.agent) agPrev.set(st.id, { status: st.status, actual: st.actual, reason: st.reason, blockedCategory: st.blockedCategory });
        Object.assign(st, { status, actual: (args.actual || '').trim(), reason: status === 'skipped' ? (args.note || args.reason || 'Skipped by the AI app').trim() : '', blockedCategory: status === 'blocked' ? 'other' : null });
        if (args.note) { st.note = String(args.note).trim(); st.noteBy = who; }
        st.agent = { client: who, confirmed: false, rejected: false }; // a later write clears a confirmation (FD-21)
        agResult.set(st.id, { status: st.status, actual: st.actual, reason: st.reason, blockedCategory: st.blockedCategory });
      } else if (tool === 'run_capture') {
        st.images.push({ evidenceId: uid('ev'), mode: 'full', byAgent: who });
      } else if (tool === 'step_add') {
        const at = args.afterStepId ? run.steps.findIndex((s) => s.id === args.afterStepId) + 1 : run.steps.length;
        run.steps.splice(at, 0, Object.assign(makeStep(String(args.text || '').trim()), { added: true, addedBy: who }));
        if (at <= run.cursor) run.cursor += 1; // the tester stays on their step (FD-12)
      } else return refuse('failed', st && st.id);
      if (exportVersion) run.changedSinceExport = true;
      agRow(tool, st ? st.id : null, null, who);
      agChanged(who);
      agEmitState();
      return { ok: true };
    },
    /** An app asks (newApp / start / control). Returns the promptId, or null when it waits behind a bar row. */
    ask(kind, client, untrusted = null, extra = {}) {
      if (!['newApp', 'start', 'control'].includes(kind)) throw new Error(`unknown kind ${kind}`);
      if (agPrompt || agPending) return { code: 'waiting' };
      const p = Object.assign({ promptId: uid('prompt'), kind, client: agName(client), untrusted, start: Date.now() }, extra);
      if (AG_BAR_PANELS.includes(agEditing.panel)) { agPending = p; agEmitState(); return null; }
      agOpen(p);
      return p.promptId;
    },
    connect(client) { agTouch(agName(client)); agEmitState(); },
    disconnect(client) { const a = agApps.find((x) => sameName(x.name, agName(client))); if (a) a.connected = false; agEmitState(); },
    control(client) { agController = client ? agName(client) : null; if (client) agTouch(agName(client)); agEmitState(); },
    focus() { agLastFocus = Date.now(); emit('tauri://focus', {}); },
    blur() { emit('tauri://blur', {}); },
    state: () => window.__MOCK_AG_STATE__(),
    activity: () => agRows(),
    /**
     * P6 jira_upload_prepare / bug_prepare (mcp/jira_tools.rs): sends ag-jira-open and resolves with the code the
     * AI app would get once the window answers: check_opened (opened), busy (couldn't), failed (no answer in 5 s).
     */
    jiraOpen(kind, args = {}, client) {
      const who = agName(client);
      if (!AGC.allow) return Promise.resolve({ code: 'not_connected' });
      if (AGC.paused) return Promise.resolve({ code: 'paused' });
      if (!run || run.runId !== args.runId) return Promise.resolve({ code: 'unknown_id' });
      let number;
      if (kind === 'bug') {
        const i = run.steps.findIndex((s) => s.id === args.stepId);
        if (i < 0 || !['fail', 'blocked'].includes(run.steps[i].status)) return Promise.resolve({ code: 'unknown_id' });
        number = i + 1;
      }
      const openId = uid('open');
      return new Promise((resolve) => {
        const timer = setTimeout(() => { agJiraOpens.delete(openId); resolve({ code: 'failed' }); }, 5000);
        agJiraOpens.set(openId, (opened) => { clearTimeout(timer); resolve({ code: opened ? 'check_opened' : 'busy' }); });
        const p = { openId, kind, runId: args.runId, client: who };
        if (kind === 'bug') Object.assign(p, { stepId: args.stepId, number });
        else p.issueKey = run.jiraKey ?? null;
        emit('ag-jira-open', p);
      });
    },
  };
  // FD-25: the clipboard is the webview's; a fake one only when a spec sets `agents` (copyFails makes it reject).
  if (cfg.agents) {
    const clip = { writeText: async (t) => { if (AGC.copyFails) throw new DOMException('Write permission denied.', 'NotAllowedError'); window.__MOCK_CLIPBOARD__ = String(t); } };
    try { Object.defineProperty(navigator, 'clipboard', { get: () => clip, configurable: true }); } catch { /* keep the real one */ }
  }
  // The standard installs (mcp/setup.rs): /Applications on mac, the per-user NSIS folder on Windows.
  const EXE = cfg.platform === 'win' ? 'C:\\Users\\demo\\AppData\\Local\\Testmate QA Evidence\\Testmate QA Evidence.exe' : '/Applications/Testmate QA Evidence.app/Contents/MacOS/Testmate QA Evidence';
  const jsonServers = (key, stdio = false) => JSON.stringify({ [key]: { testmate: Object.assign(stdio ? { type: 'stdio' } : {}, { command: EXE, args: ['--mcp'] }, stdio ? { tools: ['*'] } : {}) } }, null, 2);
  // setup.rs home_file: `~/…` on a Mac, `%USERPROFILE%\…` on Windows.
  const homeFile = (rel) => (cfg.platform === 'win' ? `%USERPROFILE%\\${rel.replaceAll('/', '\\')}` : `~/${rel}`);
  const SETUP = {
    claudeDesktop: () => ({ text: jsonServers('mcpServers'), where: 'claude_desktop_config.json' }),
    claudeCode: () => ({ text: `claude mcp add --scope user testmate -- "${EXE}" --mcp`, where: 'a terminal' }),
    vscode: () => ({ text: jsonServers('mcpServers', true), where: homeFile('.copilot/mcp-config.json') }),
    cursor: () => ({ text: jsonServers('mcpServers'), where: homeFile('.cursor/mcp.json') }),
    codex: () => ({ text: `[mcp_servers.testmate]\ncommand = ${JSON.stringify(EXE)}\nargs = ["--mcp"]\n`, where: homeFile('.codex/config.toml') }),
    gemini: () => ({ text: jsonServers('mcpServers'), where: homeFile('.gemini/settings.json') }),
  };
  const agStep = (stepId) => {
    need();
    const st = stepById(stepId);
    if (!st.agent) throw 'That step has no result from an AI app.';
    return st;
  };
  Object.assign(H, {
    agents_get: () => agView(),
    agents_set_allow: ({ on } = {}) => {
      if (typeof on !== 'boolean') throw 'on: true or false.';
      AGC.allow = on;
      if (!on) {
        for (const a of agApps) a.connected = false;
        agController = null;
        agPending = null;
        if (agPrompt) agClose('not_connected');
      }
      agEmitState();
      return agView();
    },
    agents_pause: () => { AGC.paused = true; agEmitState(); return agView(); },
    agents_resume: () => { AGC.paused = false; agEmitState(); return agView(); },
    agents_app_remove: ({ id } = {}) => {
      const index = agApps.findIndex((a) => a.id === id);
      if (index < 0) throw 'No app with that ID.';
      const app = agApps[index];
      agApps.splice(index, 1);
      if (agController && sameName(agController, app.name)) agController = null;
      const undo = uid('undo');
      agUndo.set(undo, { app, index });
      agEmitState();
      return { undo };
    },
    agents_app_undo: ({ undo } = {}) => {
      const u = agUndo.get(undo);
      if (!u) throw 'Nothing to undo.';
      agUndo.delete(undo);
      agApps.splice(Math.min(u.index, agApps.length), 0, Object.assign(u.app, { connected: false })); // the entry, not run control (FD-19)
      agEmitState();
      return agView();
    },
    agents_app_allow: ({ id } = {}) => {
      const a = agApps.find((x) => x.id === id);
      if (!a) throw 'No app with that ID.';
      a.state = 'allowed';
      agEmitState();
      return agView();
    },
    agents_ask_again: () => { AGC.rotationStopped = false; agEmitState(); return agView(); },
    ag_jira_opened: ({ openId, opened } = {}) => {
      const done = agJiraOpens.get(openId);
      agJiraOpens.delete(openId);
      if (done) done(!!opened);
      return !!done;
    },
    ag_consent_answer: ({ promptId, answer } = {}) => {
      if (!agPrompt || agPrompt.promptId !== promptId) throw 'That request is no longer waiting.';
      if (!['notnow', 'deny', 'allow', 'more'].includes(answer)) throw `unknown answer ${answer}`;
      const p = agPrompt;
      if (answer === 'more') {
        if (!p.canMore) throw 'No more time can be added.';
        p.deadline += 45000;
        p.more += 1;
        p.canMore = p.more < 10 && p.deadline + 45000 - p.start < AGC.clientTimeoutMs;
        agArm();
        emit('ag-consent', agPayload('open'));
        return { ok: true };
      }
      if (answer === 'allow' && Date.now() - Math.max(p.shownAt, agLastFocus) < 1000) return { wait: true }; // FD-7
      window.__MOCK_AG_ANSWERS__ = (window.__MOCK_AG_ANSWERS__ || []).concat([{ kind: p.kind, answer }]);
      if (p.kind === 'newApp') {
        const a = agTouch(p.client);
        if (answer === 'allow') a.state = 'allowed';
        if (answer === 'deny') { a.state = 'denied'; a.connected = false; }
        if (answer === 'notnow') agApps.splice(agApps.indexOf(a), 1);
      } else if (p.kind === 'control') {
        if (answer === 'allow') agController = p.client;
        if (run) agRow('control', null, answer === 'allow' ? null : answer === 'deny' ? 'no_control' : 'noanswer', p.client);
      } else if (p.kind === 'start' && run) agRow('run_start', null, answer === 'allow' ? null : 'denied', p.client);
      agClose(answer);
      agEmitState();
      return { ok: true };
    },
    ui_editing: ({ stepId = null, panel = null } = {}) => {
      if (panel !== null && !['fail', 'reason', 'barAsk', 'barStop', 'barAdd'].includes(panel)) throw `unknown panel ${panel}`;
      agEditing = { stepId: stepId || null, panel };
      if (agPending && !AG_BAR_PANELS.includes(panel)) {
        const p = agPending;
        agPending = null;
        agOpen(p); // the timer starts now, not while it waited (FD-9)
        agEmitState();
      }
      return null;
    },
    review_confirm: ({ stepId } = {}) => {
      const st = agStep(stepId);
      if (st.agent.rejected) throw 'That result was rejected.';
      st.agent.confirmed = true;
      return view();
    },
    review_reject: ({ stepId } = {}) => {
      const st = agStep(stepId);
      Object.assign(st, agPrev.get(st.id) || { status: 'notRun', actual: '', reason: '', blockedCategory: null });
      st.agent.rejected = true;
      st.agent.confirmed = false;
      st.note = '';
      st.noteBy = null;
      if (exportVersion) run.changedSinceExport = true;
      return view();
    },
    review_unreject: ({ stepId } = {}) => {
      const st = agStep(stepId);
      if (!st.agent.rejected) throw 'That result was not rejected.';
      Object.assign(st, agResult.get(st.id));
      st.agent.rejected = false;
      st.agent.confirmed = false; // back as not confirmed (FD-21)
      return view();
    },
    review_confirm_all: ({ stepIds } = {}) => {
      need();
      if (!Array.isArray(stepIds) || !stepIds.length) throw 'stepIds: at least one step.';
      const list = stepIds.map(agStep);
      for (const st of list) if (!st.agent.rejected) st.agent.confirmed = true;
      return view();
    },
    agents_setup_text: ({ app } = {}) => {
      if (!SETUP[app]) throw `unknown app ${app}`;
      if (AGC.translocated) throw 'Copy is off: Testmate is running from Downloads or a disk image. Move it to Applications, then open it again.';
      return SETUP[app]();
    },
    // Value review #4: the app's own install link (vscode / cursor). `agents.installFails`: the reason.
    agents_install_link: ({ app } = {}) => {
      if (!['vscode', 'cursor'].includes(app)) throw `No install link for ${app}`;
      if (AGC.translocated) throw 'Copy is off: Testmate is running from Downloads or a disk image. Move it to Applications, then open it again.';
      if (AGC.installFails) throw String(AGC.installFails);
      return null;
    },
    agents_save_mcpb: () => {
      if (AGC.translocated || AGC.nonstdPath) throw "Testmate can't make this file on this computer. Use Copy JSON.";
      if (AGC.mcpbFails) throw String(AGC.mcpbFails); // the {reason} for ag.mcpb.fail, as a plain string (contract: errors are strings)
      return { saved: !AGC.mcpbCancel };
    },
  });
  // The tester's own status is the tester's (FD-21): the AI-app mark goes.
  for (const cmd of ['run_set_status', 'review_set_status']) {
    const orig = H[cmd];
    H[cmd] = (a) => {
      orig(a);
      const st = run && run.steps.find((s) => s.id === a.stepId);
      if (st && st.agent) { st.agent = null; st.note = ''; st.noteBy = null; }
      return view();
    };
  }
  // Scenario `agentResults: [{ stepId? | step, client, confirmed?, status?, actual? }]`: seeded into the next run.
  const agSeed = (cfg.agentResults || []).slice();
  const newRunPlain = newRun;
  newRun = function (fields) {
    newRunPlain(fields);
    for (const r of agSeed) {
      const st = r.stepId ? run.steps.find((s) => s.id === r.stepId) : run.steps[(r.step || 1) - 1];
      if (!st) continue;
      agPrev.set(st.id, { status: st.status, actual: st.actual, reason: st.reason, blockedCategory: st.blockedCategory });
      const status = AG_STATUS[r.status || 'pass'];
      Object.assign(st, { status, actual: r.actual || (status === 'fail' || status === 'blocked' ? 'Seen by the AI app' : ''), reason: status === 'skipped' ? 'Skipped by the AI app' : '', blockedCategory: status === 'blocked' ? 'other' : null });
      st.agent = { client: agName(r.client), confirmed: !!r.confirmed, rejected: false };
      if (r.note) { st.note = typeof r.note === 'string' ? r.note : ''; st.noteBy = agName(r.client); }
      agResult.set(st.id, { status: st.status, actual: st.actual, reason: st.reason, blockedCategory: st.blockedCategory });
      if (r.capture) st.images.push({ evidenceId: uid('ev'), mode: 'full', byAgent: agName(r.client) });
    }
    for (const a of cfg.agentActivity || []) agActivity.push(Object.assign({ at: T(14, 41), stepId: null, code: null, count: 1 }, a, { client: agName(a.client) }));
    return view();
  };

  window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
    const a = args === undefined || args === null ? {} : JSON.parse(JSON.stringify(args));
    calls.push({ cmd, args: a });
    const h = H[cmd];
    if (!h) throw `mock: unknown command ${cmd}`;
    try {
      const out = await h(a);
      // tauri::ipc::Response (evidence_preview) reaches JS as an ArrayBuffer, not JSON.
      if (out instanceof Uint8Array) return out.slice().buffer;
      return out === undefined ? null : JSON.parse(JSON.stringify(out));
    } catch (e) {
      // import_open rejects with an ImportError object {code, message, details}; the rest with strings.
      if (e && typeof e === 'object' && typeof e.code === 'string' && typeof e.message === 'string' && !(e instanceof Error)) throw JSON.parse(JSON.stringify(e));
      throw typeof e === 'string' ? e : String(e && e.message ? e.message : e);
    }
  };
}

module.exports = { installMockBackend };
