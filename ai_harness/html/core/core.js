// Mock model of ai_harness. No DOM in here — pages render this.
(function () {
'use strict';

let seq = 0;
const nid = (p) => p + '_' + (++seq);

const ZAP_EDIT_BODY = [
  'replace /home/zakke/ProgStuff/egui/ai_harness/app/src/ui/chatbox.rs',
  '@old',
  '    const MIN_H: f32 = 240.0;',
  '@new',
  '    const MIN_H: f32 = 260.0;',
  '@end'
].join('\n');

const SCRIPTS = [
  {
    reasoning: ['Nothing to look up here.', 'Answering directly.'],
    reply: 'A bottom panel reuses the height it had on the previous frame. If whatever is inside it can shrink to nothing, the panel follows it down and the reply area above never gets its space back. The floor is what stops that: the panel keeps a minimum height equal to the chatbox default, so the box always fits and no gap is left under it.',
    block: null
  },
  {
    reasoning: ['They want the counter, not the prose.', 'Searching the controller folder.'],
    reply: 'Checking where the cap is enforced.',
    block: { type: 'zap', auto: true, body: 'rg -n "in a row" /home/zakke/ProgStuff/egui/ai_harness/app/src/controller' }
  },
  {
    reasoning: ['The floor is a constant in chatbox.rs.', 'One replace is enough.'],
    reply: 'Raising the chatbox floor to 260.',
    block: { type: 'zap', auto: false, body: ZAP_EDIT_BODY }
  },
  {
    reasoning: ['A build tells them whether the tree is clean.', 'One command, tailed.'],
    reply: 'Let me see whether the tree builds before touching anything else.',
    block: { type: 'shell', auto: false, body: 'cd /home/zakke/ProgStuff/egui/ai_harness && cargo build 2>&1 | tail -20' }
  },
  {
    reasoning: ['That check runs constantly.', 'Proposing it as pre-approved.'],
    reply: 'You run that check all the time. Want it pre-approved for this chat?',
    block: { type: 'propose', auto: false, body: 'cd /home/zakke/ProgStuff/egui/ai_harness && cargo check 2>&1 | tail -5' }
  },
  {
    reasoning: ['The panel API moved between releases.', 'Worth a search rather than a read.'],
    reply: 'The panel API has moved around between releases. Searching instead of guessing.',
    block: { type: 'websearch', auto: false, body: 'egui latest release, Panel API changes, is Panel::bottom still current' }
  }
];

const FOLLOW = {
  read: 'Found it: the counter is checked in controller/turn.rs before the read runs, and nothing else in that folder touches it.',
  zap_ok: 'Done. The chatbox floor is 260 now instead of 240.',
  zap_err: 'That chain failed: the replace found no match. Retrying with the anchor from the file I just read.',
  denied: 'Fine, leaving it as it is.',
  shell_ok: 'The build finished with exit code 0 and no warnings on the lines it printed.',
  preapproved: 'That one is on the list now, so it runs without asking. Trying it:',
  search: 'The search came back: Panel::bottom is still current in the latest release and the sizing behaviour has not changed.'
};

const SHELL_LINES = [
  '   Compiling ai_harness_core v0.1.0 (/home/zakke/ProgStuff/egui/ai_harness/app_core)',
  '   Compiling ai_harness v0.1.0 (/home/zakke/ProgStuff/egui/ai_harness/app)',
  '    Finished dev [unoptimized] target(s) in 6.42s'
];

function makeChat(name) {
  return {
    id: nid('chat'),
    name: name || 'new chat',
    saved: false,
    turns: [],
    preApprovals: [],
    working: false,
    searching: false,
    pending: null,
    heldReport: null,
    shell: null,
    statusLine: null,
    note: null,
    draft: '',
    draftChips: [],
    historyIndex: null,
    thinking: null,
    readStreak: 0,
    zapErrors: 0,
    formatErrors: 0,
    script: 0,
    timers: []
  };
}

class App {
  constructor() {
    this.chats = [];
    this.tabs = [];
    this.activeTab = null;
    this.fontSize = 14;
    this.geminiKey = 'demo-key';
    this.settingsOpen = false;
    this.chipPreview = null;
    this.focusRequest = 0;
    this.popupNote = null;
    this._listeners = new Set();
  }

  on(fn) { this._listeners.add(fn); return () => this._listeners.delete(fn); }
  emit() { for (const fn of this._listeners) fn(); }
  get chat() { return this.chats.find((c) => c.id === this.activeTab) || null; }
  requestFocus() { this.focusRequest++; }

  // ---------- chats, tabs ----------
  newChat() {
    const c = makeChat('new chat');
    this.chats.push(c);
    this.tabs.push(c.id);
    this.activeTab = c.id;
    this.requestFocus();
    this.emit();
    return c;
  }

  selectChat(id) {
    if (!this.chats.find((c) => c.id === id)) return;
    if (this.tabs.indexOf(id) < 0) this.tabs.push(id);
    this.activeTab = id;
    this.requestFocus();
    this.emit();
  }

  activateTab(id) {
    if (this.tabs.indexOf(id) < 0) return;
    this.activeTab = id;
    this.requestFocus();
    this.emit();
  }

  closeTab(id) {
    const c = this.chats.find((ch) => ch.id === id);
    if (c && c.working) return;
    const i = this.tabs.indexOf(id);
    if (i < 0) return;
    this.tabs.splice(i, 1);
    if (this.activeTab === id) this.activeTab = this.tabs[i] || this.tabs[i - 1] || null;
    this.emit();
  }

  renameChat(id, name) {
    const c = this.chats.find((ch) => ch.id === id);
    if (!c) return;
    c.name = (name || '').trim() || c.name;
    this.emit();
  }

  deleteChat(id) {
    const c = this.chats.find((ch) => ch.id === id);
    if (!c || c.working) return;
    this.clearTimers(c);
    this.chats = this.chats.filter((ch) => ch.id !== id);
    const i = this.tabs.indexOf(id);
    if (i >= 0) this.tabs.splice(i, 1);
    if (this.activeTab === id) this.activeTab = this.tabs[0] || null;
    this.emit();
  }

  sidebarChats() {
    const saved = this.chats.filter((c) => c.saved);
    const open = this.chat;
    if (open && !open.saved) return [open].concat(saved);
    return saved;
  }

  // ---------- composer ----------
  setDraft(text) {
    const c = this.chat; if (!c) return;
    c.draft = text;
    this.emit();
  }

  addPastedChip(text) {
    const c = this.chat; if (!c) return;
    const visible = text.replace(/\s+$/, '');
    if (!visible.trim()) return;
    if (visible.length < 1000) {
      c.draft = c.draft + text + '\n';
      this.emit();
      return;
    }
    c.draftChips.push({ id: nid('chip'), chars: visible.length, text: visible });
    this.emit();
  }

  removeDraftChip(id) {
    const c = this.chat; if (!c) return;
    c.draftChips = c.draftChips.filter((x) => x.id !== id);
    this.emit();
  }

  sendFromComposer() {
    const c = this.chat; if (!c) return;
    if (!c.draft.trim() && !c.draftChips.length) return;
    if (c.working) { this.holdNote(); return; }
    const chips = c.draftChips.slice();
    const bodies = chips.map((x) => x.text).join('\n');
    const typed = c.draft;
    const full = bodies ? (typed ? bodies + '\n' + typed : bodies) : typed;
    c.draft = '';
    c.draftChips = [];
    this.pushUser(c, full, { chips: chips, ctxKind: 'message' });
    this.requestFocus();
  }

  holdNote() {
    const c = this.chat; if (!c) return;
    if (!c.draft.trim() && !c.draftChips.length) return;
    c.note = { text: c.draft, chips: c.draftChips.slice() };
    c.draft = '';
    c.draftChips = [];
    this.emit();
  }

  unholdNote() {
    const c = this.chat; if (!c || !c.note) return;
    c.draft = c.note.text;
    c.draftChips = c.note.chips.slice();
    c.note = null;
    this.requestFocus();
    this.emit();
  }

  // ---------- turn machinery ----------
  clearTimers(chat) {
    for (const t of chat.timers) { clearTimeout(t); clearInterval(t); }
    chat.timers = [];
  }

  respond(chat, ctx) {
    if (ctx.kind === 'result') {
      return {
        reasoning: ['Back with the result.', 'Writing up the next step.'],
        reply: ctx.text || 'Understood.',
        block: null
      };
    }
    const s = SCRIPTS[chat.script % SCRIPTS.length];
    chat.script++;
    return {
      reasoning: s.reasoning.slice(),
      reply: s.reply,
      block: s.block ? Object.assign({}, s.block) : null
    };
  }

  pushUser(chat, text, opts) {
    opts = opts || {};
    const userMsg = {
      text: text,
      chips: opts.chips || [],
      auto: !!opts.auto,
      label: opts.label || null
    };
    const turn = { id: nid('turn'), user: userMsg, reply: { text: '', interrupted: false, done: false, autoRead: false } };
    chat.turns.push(turn);
    chat.saved = true;
    chat.historyIndex = null;
    const plan = opts.plan || this.respond(chat, { kind: opts.ctxKind || 'message', text: opts.ctxText || '' });
    this.runTurn(chat, turn, plan);
    this.emit();
    return turn;
  }

  runTurn(chat, turn, plan) {
    this.clearTimers(chat);
    chat.working = true;
    chat.statusLine = null;
    chat.thinking = { phase: 'thinking', current: '', full: '', idx: 0 };
    const reason = (plan.reasoning || []).slice();
    const stepSnippet = () => {
      const t = chat.thinking;
      if (!t || t.phase !== 'thinking') return;
      if (t.idx < reason.length) {
        t.current = reason[t.idx++];
        t.full += (t.full ? '\n' : '') + t.current;
        this.emit();
      }
    };
    stepSnippet();
    chat.timers.push(setInterval(stepSnippet, 1400));
    chat.timers.push(setTimeout(() => {
      if (chat.thinking) chat.thinking.phase = 'stopped';
      this.streamReply(chat, turn, plan);
    }, 2300));
  }

  streamReply(chat, turn, plan) {
    const full = plan.reply || '';
    let i = 0;
    const step = () => {
      if (!chat.working) return;
      i = Math.min(full.length, i + 3 + Math.floor(Math.random() * 5));
      turn.reply.text = full.slice(0, i);
      this.emit();
      if (i < full.length) chat.timers.push(setTimeout(step, 20));
      else this.finishReply(chat, turn, plan);
    };
    step();
  }

  finishReply(chat, turn, plan) {
    turn.reply.done = true;
    if (!plan.block) {
      chat.working = false;
      this.emit();
      return;
    }
    this.deliverBlock(chat, turn, plan.block);
  }

  deliverBlock(chat, turn, block) {
    if (block.type === 'zap' && block.auto) {
      turn.reply.autoRead = true;
      chat.readStreak++;
      if (chat.readStreak > 35) {
        chat.working = false;
        chat.statusLine = '35 reads in a row. The chain is waiting; press Continue to let it go on.';
        this.emit();
        return;
      }
      chat.working = true;
      this.emit();
      chat.timers.push(setTimeout(() => {
        const body = '=== read result, no approval needed ===\n' +
          'controller/turn.rs:118  let cap = 35;\n' +
          'controller/turn.rs:204  if reads_in_a_row > cap {\n' +
          'controller/turn.rs:311  reads_in_a_row = 0;\n' +
          '[read: 3 matches]';
        this.pushUser(chat, body, { auto: true, label: 'auto-run read', ctxKind: 'result', ctxText: FOLLOW.read });
      }, 1000));
      return;
    }

    if (block.type === 'shell') {
      const cmd = block.body.trim();
      if (chat.preApprovals.indexOf(cmd) >= 0) {
        this.runShell(chat, cmd, true);
        return;
      }
    }

    chat.working = false;
    chat.pending = {
      id: nid('blk'),
      type: block.type,
      body: block.body,
      denyOpen: false,
      denyReason: ''
    };
    this.popupNote = 'A block is waiting in ' + chat.name + '.';
    this.emit();
  }

  // ---------- approvals ----------
  approve() {
    const chat = this.chat;
    if (!chat || !chat.pending) return;
    const p = chat.pending;
    chat.pending = null;
    this.popupNote = null;

    if (p.type === 'zap') {
      chat.working = true;
      this.emit();
      chat.timers.push(setTimeout(() => {
        chat.working = false;
        this.pushUser(chat, '=== zap report ===\napplied 1 change to ui/chatbox.rs\n[zap: ok]', { ctxKind: 'result', ctxText: FOLLOW.zap_ok });
      }, 1200));
    } else if (p.type === 'shell') {
      this.runShell(chat, p.body.trim(), false);
    } else if (p.type === 'propose') {
      const cmd = p.body.trim();
      let msg = 'pre-approved';
      if (chat.preApprovals.indexOf(cmd) >= 0) msg = 'already approved';
      else chat.preApprovals.push(cmd);
      this.pushUser(chat, msg, {
        plan: {
          reasoning: ['Good, that one will not ask again.', 'Running it now.'],
          reply: FOLLOW.preapproved,
          block: { type: 'shell', auto: false, body: cmd }
        }
      });
    } else if (p.type === 'websearch') {
      this.runSearch(chat, p.body);
    }
    this.requestFocus();
    this.emit();
  }

  openDeny() {
    const c = this.chat;
    if (!c || !c.pending) return;
    c.pending.denyOpen = true;
    c.pending.denyReason = '';
    this.emit();
  }

  cancelDeny() {
    const c = this.chat;
    if (!c || !c.pending) return;
    c.pending.denyOpen = false;
    c.pending.denyReason = '';
    this.emit();
  }

  setDenyReason(t) {
    const c = this.chat;
    if (!c || !c.pending) return;
    c.pending.denyReason = t;
  }

  sendDeny() {
    const c = this.chat;
    if (!c || !c.pending) return;
    const p = c.pending;
    c.pending = null;
    this.popupNote = null;
    const reason = (p.denyReason || '').trim();
    let msg;
    if (p.type === 'propose') msg = 'pre-approval denied';
    else if (p.type === 'websearch') msg = 'denied, not run';
    else msg = 'denied, not run';
    if (reason) msg += '. reason: ' + reason;

    if (p.type === 'propose' || p.type === 'websearch') {
      this.pushUser(c, msg, { ctxKind: 'result', ctxText: FOLLOW.denied });
    } else {
      c.heldReport = { report: msg, reason: '' };
    }
    this.requestFocus();
    this.emit();
  }

  setHeldReason(t) {
    const c = this.chat;
    if (!c || !c.heldReport) return;
    c.heldReport.reason = t;
  }

  sendHeldReport() {
    const c = this.chat;
    if (!c || !c.heldReport) return;
    const h = c.heldReport;
    c.heldReport = null;
    const reason = (h.reason || '').trim();
    this.pushUser(c, reason ? h.report + '\n\n' + reason : h.report, { ctxKind: 'result', ctxText: FOLLOW.denied });
    this.requestFocus();
    this.emit();
  }

  dismissHeldReport() {
    const c = this.chat;
    if (!c || !c.heldReport) return;
    const h = c.heldReport;
    c.heldReport = null;
    this.pushUser(c, h.report, { ctxKind: 'result', ctxText: FOLLOW.denied });
    this.emit();
  }

  // ---------- shell ----------
  runShell(chat, cmd, auto) {
    chat.shell = { status: 'running', command: cmd, out: '$ ' + cmd + '\n', code: null };
    chat.working = true;
    this.emit();
    let i = 0;
    const iv = setInterval(() => {
      if (!chat.shell || chat.shell.status !== 'running') { clearInterval(iv); return; }
      if (i < SHELL_LINES.length) {
        chat.shell.out += SHELL_LINES[i++] + '\n';
        this.emit();
      } else {
        clearInterval(iv);
        chat.shell.status = 'done';
        chat.shell.code = 0;
        chat.working = false;
        this.emit();
        if (auto) {
          const out = chat.shell.out;
          chat.shell = null;
          this.pushUser(chat, '=== shell output ===\n' + out + '[exit 0]', { ctxKind: 'result', ctxText: FOLLOW.shell_ok });
        }
      }
    }, 320);
    chat.timers.push(iv);
  }

  interruptShell() {
    const c = this.chat;
    if (!c || !c.shell || c.shell.status !== 'running') return;
    this.clearTimers(c);
    c.shell.status = 'done';
    c.shell.code = 130;
    c.shell.out += '^C\n';
    c.working = false;
    this.emit();
  }

  sendShellOutput() {
    const c = this.chat;
    if (!c || !c.shell || c.shell.status !== 'done') return;
    const out = c.shell.out;
    const code = c.shell.code;
    c.shell = null;
    this.pushUser(c, '=== shell output ===\n' + out + '[exit ' + code + ']', { ctxKind: 'result', ctxText: FOLLOW.shell_ok });
    this.emit();
  }

  dismissShell() {
    const c = this.chat;
    if (!c || !c.shell || c.shell.status !== 'done') return;
    c.shell = null;
    this.emit();
  }

  // ---------- web search ----------
  runSearch(chat, prompt) {
    if (!this.geminiKey) {
      chat.statusLine = 'no Gemini API key set';
      this.emit();
      return;
    }
    chat.searching = true;
    chat.working = true;
    this.emit();
    chat.timers.push(setTimeout(() => {
      chat.searching = false;
      chat.working = false;
      this.pushUser(chat, '=== web search ===\n' + FOLLOW.search +
        '\n\n[grounded on: docs.rs/egui, github.com/emilk/egui/releases]',
        { label: 'web search', ctxKind: 'result', ctxText: FOLLOW.search });
    }, 1600));
  }

  // ---------- stop, regenerate, continue ----------
  stopTurn() {
    const c = this.chat;
    if (!c) return;
    this.clearTimers(c);
    c.searching = false;
    if (c.shell && c.shell.status === 'running') {
      c.shell.status = 'done';
      c.shell.code = 130;
      c.shell.out += '^C\n';
    }
    const t = c.turns[c.turns.length - 1];
    if (t && !t.reply.done && t.reply.text) t.reply.interrupted = true;
    c.working = false;
    if (c.thinking) c.thinking.phase = 'stopped';
    this.requestFocus();
    this.emit();
  }

  regenerate() {
    const c = this.chat;
    if (!c || c.working) return;
    const t = c.turns[c.turns.length - 1];
    if (!t) return;
    t.reply.text = '';
    t.reply.interrupted = false;
    t.reply.done = false;
    t.reply.autoRead = false;
    const plan = this.respond(c, { kind: 'message', text: '' });
    this.runTurn(c, t, plan);
    this.emit();
  }

  continueChain() {
    const c = this.chat;
    if (!c || c.working) return;
    c.readStreak = 0;
    c.zapErrors = 0;
    c.formatErrors = 0;
    c.statusLine = null;
    this.pushUser(c, 'continue', { ctxKind: 'message' });
  }

  rephrase() {
    const c = this.chat;
    if (!c || c.working) return;
    this.pushUser(c, 'rephrase', { ctxKind: 'message' });
  }

  // ---------- history, chips, windows ----------
  openHistory(i) {
    const c = this.chat;
    if (!c) return;
    if (i === c.turns.length - 1) { c.historyIndex = null; }
    else c.historyIndex = i;
    this.emit();
  }

  closeHistory() {
    const c = this.chat;
    if (!c) return;
    c.historyIndex = null;
    this.requestFocus();
    this.emit();
  }

  showChip(chip) { this.chipPreview = chip; this.emit(); }
  hideChip() { this.chipPreview = null; this.emit(); }
  openSettings() { this.settingsOpen = true; this.emit(); }
  closeSettings() { this.settingsOpen = false; this.emit(); }
  setFontSize(n) { this.fontSize = n; this.emit(); }
  setGeminiKey(k) { this.geminiKey = k; this.emit(); }

  // ---------- seed ----------
  seed() {
    const c = makeChat('chatbox floor');
    c.saved = true;
    c.script = 2;
    c.turns.push({
      id: nid('turn'),
      user: { text: 'why does the bottom panel collapse to nothing sometimes', chips: [], auto: false, label: null },
      reply: { text: 'A bottom panel reuses the height it had on the previous frame. If whatever is inside it can shrink to nothing, the panel follows it down and the reply area above never gets its space back. The floor is what stops that.', interrupted: false, done: true, autoRead: false }
    });
    c.turns.push({
      id: nid('turn'),
      user: { text: '=== read result, no approval needed ===\nrules: 1 match', chips: [], auto: true, label: 'auto-run read' },
      reply: { text: 'Found it: the floor is a constant next to the chatbox and nothing else refers to it.', interrupted: false, done: true, autoRead: true }
    });
    c.turns.push({
      id: nid('turn'),
      user: { text: 'ok bump it a little', chips: [], auto: false, label: null },
      reply: { text: 'Raising the chatbox floor to 260.', interrupted: false, done: true, autoRead: false }
    });
    this.chats.push(c);
    this.tabs.push(c.id);
    this.activeTab = c.id;
    this.emit();
  }
}

window.Harness = {
  createApp: function () { return new App(); }
};
})();
