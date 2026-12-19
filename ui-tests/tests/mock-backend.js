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
//   runDeleteFails: boolean         run_delete rejects as if the Trash move failed
//   duplicateCaptures: boolean      every capture after the first on a step is a duplicate (G3)
//   blackCapture: boolean           run_capture reports an almost-black image (H3)
//   regionCancel: boolean           a region capture is cancelled by the tester (H2)
//   settings:    object             overrides for settings_get (H1)
//   apiPaired:   boolean            Chrome is connected through the extension (I2), default true
//   apiCalls:    'demo' | 'none'    what the API-call ring buffer holds (I3)
//   fixResolves: boolean            precheck_fix on Screen Recording turns 'blocking' into 'ready'
//                                   (default false: like the real app, the row then asks for a restart)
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
//   jiraQueued:  false | true | 'queued' | 'needsCheck' | 'needsAction' | 'reconnect'   past-2 (TC-011, QA-1399) queued
//   jiraUploadDelayMs: number       pause before each file (to test Cancel → status 'cancelled'), default 0
//   jiraUploadLimitUnknown: boolean jira_prepare returns uploadLimit null (J-R2 5)
//   firstKeyCheckDone: boolean      first-launch Capture key check already done (default true)
//   hotkeyConflict: [string]        keys (last accelerator part, e.g. 'F9', 'F12') "used by another app";
//                                   rows with those keys are 'conflict' and count in hotkeyFailures
//   userConfigError: {file, line, message}   the user file failed to parse: settings_set/hotkey_set refused until Reset
//   projectConfig: 'untrusted' | 'trusted' | 'ignored'   a testmate.yml next to the case file (shows after import_open)
//   sources:     object             { key: path } values set above the user file (e.g. --config) from boot
// Events: the UI listens via __TAURI_INTERNALS__ ('plugin:event|listen' + transformCallback); tests fire one with
//   window.__MOCK_EMIT__(event, payload), e.g. ('hotkey', { action: 'pass' }) or ('hotkey-check', { ok: true }).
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
    },
    scenario || {},
    window.__MOCK__ || {},
  );
  window.__MOCK__ = cfg;
  const calls = (window.__MOCK_CALLS__ = []);

  const DISK_FULL = 'Disk almost full: free space to keep capturing; nothing was lost.';
  const PNG =
    'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==';

  // ---------- pre-check ----------
  const CHECKS = {
    osVersion: { id: 'osVersion', title: 'macOS 13 or later', need: 'required', fix: { kind: 'help', article: 'os' } },
    screenRecordingPermission: {
      id: 'screenRecordingPermission',
      title: 'Screen Recording permission',
      need: 'required',
      fix: { kind: 'openSettings', target: 'screenRecording' },
    },
    outputFolderWritable: {
      id: 'outputFolderWritable',
      title: 'Results folder can be written',
      need: 'required',
      fix: { kind: 'appAction', action: 'createFolder' },
    },
    diskSpace: { id: 'diskSpace', title: 'At least 100 MB free for results', need: 'recommended', fix: { kind: 'help', article: 'disk' } },
    supportedBrowser: {
      id: 'supportedBrowser',
      title: 'Chrome or Edge installed',
      need: { forFeature: 'apiEvidence' },
      fix: { kind: 'installLatest', vendor: 'Google', url: 'https://www.google.com/chrome/' },
    },
    companionExtension: {
      id: 'companionExtension',
      title: 'Testmate browser extension',
      need: { forFeature: 'apiEvidence' },
      fix: { kind: 'openStore', name: 'Chrome Web Store', url: 'https://chromewebstore.google.com/' },
    },
  };
  const ok = (detail) => ({ state: 'ok', detail: detail || '' });
  let restartPending = false;

  function precheckReport() {
    const s = cfg.precheck;
    const st = {
      osVersion: ok('macOS 15.2'),
      screenRecordingPermission:
        s === 'blocking' ? { state: 'needsAction', detail: 'Testmate QA Evidence cannot see the screen yet.' } : ok('Granted'),
      outputFolderWritable: ok('~/Testmate QA Evidence Results'),
      diskSpace: ok('52 GB free'),
      supportedBrowser: s === 'featuresOff' ? { state: 'missing', detail: 'No Chrome or Edge found.' } : ok('Chrome 131'),
      companionExtension: s === 'featuresOff' ? { state: 'missing', detail: 'Not installed.' } : ok('Installed'),
    };
    if (s === 'blocking' && restartPending) {
      st.screenRecordingPermission = { state: 'needsAction', detail: 'Turned it on? Restart Testmate QA Evidence to apply it.' };
    }
    const rows = Object.keys(CHECKS).map((id) => ({
      check: id === 'screenRecordingPermission' && restartPending ? { ...CHECKS[id], fix: { kind: 'restart' } } : CHECKS[id],
      status: st[id],
    }));
    const passed = (x) => x.state === 'ok' || x.state === 'skipped';
    const summary = { ready: true, blocking: [], featuresOff: [], advice: [] };
    for (const r of rows) {
      if (passed(r.status)) continue;
      const need = r.check.need;
      if (need === 'required') summary.blocking.push(r.check.id);
      else if (need === 'recommended') summary.advice.push(r.check.id);
      else if (!summary.featuresOff.includes(need.forFeature)) summary.featuresOff.push(need.forFeature);
    }
    summary.ready = summary.blocking.length === 0;
    return { platform: 'macOs', os: 'macOS 15.2 (arm64)', rows, summary };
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
  };
  let loaded = null;

  // ---------- run ----------
  let run = null;
  let seq = 0;
  let exportVersion = 0;
  let firstExportOverall = null;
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
  // J2 / J-R1 4: the upload queue (<app data>/jira-queue.json in the real app).
  const QUEUE_REASON = {
    queued: "Can't reach https://demo.atlassian.net: no network.",
    needsCheck: 'The run was exported again: check it before upload.',
    reconnect: 'Jira refused the token (401): reconnect in Settings → Jira.',
    needsAction: "Issue QA-1399 not found or you can't see it",
  };
  const qState = cfg.jiraQueued === true ? 'queued' : cfg.jiraQueued;
  const jiraQueue = cfg.pastRuns && qState
    ? [{ runId: 'past-2', title: 'Reset the password', issueKey: 'QA-1399', reason: QUEUE_REASON[qState], since: `17 Dec 2026, ${T(9, 40)}`, state: qState }]
    : [];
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
    return JSON.parse(JSON.stringify(recent.slice(0, 10)));
  }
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
    return { id: uid('step'), text, expected: expected || '', data: '', status: 'notRun', actual: '', reason: '', blockedCategory: null, attempts: 1, images: [], editedInReview: false, nameEdited: false, changes: [], apiCalls: [], consoleFile: null };
  }

  function needsStepForCapture() {
    if (!run.quick) return false;
    const cur = run.steps[run.cursor];
    return !cur || cur.status !== 'notRun';
  }

  const imageCount = () => run.steps.reduce((n, s) => n + s.images.length, 0);

  function view() {
    if (!run) return null;
    const steps = run.steps.map((st, i) => ({
      ...st,
      number: i + 1,
      images: st.images.map((im, k) => ({ evidenceId: im.evidenceId, fig: `Fig ${i + 1}.${k + 1}`, caption: `Fig ${i + 1}.${k + 1} · ${T(14, 5, k)}` })),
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
      overall: overall(run.steps),
      canFinish: active && !(run.quick && imageCount() === 0),
      imageCount: imageCount(),
      notice: run.notice || null,
      exportedVersion: exportVersion || null,
      changedSinceExport: !!exportVersion && !!run.changedSinceExport,
      reopenedAt: (run.reopenedAt || []).slice(),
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
    recent.unshift({ runId: run.runId, caseId: run.caseId, title: run.title, startedAt: `18 Dec 2026, ${T(14, 5)}`, state: 'active', overall: null, steps: 0, screenshots: 0, reports: 0, jira: { issueKey: run.jiraKey || '', state: 'none' } });
    return view();
  }

  const H = {
    app_state: () => ({ firstLaunch: cfg.firstLaunch, requiredFailing: cfg.precheck === 'blocking', tester: cfg.tester, recentRuns: recentList() }),
    precheck_run: () => precheckReport(),
    precheck_fix: ({ id }) => {
      if (!CHECKS[id]) throw `Unknown check ${id}.`;
      if (cfg.precheck === 'blocking' && id === 'screenRecordingPermission') {
        if (restartPending) return 'Restarting Testmate QA Evidence…';
        if (cfg.fixResolves) cfg.precheck = 'ready';
        else restartPending = true;
      }
      return `Opened the settings for: ${CHECKS[id].title}.`;
    },
    precheck_passed: () => {
      cfg.firstLaunch = false;
      return null;
    },
    import_open: () => {
      if (cfg.importView === 'cancel') return null;
      loaded = FILES[cfg.importView] || FILES.tc014;
      // J5: a testmate.yml next to the case file; trusted null = not asked yet.
      if (cfg.projectConfig && !project) {
        const trusted = { untrusted: null, trusted: true, ignored: false }[cfg.projectConfig];
        project = { path: PROJECT_PATH, trusted: trusted === undefined ? null : trusted, ignoredKeys: ['tester', 'jiraSite', 'hotkeys'], contents: PROJECT_CONTENTS };
      }
      return { fileName: loaded.fileName, cases: loaded.cases.map((c) => ({ caseId: c.caseId, title: c.title, steps: c.steps.length })), badRows: loaded.badRows };
    },
    samples_open: () => '/Users/demo/Testmate QA Evidence Results/samples',
    run_start: ({ caseId = null, tester, env, jiraKey, title }) => {
      if (jiraKey && !/^[A-Z][A-Z0-9]*-\d+$/.test(jiraKey)) throw 'Use the format ABC-123 for the Jira key: project key, dash, number.';
      const base = { tester: tester || cfg.tester, env: Object.assign({ baseUrl: '', build: '', browser: '', testAccount: '' }, env || {}), jiraKey: jiraKey || '' };
      if (caseId === null) return newRun({ ...base, quick: true, caseId: '', title: (title && title.trim()) || `Quick run ${T(14, 5).replace(/ IST$/, '')}` });
      if (!loaded) throw 'No test case file is loaded.';
      const c = loaded.cases.find((x) => x.caseId === caseId);
      if (!c) throw `There is no case "${caseId}" in the file.`;
      return newRun({ ...base, caseId: c.caseId, title: c.title, jiraKey: jiraKey || c.jira || '', steps: c.steps.map(([t, e]) => makeStep(t, e)) });
    },
    run_resume: ({ runId }) => {
      if (!run || run.runId !== runId) throw 'That run was not found.';
      return view();
    },
    run_view: () => view(),
    run_capture: ({ mode } = {}) => {
      needActive();
      if (mode !== undefined && !['full', 'region'].includes(mode)) throw `unknown capture mode ${mode}`;
      if (mode === 'region' && cfg.regionCancel) return null;
      if (cfg.diskFull) throw DISK_FULL;
      if (needsStepForCapture()) {
        run.steps.push(makeStep(`Step ${run.steps.length + 1}`));
        run.cursor = run.steps.length - 1;
      }
      const st = run.steps[run.cursor];
      if (!st) throw 'No such step.';
      const prev = st.images[st.images.length - 1];
      st.images.push({ evidenceId: uid('ev') });
      const duplicateOf = cfg.duplicateCaptures && prev ? prev.evidenceId : null;
      st.images[st.images.length - 1].mode = mode || 'full';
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
    review_set_status: ({ stepId, status, actual, reason, category }) => {
      need();
      const st = stepById(stepId);
      checkStatus(status, actual, reason, category);
      if (st.status !== status) st.changes.push({ at: T(14, 40 + st.changes.length), from: st.status, to: status });
      Object.assign(st, { status, actual: status === 'pass' ? '' : actual || '', reason: reason || '', blockedCategory: status === 'blocked' ? category : null, editedInReview: true });
      run.changedSinceExport = true;
      return view();
    },
    // Spec A/B: rename a step (Review, or the Quick-run inline field).
    step_edit: ({ stepId, text }) => {
      need();
      const st = stepById(stepId);
      let t = typeof text === 'string' ? text.trim() : '';
      if (!t) {
        if (!run.quick) throw 'Type the step name.';
        t = `Step ${run.steps.indexOf(st) + 1}`;
      }
      if (t !== st.text) {
        st.text = t;
        st.nameEdited = true;
        if (run.state !== 'active') st.editedInReview = true;
        run.changedSinceExport = true;
      }
      return view();
    },
    run_set_status: ({ stepId, status, actual, reason, category }) => {
      needActive();
      const st = stepById(stepId);
      checkStatus(status, actual, reason, category);
      Object.assign(st, { status, actual: actual || '', reason: reason || '', blockedCategory: status === 'blocked' ? category : null });
      return view();
    },
    run_go: ({ index }) => {
      needActive();
      if (!(index >= 0 && index < run.steps.length)) throw `There is no step ${index + 1}.`;
      run.cursor = index;
      return view();
    },
    run_retry: () => {
      needActive();
      const st = run.steps[run.cursor];
      if (!st) throw 'No such step.';
      Object.assign(st, { attempts: st.attempts + 1, status: 'notRun', actual: '', reason: '', blockedCategory: null });
      return view();
    },
    run_add_step: ({ text, afterStepId }) => {
      need();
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
      run.steps.splice(at, 0, makeStep(nonEmpty(text) ? text.trim() : `Step ${at + 1}`));
      run.cursor = at;
      return view();
    },
    run_stop: ({ fromFailAt = null }) => {
      needActive();
      if (fromFailAt !== null && fromFailAt !== undefined) {
        const st = run.steps[fromFailAt - 1];
        if (!st) throw 'No such step.';
        if (!(st.status === 'fail' && nonEmpty(st.actual))) throw 'Stop run from the Fail panel needs an actual result.';
        run.steps.slice(fromFailAt).forEach((s) => {
          if (s.status === 'notRun') Object.assign(s, { status: 'blocked', reason: `Blocked by failure at step ${fromFailAt}` });
        });
      }
      run.state = 'ended';
      return view();
    },
    // Spec E: reopen an ended run; cursor on the first Not run step, else a new empty step.
    run_reopen: () => {
      need();
      if (run.state === 'active') return view();
      reopen();
      const i = run.quick ? -1 : run.steps.findIndex((s) => s.status === 'notRun');
      if (i >= 0) run.cursor = i;
      else {
        run.steps.push(makeStep('')); // the real backend adds the step with empty text
        run.cursor = run.steps.length - 1;
      }
      if (exportVersion) run.changedSinceExport = true;
      window.__MOCK_WINDOW_MODE__ = 'bar';
      return view();
    },
    // F2: delete a step (Review, active or ended).
    step_delete: ({ stepId }) => {
      need();
      const st = stepById(stepId);
      if (run.steps.length <= 1) throw 'A run needs at least one step.';
      const i = run.steps.indexOf(st);
      run.steps.splice(i, 1);
      if (i < run.cursor || (i === run.cursor && i >= run.steps.length)) run.cursor = Math.max(0, run.cursor - 1);
      run.deleted = (run.deleted || 0) + 1;
      if (exportVersion) run.changedSinceExport = true;
      return view();
    },
    // F3: move a run folder to the Trash; returns the updated recent runs.
    run_delete: ({ runId }) => {
      const i = recent.findIndex((r) => r.runId === runId);
      if (i < 0) throw 'That run was not found.';
      if (run && run.runId === runId) throw 'Finish or close this run first.';
      if (cfg.runDeleteFails) throw `Could not move "/Users/demo/Testmate QA Evidence Results/2026-12-17/${recent[i].caseId}" to the Trash: permission denied.`;
      recent.splice(i, 1);
      dropQueued(runId); // J-R1 14: deleting a run removes its queue item
      return recentList();
    },
    run_finish: () => {
      needActive();
      if (run.quick && imageCount() === 0) throw 'Finish needs at least one capture in a quick run.';
      if (run.quick) {
        // G4: drop empty placeholder steps (no images, Not run).
        const before = run.steps.length;
        run.steps = run.steps.filter((st) => st.images.length > 0 || st.status !== 'notRun');
        const n = before - run.steps.length;
        if (n) run.notice = `Removed ${n} empty step${n === 1 ? '' : 's'}`;
        run.cursor = Math.min(run.cursor, run.steps.length - 1);
      }
      run.state = 'ended';
      return view();
    },
    evidence_thumb: ({ evidenceId }) => {
      if (Object.values(PAST_IMAGES).some((l) => l.some((i) => i.thumbId === evidenceId))) return PNG;
      need();
      if (!run.steps.some((s) => s.images.some((i) => i.evidenceId === evidenceId))) throw 'No such image.';
      return PNG;
    },
    evidence_remove: ({ evidenceId }) => {
      need();
      for (const s of run.steps) {
        const i = s.images.findIndex((im) => im.evidenceId === evidenceId);
        if (i >= 0) {
          s.images.splice(i, 1);
          return view();
        }
      }
      throw 'No such image.';
    },
    export_run: ({ confirmNotRun = false }) => {
      need();
      const notRun = run.steps.filter((s) => s.status === 'notRun').length;
      if (notRun > 0 && !confirmNotRun) return { needsConfirm: { notRun } };
      exportVersion += 1;
      run.changedSinceExport = false;
      if (!firstExportOverall) firstExportOverall = overall(run.steps);
      const r = recent.find((x) => x.runId === run.runId);
      if (r) Object.assign(r, { state: 'exported', overall: overall(run.steps) });
      const name = `${run.caseId || 'NA'}_${run.title.replace(/[^A-Za-z0-9]+/g, '_')}_${firstExportOverall}`;
      return {
        folder: `/Users/demo/Testmate QA Evidence Results/2026-12-18/${run.caseId || 'NA'}`,
        reportName: exportVersion > 1 ? `${name}_v${exportVersion}` : name,
        overall: overall(run.steps),
        version: exportVersion,
        files: 3 + imageCount(),
      };
    },
    open_output: ({ what }) => {
      if (!exportVersion) throw 'This run has not been exported yet.';
      if (what !== 'folder' && what !== 'report') throw `unknown output ${what}`;
      return null;
    },
    retest_start: () => {
      need();
      if (!run.steps.some((s) => s.status === 'fail' || s.status === 'blocked')) throw 'Nothing failed or was blocked, so there is nothing to retest.';
      const prev = run;
      return newRun({ caseId: prev.caseId, title: prev.title, tester: prev.tester, env: prev.env, jiraKey: prev.jiraKey, retestOf: prev.runId, quick: prev.quick, steps: prev.steps.map((s) => makeStep(s.text, s.expected)) });
    },
    // ---------- H1. settings ----------
    settings_get: () => settingsView(),
    settings_set: ({ patch } = {}) => {
      if (userConfigError) throw `settings: Fix line ${userConfigError.line} in ${userConfigError.file} or Reset`;
      if (!patch || typeof patch !== 'object') throw 'patch: nothing to save.';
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
      // J-R1 2 / J-R2 12: the keychain entry is keyed by site + email; a change deletes it.
      if (next.jiraSite !== settings.jiraSite || next.jiraEmail !== settings.jiraEmail) jira.hasToken = false;
      if (!next.fileNamePattern.trim()) throw 'fileNamePattern: the pattern cannot be empty.';
      const bad = (next.fileNamePattern.match(/\{[^}]*\}/g) || []).filter((t) => !TOKENS.includes(t));
      if (bad.length) throw `fileNamePattern: unknown token ${bad[0]}. Use ${TOKENS.join(' ')}.`;
      if (!next.formatDocx && !next.formatPdf) throw 'formats: keep at least one format on: Word or PDF.';
      settings = next;
      return settingsView();
    },
    settings_reset: () => {
      userConfigError = null; // J-R2 7: the broken file is kept as testmate.yml.bak
      settings = JSON.parse(JSON.stringify(DEFAULT_SETTINGS));
      return settingsView();
    },
    pick_folder: () => (cfg.pickCancel ? null : '/Users/demo/Evidence'),
    export_diagnostics: () => '/Users/demo/Desktop/testmate-diagnostics.zip',
    // ---------- I. browser plugin ----------
    api_status: () => apiStatus(),
    api_calls: ({ query = '' } = {}) => apiList(query),
    api_call: ({ id }) => {
      const c = API.find((x) => x.id === id);
      if (!c) throw 'That call is no longer recorded.';
      return {
        id, method: c.method, url: c.url, status: c.status,
        request: { headers: { Authorization: '•••', 'Content-Type': 'application/json' }, body: c.reqBody || '' },
        response: { headers: { 'Set-Cookie': '•••' }, body: c.body },
      };
    },
    api_attach: ({ stepId, callIds, console: withConsole }) => {
      need();
      const st = stepById(stepId);
      if (!Array.isArray(callIds) || !callIds.length) throw 'Select at least one call to attach.';
      for (const id of callIds) if (!API.some((c) => c.id === id)) throw 'That call is no longer recorded.';
      st.apiCalls = (st.apiCalls || []).concat(callIds.map((id) => pub(API.find((c) => c.id === id))));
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
    jira_retry: ({ runId, issueKey } = {}) => {
      const q = jiraQueue.find((x) => x.runId === runId);
      if (!q) throw 'That run is not waiting for upload.';
      if (issueKey !== undefined && issueKey !== null) {
        if (!ISSUE_RE.test(issueKey)) throw 'Use the format ABC-123 for the issue key.';
        q.issueKey = issueKey;
        setRecentJira(runId, issueKey, 'queued');
      }
      return prepare(runId, q.issueKey, false);
    },
    jira_upload: async ({ prepareId, runId, issueKey, leaveOut, files, confirmed } = {}) => {
      if (confirmed !== true) throw 'Confirm the privacy check before uploading.';
      if (!prepareId || !lastPrepare || prepareId !== lastPrepare.prepareId) throw 'Run the privacy check again.';
      if (runId !== lastPrepare.runId || issueKey !== lastPrepare.issueKey) throw 'Run the privacy check again.';
      if (lastPrepare.needsExport) throw 'Export the run first (jira_prepare with export: true).';
      if (!Array.isArray(leaveOut) || !Array.isArray(files)) throw 'leaveOut and files are required.';
      for (const id of leaveOut) if (!lastPrepare.images.some((i) => i.evidenceId === id)) throw 'No such image.';
      for (const id of files) if (!lastPrepare.files.some((f) => f.id === id)) throw `No such file ${id}.`;
      const kinds = files.map((id) => lastPrepare.files.find((f) => f.id === id).kind);
      if (!kinds.includes('docx') && !kinds.includes('pdf')) throw 'Keep the Word or PDF report.';
      jiraCancelled = false;
      const total = files.length;
      for (let k = 0; k < total; k++) {
        if (cfg.jiraUploadDelayMs) await new Promise((r) => setTimeout(r, cfg.jiraUploadDelayMs));
        if (jiraCancelled) return { status: 'cancelled', reasonCode: 'cancelled', reason: 'Upload cancelled. Files already sent stay on the issue.' };
        const f = lastPrepare.files.find((x) => x.id === files[k]);
        emit('jira-progress', { file: f.name, done: Math.floor(f.bytes / 2), total: f.bytes });
        emit('jira-progress', { file: f.name, done: f.bytes, total: f.bytes });
      }
      // J2 / J-R1 7 / J-R2 4, 8: [reasonCode, reason, queue state]
      const fail = {
        offline: ['network', `Can't reach ${settings.jiraSite}: no network. It uploads when the network is back.`, 'queued'],
        500: ['network', 'Jira had a server error (500). It retries by itself.', 'queued'],
        429: ['rateLimited', 'Jira is busy (429): tried 3 times. It retries by itself.', 'queued'],
        413: ['tooLarge', 'Too large for this Jira site', 'needsAction'],
        attachmentsOff: ['attachmentsOff', 'Attachments are turned off on this Jira site.', 'needsAction'],
      };
      if (cfg.jiraErrorAt !== 'prepare') {
        fail[401] = ['auth', 'Jira refused the email or token (401).', 'reconnect'];
        fail[403] = ['forbidden', `Jira refused access to ${issueKey} (403).`, 'needsAction'];
        fail[404] = ['notFound', `Issue ${issueKey} not found or you can't see it`, 'needsAction'];
      }
      const f = fail[cfg.jiraError];
      if (f) {
        enqueue(runId, issueKey, f[1], f[2]);
        return { status: 'queued', reasonCode: f[0], reason: f[1] };
      }
      dropQueued(runId);
      setRecentJira(runId, issueKey, 'uploaded');
      return { status: 'uploaded', issueUrl: `${settings.jiraSite}/browse/${issueKey}` };
    },
    jira_cancel: () => {
      jiraCancelled = true;
      return null;
    },
    jira_queue: () => JSON.parse(JSON.stringify(jiraQueue)),
    jira_queue_remove: ({ runId } = {}) => {
      if (!jiraQueue.some((q) => q.runId === runId)) throw 'That run is not waiting for upload.';
      dropQueued(runId);
      setRecentJira(runId, null, 'none');
      return JSON.parse(JSON.stringify(jiraQueue));
    },

    // ---------- J4. Hotkeys ----------
    hotkey_set: ({ action, accelerator } = {}) => {
      if (!HOTKEY_ACTIONS.includes(action)) throw `unknown hotkey action ${action}`;
      if (typeof accelerator !== 'string') throw 'accelerator: a string is required.';
      if (userConfigError) throw `settings: Fix line ${userConfigError.line} in ${userConfigError.file} or Reset`;
      if (accelerator) {
        const parts = accelerator.split('+');
        const mods = parts.slice(0, -1).map(normMod);
        if (!mods.some((m) => m === 'mod' || m === 'alt')) throw 'Use ⌘, Ctrl or Alt with the key.';
        if (isReserved(accelerator)) throw 'Reserved by the system';
        // J-R1 8: a failed registration keeps the old key and saves nothing.
        if (conflictKey(accelerator)) {
          failedHotkeys[action] = true;
          return settingsView();
        }
      }
      delete failedHotkeys[action];
      settings.hotkeys = Object.assign({}, settings.hotkeys, { [action]: accelerator });
      return settingsView();
    },
    // J-D: Esc in result-menu mode hands focus back to the app under test (best effort).
    bar_release_focus: () => null,
    hotkey_suspend: ({ on } = {}) => {
      if (typeof on !== 'boolean') throw 'on: true or false.';
      window.__MOCK_HOTKEYS_SUSPENDED__ = on;
      return null;
    },
    hotkey_alternatives_apply: () => {
      settings.hotkeys = Object.assign({}, settings.hotkeys, ALT_HOTKEYS);
      for (const k of Object.keys(ALT_HOTKEYS)) delete failedHotkeys[k];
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

  // ---------- J helpers ----------
  const ISSUE_RE = /^[A-Z][A-Z0-9_]+-\d+$/;
  const TOKEN_EXPIRED = 'Token expired: enter a new one in Settings → Jira';
  let jiraCancelled = false;
  let lastPrepare = null;
  let firstKeyCheckDone = !!cfg.firstKeyCheckDone;
  const failedHotkeys = {};
  const jira = { hasToken: cfg.jiraHasToken !== undefined ? !!cfg.jiraHasToken : !!cfg.jira };
  function dropQueued(runId) {
    const i = jiraQueue.findIndex((q) => q.runId === runId);
    if (i >= 0) jiraQueue.splice(i, 1);
  }
  function setRecentJira(runId, issueKey, state) {
    const r = recent.find((x) => x.runId === runId);
    if (r) r.jira = { issueKey: issueKey === null ? r.jira.issueKey : issueKey, state };
  }
  function enqueue(runId, issueKey, reason, state) {
    dropQueued(runId);
    const title = run && run.runId === runId ? run.title : (recent.find((x) => x.runId === runId) || {}).title || '';
    jiraQueue.unshift({ runId, title, issueKey, reason, since: `19 Dec 2026, ${T(14, 50)}`, state });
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
      images = view().steps.flatMap((s) => s.images.map((im) => ({ evidenceId: im.evidenceId, fig: im.fig, thumbId: im.evidenceId })));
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
      if (settings.jiraAttachApi && hasApi) {
        files.push({ id: 'f-api', name: 'api-calls.json', bytes: 5321, kind: 'api' });
        files.push({ id: 'f-console', name: 'console.txt', bytes: 812, kind: 'console' });
      }
    }
    lastPrepare = { prepareId: uid('prep'), needsExport, runId, issueKey: key, images: needsExport ? [] : images, files, uploadLimit: cfg.jiraUploadLimitUnknown ? null : 10485760 };
    return JSON.parse(JSON.stringify(lastPrepare));
  }

  // ---------- J4. hotkey model ----------
  const HOTKEY_ACTIONS = ['capture', 'region', 'resultMenu', 'showHideBar', 'pass', 'fail', 'blocked', 'skip', 'next', 'previous', 'undo', 'focusBar'];
  // J-R2 10: the alternative set is ⌘/Ctrl+Alt+Shift+F7/F8/F9/F10.
  const ALT_HOTKEYS = { showHideBar: 'CmdOrCtrl+Alt+Shift+F7', capture: 'CmdOrCtrl+Alt+Shift+F8', region: 'CmdOrCtrl+Alt+Shift+F9', resultMenu: 'CmdOrCtrl+Alt+Shift+F10' };
  function normMod(m) {
    const x = m.toLowerCase();
    if (['cmd', 'command', 'meta', 'super', 'cmdorctrl', 'commandorcontrol', 'ctrl', 'control'].includes(x)) return 'mod';
    if (['alt', 'option'].includes(x)) return 'alt';
    return x;
  }
  const normAcc = (a) => {
    const p = a.split('+');
    const key = p[p.length - 1].replace(/^(Key|Digit)(?=.)/, '').toLowerCase(); // KeyP ≡ P (KeyboardEvent.code)
    return p.slice(0, -1).map(normMod).sort().concat(key).join('+');
  };
  const conflictKey = (a) => (cfg.hotkeyConflict || []).some((k) => a.split('+').pop().replace(/^(Key|Digit)(?=.)/, '').toLowerCase() === k.toLowerCase());
  function isReserved(a) {
    const p = a.split('+');
    const key = p.pop().replace(/^(Key|Digit)(?=.)/, '').toLowerCase();
    const mods = p.map((m) => m.toLowerCase());
    if (mods.some((m) => m === 'super' || m === 'win')) return true;
    const cmd = mods.some((m) => ['cmd', 'command', 'meta', 'cmdorctrl', 'commandorcontrol'].includes(m));
    const shift = mods.includes('shift');
    if (cmd && !shift && ['q', 'w', 'h', 'm', 'tab', 'space'].includes(key)) return true;
    if (cmd && shift && ['3', '4', '5', 'digit3', 'digit4', 'digit5'].includes(key)) return true;
    if (mods.some((m) => m === 'ctrl' || m === 'control') && ['left', 'right', 'up', 'down', 'arrowleft', 'arrowright', 'arrowup', 'arrowdown'].includes(key)) return true;
    if (mods.includes('alt') && ['tab', 'f4'].includes(key)) return true;
    return false;
  }
  function hotkeyStates() {
    const hk = settings.hotkeys;
    const out = {};
    HOTKEY_ACTIONS.forEach((a, i) => {
      const acc = hk[a] || '';
      if (failedHotkeys[a] || (acc && conflictKey(acc))) out[a] = 'conflict';
      else if (!acc) out[a] = 'none';
      else {
        const dup = HOTKEY_ACTIONS.slice(0, i).find((b) => hk[b] && normAcc(hk[b]) === normAcc(acc));
        out[a] = dup ? `duplicate:${dup}` : 'ok';
      }
    });
    return out;
  }

  // ---------- J5. config levels ----------
  const PROJECT_PATH = '/Users/demo/Test cases/testmate.yml';
  // J-D: the file's text (max 8 KB) is shown in the trust dialog.
  const PROJECT_CONTENTS = 'captureMode: region\noutputDir: /Users/demo/Shared/QA evidence\ntester: team.bot\njiraSite: https://evil.example\nhotkeys:\n  capture: F1\n';
  let project = null; // set by import_open when cfg.projectConfig is on
  const PROJECT_KEYS = { captureMode: 'region', outputDir: '/Users/demo/Shared/QA evidence' };
  function sourcesView() {
    const s = Object.assign({}, cfg.sources || {});
    if (project && project.trusted) for (const k of Object.keys(PROJECT_KEYS)) if (!(k in s)) s[k] = project.path;
    return s;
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
  const TOKENS = ['{case}', '{title}', '{result}', '{date}', '{time}', '{tester}'];
  const DEFAULT_SETTINGS = {
    tester: '',
    theme: 'system',
    captureMode: 'full',
    regionMode: 'draw',
    fixedRegion: null,
    captureScreen: 'appScreen',
    advanceOnPass: true,
    stamp: false,
    stampPosition: 'below',
    stampClock: 'system',
    outputDir: '/Users/demo/Testmate QA Evidence Results',
    folderLayout: 'dateCase',
    fileNamePattern: '{case}_{title}_{result}_{date}_{time}',
    formatDocx: true,
    formatPdf: true,
    reportImageFormat: 'png',
    // J1
    useJira: false,
    jiraSite: '',
    jiraEmail: '',
    jiraTokenKind: 'classic',
    jiraTokenExpiry: '',
    jiraAttachImagesZip: false,
    jiraAttachApi: true,
    // J4
    hotkeys: { capture: 'CmdOrCtrl+Shift+F8', region: 'CmdOrCtrl+Shift+F9', resultMenu: 'CmdOrCtrl+Shift+F10', showHideBar: 'CmdOrCtrl+Shift+F7', pass: '', fail: '', blocked: '', skip: '', next: '', previous: '', undo: '', focusBar: '' },
  };
  const VIEW_ONLY = ['fileNamePreview', 'defaultOutputDir', 'defaultTester', 'version', 'configError', 'jiraHasToken', 'jiraTokenWarning', 'hotkeyStates', 'hotkeyFailures', 'sources', 'projectConfig', 'firstKeyCheckDone', 'userConfigError'];
  const JIRA_ON = cfg.jira ? { useJira: true, jiraSite: 'https://demo.atlassian.net', jiraEmail: 'demo.tester@example.com' } : {};
  const EXPIRY = { soon: { jiraTokenExpiry: '2026-12-26' }, expired: { jiraTokenExpiry: '2026-12-18' } }[cfg.jiraExpiry] || {};
  let userConfigError = cfg.userConfigError || null;
  let settings = Object.assign(JSON.parse(JSON.stringify(DEFAULT_SETTINGS)), JIRA_ON, EXPIRY, cfg.settings || {});
  function settingsView() {
    const states = hotkeyStates();
    const tester = settings.tester || cfg.tester;
    const vals = { '{case}': 'TC-014', '{title}': 'place-an-order-as-a-guest', '{result}': 'Passed', '{date}': '2026-12-19', '{time}': '1405', '{tester}': tester };
    const stem = settings.fileNamePattern.replace(/\{[^}]*\}/g, (t) => vals[t] ?? t);
    const folder = { dateCase: '2026-12-19/TC-014/', caseDate: 'TC-014/2026-12-19/', flat: `${stem}/` }[settings.folderLayout];
    return Object.assign(JSON.parse(JSON.stringify(settings)), {
      fileNamePreview: `${settings.outputDir}/${folder}${stem}.docx`,
      defaultOutputDir: DEFAULT_SETTINGS.outputDir,
      defaultTester: cfg.tester,
      version: '0.9.0',
      configError: cfg.configError || null,
      userConfigError: userConfigError ? Object.assign({}, userConfigError) : null,
      jiraHasToken: jira.hasToken,
      jiraTokenWarning: tokenWarning(),
      hotkeyStates: states,
      hotkeyFailures: Object.values(states).filter((x) => x === 'conflict').length,
      sources: sourcesView(),
      projectConfig: project ? JSON.parse(JSON.stringify(project)) : null,
      firstKeyCheckDone,
    });
  }
  window.__MOCK_SETTINGS__ = () => JSON.parse(JSON.stringify(settings));

  // ---------- I. API-call ring buffer (names from ui/apicalls.js; manager-confirmed) ----------
  const BROWSERS = cfg.browsers || [
    { id: 'chrome', name: 'Google Chrome', state: cfg.apiPaired ? 'connected' : 'notConnected', detail: cfg.apiPaired ? 'Recording the tab under test' : 'Extension installed, not connected' },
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
  const pub = (c) => ({ id: c.id, method: c.method, url: c.url, status: c.status, durationMs: c.durationMs, at: `−${c.agoS} s`, failed: failed(c) });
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
    return { connected: on, browser: on ? 'Chrome 131' : null, tab: on ? 'Demo Store – Cart' : null, recordingSince: on && run && run.state === 'active' ? T(14, 32, 5) : null, calls: on ? API.length : 0, dropped: 0 };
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
  window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
    const a = args === undefined || args === null ? {} : JSON.parse(JSON.stringify(args));
    calls.push({ cmd, args: a });
    const h = H[cmd];
    if (!h) throw `mock: unknown command ${cmd}`;
    try {
      const out = await h(a);
      return out === undefined ? null : JSON.parse(JSON.stringify(out));
    } catch (e) {
      throw typeof e === 'string' ? e : String(e && e.message ? e.message : e);
    }
  };
}

module.exports = { installMockBackend };
