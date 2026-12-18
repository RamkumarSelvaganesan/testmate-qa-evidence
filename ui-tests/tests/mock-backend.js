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
//   fixResolves: boolean            precheck_fix on Screen Recording turns 'blocking' into 'ready'
//                                   (default false: like the real app, the row then asks for a restart)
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
  const recent = [];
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
    return { id: uid('step'), text, expected: expected || '', data: '', status: 'notRun', actual: '', reason: '', blockedCategory: null, attempts: 1, images: [], editedInReview: false, nameEdited: false, changes: [] };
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
      images: st.images.map((im, k) => ({ evidenceId: im.evidenceId, fig: `Fig ${i + 1}.${k + 1}`, caption: `Fig ${i + 1}.${k + 1} · 14:05:0${k} +05:30` })),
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
      notice: null,
      exportedVersion: exportVersion || null,
      changedSinceExport: !!exportVersion && !!run.changedSinceExport,
      reopenedAt: (run.reopenedAt || []).slice(),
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
    run.reopenedAt.push(`14:3${run.reopenedAt.length + 2} +05:30`);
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
    recent.unshift({ runId: run.runId, caseId: run.caseId, title: run.title, startedAt: '18 Dec 2026 14:05 +05:30', state: 'active', overall: null });
    return view();
  }

  const H = {
    app_state: () => ({ firstLaunch: cfg.firstLaunch, requiredFailing: cfg.precheck === 'blocking', tester: cfg.tester, recentRuns: recent.slice(0, 10) }),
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
      return { fileName: loaded.fileName, cases: loaded.cases.map((c) => ({ caseId: c.caseId, title: c.title, steps: c.steps.length })), badRows: loaded.badRows };
    },
    samples_open: () => '/Users/demo/Testmate QA Evidence Results/samples',
    run_start: ({ caseId = null, tester, env, jiraKey, title }) => {
      if (jiraKey && !/^[A-Z][A-Z0-9]*-\d+$/.test(jiraKey)) throw 'Use the format ABC-123 for the Jira key: project key, dash, number.';
      const base = { tester: tester || cfg.tester, env: Object.assign({ baseUrl: '', build: '', browser: '', testAccount: '' }, env || {}), jiraKey: jiraKey || '' };
      if (caseId === null) return newRun({ ...base, quick: true, caseId: '', title: (title && title.trim()) || 'untitled_2026-12-18_14-05' });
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
    run_capture: () => {
      needActive();
      if (cfg.diskFull) throw DISK_FULL;
      if (needsStepForCapture()) {
        run.steps.push(makeStep(`Step ${run.steps.length + 1}`));
        run.cursor = run.steps.length - 1;
      }
      const st = run.steps[run.cursor];
      if (!st) throw 'No such step.';
      st.images.push({ evidenceId: uid('ev') });
      return { run: view(), toast: `Saved Fig ${run.cursor + 1}.${st.images.length}`, warning: cfg.captureWarning || null };
    },
    // Spec B: correct a status in Review (active or ended); attempts unchanged.
    review_set_status: ({ stepId, status, actual, reason, category }) => {
      need();
      const st = stepById(stepId);
      checkStatus(status, actual, reason, category);
      if (st.status !== status) st.changes.push({ at: `14:3${st.changes.length} +05:30`, from: st.status, to: status });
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
    run_finish: () => {
      needActive();
      if (run.quick && imageCount() === 0) throw 'Finish needs at least one capture in a quick run.';
      run.state = 'ended';
      return view();
    },
    evidence_thumb: ({ evidenceId }) => {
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
  };

  window.__TAURI_INTERNALS__ = window.__TAURI_INTERNALS__ || {};
  window.__TAURI_INTERNALS__.invoke = async (cmd, args) => {
    const a = args === undefined || args === null ? {} : JSON.parse(JSON.stringify(args));
    calls.push({ cmd, args: a });
    const h = H[cmd];
    if (!h) throw `mock: unknown command ${cmd}`;
    try {
      const out = h(a);
      return out === undefined ? null : JSON.parse(JSON.stringify(out));
    } catch (e) {
      throw typeof e === 'string' ? e : String(e && e.message ? e.message : e);
    }
  };
}

module.exports = { installMockBackend };
