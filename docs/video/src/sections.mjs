// The beginner walkthrough, section by section: what the voice says (Tamil script + English words),
// the Latin Tanglish for subtitles (same sentences, same order), the on-screen label
// [number, title, subtitle, part], and the footage. Audience: teammates who have never seen the app,
// so each chapter says what the feature is, why you need it, what you do, then a bridge line.
// mood (default 'feature') picks the Indic Parler-TTS delivery (build.mjs MOODS).
// Footage paths are relative to docs/. `crop` = static punch-in: [x, y, w, h] as fractions of the clip.
// Cards are rendered by render-cards.mjs into .build/cards/<name>.png.
// Footage in src/footage-v2/ (current UI) replaces a chapter's clip parts when a file matches one of
// the chapter's v2 name groups (default: id or title slug; first match per group, in order).
const G = 'guide/videos/';
const R = 'review/';

export const PARTS = { A: 'Get set up', B: 'Run a test', C: 'Finish and share', D: 'For leads and IT' };

export const sections = [
  {
    id: 'problem', label: null, card: 'problem', mood: 'problem',
    ta: 'வணக்கம்! Manual testing-ல, ஒவ்வொரு step-க்கும் Print Screen, Word-ல paste, caption type. ரொம்ப நேரம் ஆகும், steps miss ஆகும். Audit-ல prove பண்ணுங்கன்னா, evidence-அ தேடணும்.',
    lat: 'Vanakkam! Manual testing-la, ovvoru step-kkum Print Screen, Word-la paste, caption type. Romba neram aagum, steps miss aagum. Audit-la prove pannungannaa, evidence-a thedanum.',
  },
  {
    id: 'solution', label: null, card: 'solution', mood: 'upbeat',
    ta: 'அதுக்கு தான் Testmate QA Evidence, ஒரு free desktop app. Evidence-னா, நீங்க test பண்ணதுக்கு proof: screenshots, result, notes. Hotkey அழுத்துனா screenshot, ஒரு click-ல Pass அல்லது Fail. கடைசில Word, PDF report ready, எல்லாம் உங்க computer-லயே.',
    lat: 'Adhukku thaan Testmate QA Evidence, oru free desktop app. Evidence-na, neenga test pannadhukku proof: screenshots, result, notes. Hotkey azhuthunaa screenshot, oru click-la Pass alladhu Fail. Kadaisila Word, PDF report ready, ellaam unga computer-laye.',
  },
  {
    id: 'roadmap', label: null, card: 'roadmap',
    ta: 'நாலு part இருக்கு. A, setup. B, test run. C, finish and share. D, leads-க்கும் IT-க்கும். வாங்க!',
    lat: 'Naalu part irukku. A, setup. B, test run. C, finish and share. D, leads-kkum IT-kkum. Vaanga!',
  },
  // ---- A. Get set up
  {
    id: 'precheck', label: ['1', 'Install + pre-check', 'Ready in one click', 'A'],
    v2: [['precheck', 'install-pre-check', 'install-precheck', 'pre-check', 'install']],
    parts: [{ card: 'install', dur: 8 }, { src: R + 'F01/precheck-fix-path.mp4' }],
    ta: 'Releases page-ல Mac அல்லது Windows installer download பண்ணுங்க. Mac-ல முதல் தடவை, Privacy and Security-ல Open Anyway. Open பண்ணதும் pre-check ஓடும், அதாவது app ready-ஆ இருக்கான்னு ஒரு quick check. Screen Recording permission, folder, disk space, hotkeys பாக்கும். ஏதாவது missing-னா, ஒரே button-ல fix. எல்லாம் green, இப்போ Home screen.',
    lat: 'Releases page-la Mac alladhu Windows installer download pannunga. Mac-la mudhal thadavai, Privacy and Security-la Open Anyway. Open pannadhum pre-check odum, adhaavadhu app ready-aa irukkaannu oru quick check. Screen Recording permission, folder, disk space, hotkeys paakkum. Edhaavadhu missing-naa, ore button-la fix. Ellaam green, ippo Home screen.',
  },
  {
    id: 'home', label: ['2', 'Home screen', 'Where every test starts', 'A'],
    v2: [['home-tour', 'home-screen']],
    parts: [{ src: G + 'F02-home.mp4' }],
    ta: 'இது Home screen, எல்லா test-உம் இங்க தான் start. Test case-னா, எழுதி வெச்ச steps-உம் expected result-உம். அத open பண்ணலாம், இல்லன்னா Quick run. கீழ Recent runs, அதாவது முன்னாடி பண்ண test runs. முதல்ல Settings பாக்கலாம்.',
    lat: 'Idhu Home screen, ellaa test-um inga thaan start. Test case-na, ezhudhi vecha steps-um expected result-um. Adha open pannalaam, illanna Quick run. Keezha Recent runs, adhaavadhu munnaadi panna test runs. Mudhalla Settings paakkalaam.',
  },
  {
    id: 'settings', label: ['3', 'Settings basics', 'Name · folder · paper · hotkeys', 'A'],
    v2: [['settings-basics', 'settings-tour'], ['hotkeys', 'hotkeys-record']],
    parts: [{ src: G + 'F20-settings-tour.mp4', to: 6 }, { src: G + 'F07-hotkeys-record.mp4' }],
    ta: 'Settings-ல உங்க tester name, report folder, paper size A4 அல்லது Letter. Hotkey-னா keyboard shortcut. Capture-க்கு default Command Shift F8, வேணும்னா மாத்தலாம். ஒரு key-க்கு ஒரே action தான். இங்க பாருங்க, Command C மாதிரி மத்த apps use பண்ற key-அ Testmate ஏத்துக்காது. வேற combination குடுத்தா, உடனே save ஆகும். Setup done, இப்போ test cases load பண்ணலாம்.',
    lat: 'Settings-la unga tester name, report folder, paper size A4 alladhu Letter. Hotkey-na keyboard shortcut. Capture-kku default Command Shift F8, venumnaa maathalaam. Oru key-kku ore action thaan. Inga paarunga, Command C maadhiri matha apps use panra key-a Testmate ethukkaadhu. Vera combination kudutthaa, udane save aagum. Setup done, ippo test cases load pannalaam.',
  },
  // ---- B. Run a test
  {
    id: 'import', label: ['4', 'Load test cases', 'Excel · CSV · text, or Quick run', 'B'],
    v2: [['import', 'load-test-cases', 'import-test-cases'], ['quick-run', 'quickrun', 'home']], v2cut: { '02-home.mp4': [0, 12] },
    parts: [{ src: G + 'F03-import-main.mp4' }, { src: G + 'F04-quick-run.mp4', from: 0.5, to: 9 }],
    ta: 'Test cases Excel, CSV, அல்லது text file-ல இருந்தா, Open test cases click பண்ணுங்க. Column mapping-ல, எந்த column step, எந்த column expected-னு Testmate தானே கண்டுபிடிக்கும். Priya TC-014 file-அ open பண்றாங்க. Case-அ select பண்ணா steps வந்துடும். File இல்லையா? Quick run, ஒவ்வொரு capture-உம் ஒரு புது step.',
    lat: 'Test cases Excel, CSV, alladhu text file-la irundhaa, Open test cases click pannunga. Column mapping-la, endha column step, endha column expected-nu Testmate thaane kandupidikkum. Priya TC-014 file-a open panraanga. Case-a select pannaa steps vandhudum. File illaiyaa? Quick run, ovvoru capture-um oru pudhu step.',
  },
  {
    id: 'setup', label: ['5', 'Run setup', 'Details for the report cover', 'B'],
    v2: [['setup', 'run-setup']],
    parts: [{ src: R + 'F05/run-setup-main.mp4' }],
    ta: 'Run setup-ல tester, build, browser, environment fill பண்ணுங்க. Jira-னா, team bugs-ஐ track பண்ற tool. Issue key-னா, அந்த ticket-ஓட ID, உதாரணமா QA-123. இதெல்லாம் report cover-ல வரும். Start run, அவ்ளோ தான்!',
    lat: 'Run setup-la tester, build, browser, environment fill pannunga. Jira-na, team bugs-ai track panra tool. Issue key-na, andha ticket-oda ID, udhaaranamaa QA-123. Idhellaam report cover-la varum. Start run, avlo thaan!',
  },
  {
    id: 'bar', label: ['6', 'Floating bar', 'Always on top, never steals focus', 'B'],
    v2: [['bar', 'floating-bar', 'capture-bar']],
    parts: [{ src: G + 'F06-capture-bar.mp4', to: 12 }],
    ta: 'இப்போ Testmate ஒரு சின்ன floating bar ஆகும். எப்பவும் மேல இருக்கும், ஆனா உங்க app-ஓட focus-அ எடுக்காது. Step, expected result, Capture, result buttons எல்லாம் இங்க.',
    lat: 'Ippo Testmate oru chinna floating bar aagum. Eppavum mela irukkum, aanaa unga app-oda focus-a edukkaadhu. Step, expected result, Capture, result buttons ellaam inga.',
  },
  {
    id: 'capture', label: ['7', 'Capture screenshots', 'Full screen or region', 'B'],
    v2: [['capture', 'capture-screenshots', 'region'], ['ask', 'capture-ask']],
    parts: [{ src: G + 'F08-region.mp4' }, { src: G + 'F08-ask.mp4', to: 6 }],
    ta: 'Capture hotkey அழுத்துனா full screen screenshot. ஒரு part மட்டும் வேணும்னா region: screen freeze ஆகும், box drag பண்ணி Enter, simple-ஆ. Screenshots full resolution-ல save ஆகும். அடுத்து, result mark பண்ணலாம்.',
    lat: 'Capture hotkey azhuthunaa full screen screenshot. Oru part mattum venumnaa region: screen freeze aagum, box drag panni Enter, simple-aa. Screenshots full resolution-la save aagum. Adutthu, result mark pannalaam.',
  },
  {
    id: 'mark', label: ['8', 'Mark results', 'Pass · Fail · Blocked · Skip', 'B'],
    v2: [['mark', 'mark-results', 'mark-pass', 'mark-steps']],
    parts: [{ src: G + 'F09-mark-steps.mp4', to: 9.5, crop: [0, 0, 1, 0.58] }, { src: G + 'F09-mark-steps.mp4', from: 9.5, to: 13.5 }],
    ta: 'நாலு result இருக்கு. Pass-னா சரியா வேல செய்யுது, Fail-னா இல்ல. Blocked-னா வேற problem-னால test பண்ண முடியல, Skip-னா இப்போ விட்டுட்டோம். Pass அழுத்துனா அடுத்த step-க்கு போயிடும், தப்புனா Undo. Fail ஆனா? பாருங்க.',
    lat: 'Naalu result irukku. Pass-na sariyaa vela seyyudhu, Fail-na illa. Blocked-na vera problem-naala test panna mudiyala, Skip-na ippo vittuttom. Pass azhuthunaa adutha step-kku poyidum, thappunaa Undo. Fail aanaa? Paarunga.',
  },
  {
    id: 'fail', label: ['9', 'Fail panel + severity', 'Your note is never lost', 'B'],
    v2: [['fail', 'fail-panel', 'fail-panel-severity']],
    parts: [{ src: G + 'F10-fail-panel.mp4', to: 6.5 }],
    ta: 'Payment step-ல error, Priya Fail அழுத்துறாங்க. Fail panel-ல என்ன நடந்ததுன்னு type பண்ணுங்க. Severity-னா bug எவ்வளவு serious: Critical, Major, Minor, Trivial. Esc அழுத்தினாலும், crash ஆனாலும், text draft-ஆ இருக்கும்.',
    lat: 'Payment step-la error, Priya Fail azhuthuraanga. Fail panel-la enna nadandhadhunnu type pannunga. Severity-na bug evvalavu serious: Critical, Major, Minor, Trivial. Esc azhuthinaalum, crash aanaalum, text draft-aa irukkum.',
  },
  {
    id: 'extension', label: ['10', 'Browser extension', 'API calls on a failed step', 'B'],
    v2: [['extension', 'browser-extension', 'api-calls', 'fail-panel-api']],
    parts: [{ card: 'extension', dur: 7 }, { src: G + 'F11-fail-panel-api.mp4' }],
    ta: 'Web app screen பின்னாடி server-ஓட பேசுது, அத API calls-னு சொல்லுவோம். Browser extension-னா, Chrome அல்லது Edge-ல add பண்ற சின்ன tool. Settings-ல Install browser extension, அப்புறம் Chrome-ல Load unpacked. Step fail ஆனா, failing API call-அ select பண்ணி attach பண்ணுங்க. Password, card number மாதிரி secrets mask ஆயிடும்.',
    lat: 'Web app screen pinnaadi server-oda pesudhu, adha API calls-nu solluvom. Browser extension-na, Chrome alladhu Edge-la add panra chinna tool. Settings-la Install browser extension, appuram Chrome-la Load unpacked. Step fail aanaa, failing API call-a select panni attach pannunga. Password, card number maadhiri secrets mask aayidum.',
  },
  {
    id: 'resume', label: ['11', 'Auto-save + resume', 'Every click is saved', 'B'],
    v2: [['resume', 'auto-save-resume', 'autosave-resume', 'auto-save']],
    parts: [{ src: G + 'F12-resume-after-crash.mp4', from: 0, to: 8 }],
    ta: 'Laptop crash ஆனாலும் கவலை வேண்டாம், ஒவ்வொரு click-உம் save ஆகும். Resume அழுத்துனா போதும், விட்ட இடத்துல தொடரலாம். இப்போ part C, finish and share.',
    lat: 'Laptop crash aanaalum kavalai vendaam, ovvoru click-um save aagum. Resume azhuthunaa podhum, vitta idathula thodaralaam. Ippo part C, finish and share.',
  },
  // ---- C. Finish and share
  {
    id: 'review', label: ['12', 'Review', 'Fix anything before export', 'C'],
    v2: [['review', 'review-edit']],
    parts: [{ src: G + 'F13-review-edit.mp4' }],
    ta: 'Finish பண்ணதும் Review screen, report-க்கு முன்னாடி ஒரு last check. Step name, status மாத்தலாம், status மாத்த ஒரு reason கேக்கும். எல்லா edits-உம் report-ல audit line-ஆ வரும்.',
    lat: 'Finish pannadhum Review screen, report-kku munnaadi oru last check. Step name, status maathalaam, status maattha oru reason kekkum. Ellaa edits-um report-la audit line-aa varum.',
  },
  {
    id: 'export', label: ['13', 'Export report', 'Word · PDF/A · original images', 'C'],
    v2: [['export', 'export-report', 'export-word-pdf-a', 'export-word-pdfa']],
    parts: [{ src: G + 'F14-export-main.mp4', to: 7 }, { card: 'results-folder', dur: 7 }, { scroll: 'word-tall', dur: 12 }, { card: 'pdf-p1', dur: 3 }, { card: 'pdf-p2', dur: 2.5 }, { card: 'pdf-p6', dur: 3 }, { card: 'pdf-p7', dur: 2.5 }, { card: 'results-images', dur: 6 }],
    ta: 'Export report அழுத்துனா, report உங்க computer-ல save ஆகும். மறுபடி export பண்ணா version 2, பழையது அப்படியே. இப்போ என்ன கிடைக்குதுன்னு பாக்கலாம். Run folder-ல ஒரு Word file, ஒரு PDF file, screenshots இருக்கற images folder, அப்புறம் manifest.json. Manifest-னா, ஒவ்வொரு file-ஓட checksum list, Verify இத தான் use பண்ணும். Word report-ல, cover-ல overall result, Jira key, environment, summary table. அப்புறம் ஒவ்வொரு step-உம் அதோட screenshot-ஓட. Step 5 Fail, actual result-உம் severity Major-உம் இருக்கு. Word-ங்கறதால, தேவைன்னா edit பண்ணலாம். PDF/A-னா, பல வருஷம் கழிச்சும் open ஆகுற long-term archive PDF. இது archive-க்கு, change பண்ண முடியாது, Verify-ல prove பண்ணலாம். Images folder-ல எல்லா screenshots-உம் full resolution-ல, step number, figure number-ஓட.',
    lat: 'Export report azhuthunaa, report unga computer-la save aagum. Marupadi export pannaa version 2, pazhayadhu appadiye. Ippo enna kidaikkudhunnu paakkalaam. Run folder-la oru Word file, oru PDF file, screenshots irukkara images folder, appuram manifest.json. Manifest-na, ovvoru file-oda checksum list, Verify idha thaan use pannum. Word report-la, cover-la overall result, Jira key, environment, summary table. Appuram ovvoru step-um adhoda screenshot-oda. Step 5 Fail, actual result-um severity Major-um irukku. Word-ngaradhaala, thevainnaa edit pannalaam. PDF/A-na, pala varusham kazhichum open aagura long-term archive PDF. Idhu archive-kku, change panna mudiyaadhu, Verify-la prove pannalaam. Images folder-la ellaa screenshots-um full resolution-la, step number, figure number-oda.',
  },
  {
    id: 'verify', label: ['14', 'Verify', 'Proves the files were not changed', 'C'],
    v2: [['verify', 'verify-app', 'verify-files']],
    parts: [{ src: G + 'F15-verify-app.mp4' }],
    ta: 'ஒவ்வொரு file-க்கும் ஒரு checksum, அதாவது ஒரு fingerprint. File மாறினா fingerprint-உம் மாறிடும். Verify files அழுத்துனா, files மாறலன்னு prove பண்ணும். இப்போ share பண்ணலாம்.',
    lat: 'Ovvoru file-kkum oru checksum, adhaavadhu oru fingerprint. File maarinaa fingerprint-um maaridum. Verify files azhuthunaa, files maaralannu prove pannum. Ippo share pannalaam.',
  },
  {
    id: 'privacy', label: ['15', 'Privacy check', 'Nothing leaves without your OK', 'C'],
    v2: [['privacy', 'privacy-check']],
    parts: [{ src: G + 'F17-privacy-check.mp4' }],
    ta: 'Jira-க்கு அனுப்புறதுக்கு முன்னாடி privacy check: என்ன வெளிய போகுதுன்னு நீங்களே பாக்கலாம். Customer data இருக்கற screenshot-அ untick பண்ணுங்க. Untick பண்ண screenshot Jira-க்கு போகாது, உங்க computer-ல மட்டும் இருக்கும். I checked tick பண்ணா தான் Upload வேல செய்யும்.',
    lat: 'Jira-kku anuppuradhukku munnaadi privacy check: enna veliya pogudhunnu neengale paakkalaam. Customer data irukkara screenshot-a untick pannunga. Untick panna screenshot Jira-kku pogaadhu, unga computer-la mattum irukkum. I checked tick pannaa thaan Upload vela seyyum.',
  },
  {
    id: 'jira', label: ['16', 'Jira connect + upload', 'Offline? It waits and retries', 'C'],
    v2: [['jira', 'jira-upload', 'jira-connect-upload', 'connect-upload'], ['jira-offline', 'offline-retry', 'offline-queue-retry']],
    parts: [{ src: G + 'F18-connect-upload.mp4' }, { src: G + 'F18-offline-queue-retry.mp4', from: 7, to: 14 }, { card: 'jira-issue', dur: 7 }],
    ta: 'Jira connect ஒரு தடவை தான்: site, email, API token paste பண்ணி Connect. API token-னா password-க்கு பதிலா ஒரு safe key, keychain-ல இருக்கும். Upload பண்ணா report-உம் comment-உம் Jira issue-ல வந்துடும். Upload ஆனதும், Uploaded to QA-123-னு பச்சையா காட்டும். Network இல்லன்னா Home-ல காத்திருக்கும், Retry now அழுத்துனா போயிடும். ரொம்ப easy. Jira issue-ல, Testmate comment-ல result, build, URL, browser, severity, கூடவே Word, PDF, images zip attach ஆயிருக்கும்.',
    lat: 'Jira connect oru thadavai thaan: site, email, API token paste panni Connect. API token-na password-kku badhilaa oru safe key, keychain-la irukkum. Upload pannaa report-um comment-um Jira issue-la vandhudum. Upload aanadhum, Uploaded to QA-123-nu pachaiyaa kaattum. Network illanna Home-la kaathirukkum, Retry now azhuthunaa poyidum. Romba easy. Jira issue-la, Testmate comment-la result, build, URL, browser, severity, koodave Word, PDF, images zip attach aayirukkum.',
  },
  {
    id: 'bug', label: ['17', 'Log or link a bug', 'Straight from the failed step', 'C'],
    v2: [['bug', 'log-bug', 'log-bug-in-jira', 'log-or-link-a-bug', 'log-link-bug'], ['link-bug', 'link-existing-bug']],
    parts: [{ src: G + 'F19-log-bug.mp4' }, { src: G + 'F19-link-bug.mp4', to: 6 }],
    ta: 'Fail step-ல இருந்தே Log bug in Jira. Steps, actual result, environment எல்லாம் ready-ஆ fill ஆகும், severity-ல இருந்து priority. Bug ஏற்கனவே இருந்தா, Link existing bug.',
    lat: 'Fail step-la irundhe Log bug in Jira. Steps, actual result, environment ellaam ready-aa fill aagum, severity-la irundhu priority. Bug erkanave irundhaa, Link existing bug.',
  },
  {
    id: 'retest', label: ['18', 'Retest after a fix', 'A new run, linked to the old one', 'C'],
    v2: [['retest', 'retest-after-a-fix']],
    parts: [{ src: G + 'F16-retest.mp4', from: 9.6, to: 15 }, { src: G + 'F16-retest.mp4', from: 23.5 }],
    ta: 'Developer fix பண்ணதும், Retest this case. புது build குடுத்தா, அதே case-க்கு புது run, பழைய run-ஓட link-ஓட. இது tester flow. இப்போ part D, leads-க்கும் IT-க்கும்.',
    lat: 'Developer fix pannadhum, Retest this case. Pudhu build kuduthaa, adhe case-kku pudhu run, pazhaya run-oda link-oda. Idhu tester flow. Ippo part D, leads-kkum IT-kkum.',
  },
  // ---- D. For leads and IT
  {
    id: 'teamfile', label: ['19', 'Team settings file', 'Same report for the whole team', 'D'],
    v2: [['teamfile', 'team-settings-file', 'settings-team-file', 'team-settings', 'team-file', 'settings']],
    parts: [{ src: G + 'F20-team-settings-file.mp4', from: 2 }],
    ta: 'Team settings file-னா testmate.yml-னு ஒரு சின்ன file. Team lead அத test cases folder-ல வெச்சா, எல்லாருக்கும் ஒரே settings, ஒரே report. Settings-ல மேல ஒரு banner வரும், Project settings file in use-னு. Team file மாத்துன settings பக்கத்துல Overridden by-னு note இருக்கும். முதல்ல trust பண்ணலாமான்னு கேக்கும்.',
    lat: 'Team settings file-na testmate.yml-nu oru chinna file. Team lead adha test cases folder-la vechaa, ellaarukkum ore settings, ore report. Settings-la mela oru banner varum, Project settings file in use-nu. Team file maathuna settings pakkatthula Overridden by-nu note irukkum. Mudhalla trust pannalaamaannu kekkum.',
  },
  {
    id: 'protection', label: ['20', 'Screenshot protection', 'Hidden from shares by default', 'D'],
    v2: [['protection', 'screenshot-protection', 'what-viewers-see']],
    parts: [{ src: G + 'F21-what-viewers-see.mp4' }],
    ta: 'Default-ஆ Testmate window screenshots-லயும் screen share-லயும் தெரியாது. Bar menu-ல, இந்த run-க்கு மட்டும் Show in screen shares-உம் இருக்கு. Demo பண்ணும்போது Settings-ல off பண்ணலாம்.',
    lat: 'Default-aa Testmate window screenshots-layum screen share-layum theriyaadhu. Bar menu-la, indha run-kku mattum Show in screen shares-um irukku. Demo pannumbodhu Settings-la off pannalaam.',
  },
  {
    id: 'cli', label: ['21', 'Command line', 'For CI and IT', 'D'],
    v2: [['cli', 'command-line', 'verify-cli']],
    parts: [{ src: G + 'F15-verify-cli.mp4', to: 7.5, crop: [0, 0, 0.72, 0.42] }],
    ta: 'Command line-னா, terminal-ல type பண்ற commands. CI-னா, code மாறும்போது automatic-ஆ ஓடுற checks. verify command, files மாறலன்னா exit code zero. config check, team file-ல typo இருந்தா exit code one, எந்த line-னு சொல்லும். Fix பண்ணா மறுபடி zero.',
    lat: 'Command line-na, terminal-la type panra commands. CI-na, code maarumbodhu automatic-aa odura checks. verify command, files maaralannaa exit code zero. config check, team file-la typo irundhaa exit code one, endha line-nu sollum. Fix pannaa marupadi zero.',
  },
  // ---- Outro
  {
    id: 'mcp', label: null, card: 'mcp',
    ta: 'Coming soon: MCP, அதாவது AI apps Testmate-அ use பண்ண ஒரு standard வழி. நீங்க allow பண்ணா மட்டும் தான், upload-க்கு privacy check கட்டாயம்.',
    lat: 'Coming soon: MCP, adhaavadhu AI apps Testmate-a use panna oru standard vazhi. Neenga allow pannaa mattum thaan, upload-kku privacy check kattaayam.',
  },
  {
    id: 'recap', label: null, card: 'recap', mood: 'upbeat',
    ta: 'Recap: Setup, Run, Finish, Share. நேரம் மிச்சம், audit-ready evidence, எல்லாம் local.',
    lat: 'Recap: Setup, Run, Finish, Share. Neram micham, audit-ready evidence, ellaam local.',
  },
  {
    id: 'cta', label: null, card: 'cta', mood: 'upbeat',
    ta: 'Testmate free, open source, Mac-லயும் Windows-லயும். Releases page-ல download பண்ணி, அடுத்த test cycle-ல try பண்ணுங்க. நன்றி!',
    lat: 'Testmate free, open source, Mac-layum Windows-layum. Releases page-la download panni, adutha test cycle-la try pannunga. Nandri!',
  },
];
