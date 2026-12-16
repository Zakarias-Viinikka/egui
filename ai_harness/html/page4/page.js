(function () {
'use strict';

const app = window.Harness.createApp();
app.seed();

const root = document.getElementById('root');
root.addEventListener('click', onClick);
root.addEventListener('input', onInput);
root.addEventListener('keydown', onKeyDown);
app.on(render);

const el = {};
let variant = 'A';

function esc(s) {
  return String(s == null ? '' : s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

const TITLES = { zap: 'Zap', shell: 'Shell', propose: 'Pre-approve', websearch: 'Web search' };
function chatById(id) { return app.chats.find((c) => c.id === id); }

/* ---------------- mock pasted files ---------------- */
const CHIPS = {};
function mockChip(id, name, text) {
  const visible = text.replace(/\s+$/, '');
  const c = { id: id, name: name, chars: visible.length, text: visible };
  CHIPS[id] = c;
  return c;
}
function pname(c) { return c.name || ('pasted ' + c.chars + ' chars'); }

(function attachMockPastes() {
  const c = app.chat;
  if (!c) return;
  const floor = mockChip('m1', 'bottom_panel.rs',
    'pub fn show(ui: &mut Ui, state: &mut State) {\n    let h = state.last_height;\n    ui.allocate_ui(vec2(ui.available_width(), h), |ui| {\n        // min height floor lives in chatbox.rs\n    });\n}');
  const notes = mockChip('m2', 'notes.md',
    '# bottom panel\n- reuses height from the previous frame\n- floor = chatbox default height\n- reply area above never gets its space back\n');
  const read = mockChip('m3', 'turn.rs',
    'controller/turn.rs:118  let cap = 35;\ncontroller/turn.rs:204  if reads_in_a_row > cap {\ncontroller/turn.rs:311  reads_in_a_row = 0;\n');

  c.turns[0].user.chips = [floor, notes];
  c.turns[1].user.chips = [read];
  c.turns[2].user.chips = [floor];

  c.draftChips = [
    mockChip('d1', 'style.css', floor.text + '\n---\n.dock { min-height: 90px; }'),
    mockChip('d2', 'turn_flow.md', notes.text + '\nmore text here to make the count look real\n')
  ];
  c.draft = 'can you tighten the spacing around the card head?';
})();

/* ---------------- render ---------------- */
function render() {
  const chat = app.chat;
  root.style.setProperty('--ui-font', app.fontSize + 'px');
  root.innerHTML = '<div class="frame">' + renderSide(chat) + renderCenter(chat) + renderRail(chat) + '</div>' + renderOverlays(chat);

  el.composer = document.getElementById('composer');
  el.denyInput = document.getElementById('deny-reason');
  el.heldInput = document.getElementById('held-reason');
  el.stage = document.querySelector('.stage');

  if (el.composer) { el.composer.value = chat ? chat.draft : ''; grow(el.composer); }
  if (el.composer && el.focused !== app.focusRequest) {
    el.focused = app.focusRequest;
    el.composer.focus();
    el.composer.setSelectionRange(el.composer.value.length, el.composer.value.length);
  }
  if (el.denyInput) el.denyInput.focus();
  if (el.heldInput) el.heldInput.focus();
  if (el.stage) el.stage.scrollTop = el.stage.scrollHeight;
}

function grow(ta) { ta.style.height = 'auto'; ta.style.height = Math.min(450, ta.scrollHeight) + 'px'; }

function pasteCard(c, removable) {
  return '<span class="paste" data-chip="' + esc(c.id) + '">' +
    '<span class="ic">▤</span>' +
    '<span class="meta"><span class="fn">' + esc(pname(c)) + '</span>' +
    '<span class="sz">' + c.chars + ' chars</span></span>' +
    (removable ? '<span class="x" data-rmchip="' + esc(c.id) + '">×</span>' : '') +
  '</span>';
}
function pastesRow(chips) {
  if (!chips || !chips.length) return '';
  return '<div class="pastes">' + chips.map((c) => pasteCard(c, false)).join('') + '</div>';
}

/* ---------------- sidebar ---------------- */
function renderSide(chat) {
  const rows = app.sidebarChats().map((c) => {
    const cls = (chat && c.id === chat.id ? ' sel' : '') + (c.saved ? '' : ' unsaved');
    const tail = c.working
      ? '<span class="live">running</span>'
      : '<span class="more" data-menuchat="' + c.id + '">…</span>';
    return '<div class="chat-row' + cls + '" data-chat="' + c.id + '">' +
      '<span class="nm">' + esc(c.name) + '</span>' + tail + '</div>';
  }).join('');

  return '<aside class="side">' +
    '<div class="side-title">chats<span class="sp"></span>' +
      '<button class="link" data-act="newchat">+ new</button>' +
      '<button class="link" data-act="settings">[s]</button>' +
    '</div>' +
    '<div class="chat-list">' + (rows || '<div class="chat-row" style="cursor:default">none saved</div>') + '</div>' +
    '<div class="side-foot">page4 · composer variants</div>' +
  '</aside>';
}

/* ---------------- center ---------------- */
function renderCenter(chat) {
  const tabs = app.tabs.map((id) => {
    const c = chatById(id);
    if (!c) return '';
    const cls = (chat && c.id === chat.id ? ' sel' : '') + (c.working ? ' working' : ' waiting');
    return '<div class="tab' + cls + '" data-tab="' + c.id + '">' +
      '<span class="nm">' + esc(c.name) + '</span>' +
      '<span class="x' + (c.working ? ' off' : '') + '" data-closetab="' + c.id + '">×</span></div>';
  }).join('');

  const bar = '<div class="bar">' + tabs + '<div class="tab-add" data-act="newchat">+</div></div>';

  if (!chat) {
    return '<section class="center">' + bar +
      '<div class="stage"><div class="meta">no chat</div>' +
      '<div class="said empty">No chat open. New chat (Ctrl+N).</div></div></section>';
  }

  if (chat.historyIndex != null) {
    return '<section class="center">' + bar + renderHistory(chat) + '</section>';
  }

  const last = chat.turns[chat.turns.length - 1];
  const vars =
    '<span class="vars"><span class="vl">composer</span>' +
    ['A', 'B', 'C'].map((v) => '<button class="link' + (variant === v ? ' on' : '') + '" data-variant="' + v + '">' + v + '</button>').join('') +
    '</span>';
  const tool =
    '<div class="toolbar">' +
      '<button class="link" data-act="copy">copy</button>' +
      '<button class="link" data-act="regen"' + (chat.working || !last ? ' disabled' : '') + '>regenerate</button>' +
      '<span class="sp"></span>' + vars +
      '<span class="ctx">context: ' + chat.turns.length + ' turns</span>' +
    '</div>';

  let stage = '';
  if (last) {
    const cls = 'wrote' + (last.user.auto ? ' auto' : '');
    const label = last.user.auto ? 'app · ' + (last.user.label || 'auto-run read') : 'you';
    stage += '<div class="meta">' + esc(label) + '</div>' +
      pastesRow(last.user.chips) +
      '<div class="' + cls + '">' + esc(last.user.text) + '</div>';
  }

  if (chat.thinking) {
    const t = chat.thinking;
    stage += t.phase === 'thinking'
      ? '<div class="think" data-act="thinkingwin"><span class="dot"></span><span class="lbl">thinking</span>' +
        '<span class="snip">' + esc(t.current) + '</span></div>'
      : '<div class="think" data-act="thinkingwin"><span class="lbl">stopped thinking</span></div>';
  }

  stage += '<div class="meta">assistant</div>';
  const replyText = last ? last.reply.text : '';
  stage += '<div class="said' + (replyText ? '' : ' empty') + '">' +
    (replyText || (chat.working ? 'streaming…' : 'no reply')) + '</div>';

  return '<section class="center">' + bar + tool +
    '<div class="stage">' + stage + '</div>' + renderDock(chat) + '</section>';
}

function renderDock(chat) {
  const parts = [];
  if (chat.statusLine) parts.push('<div class="status">' + esc(chat.statusLine) + '</div>');

  if (chat.searching) {
    parts.push('<div class="card websearch"><div class="card-head"><span class="dot"></span>searching the web</div></div>');
  }

  if (chat.heldReport) {
    parts.push('<div class="card held"><div class="card-head" style="color:var(--amber)">held report</div>' +
      '<pre>' + esc(chat.heldReport.report) + '</pre>' +
      '<div class="ask"><span>reason (optional)</span>' +
      '<input type="text" id="held-reason" value="' + esc(chat.heldReport.reason) + '">' +
      '<button class="go" data-act="heldsend">send</button>' +
      '<button class="no" data-act="helddismiss">dismiss</button></div></div>');
  }

  if (chat.shell) {
    const s = chat.shell;
    if (s.status === 'running') {
      parts.push('<div class="card shell"><div class="card-head"><span class="dot"></span>shell running<span class="sp"></span>esc to interrupt</div>' +
        '<div class="shell-out">' + esc(s.out) + '</div></div>');
    } else {
      parts.push('<div class="card shell"><div class="card-head">exit ' + s.code + '</div>' +
        '<div class="shell-out">' + esc(s.out) + '</div>' +
        '<div class="card-foot"><button class="no" data-act="shelldismiss">dismiss</button>' +
        '<button class="go" data-act="shelldeliver">send to model</button></div></div>');
    }
  }

  if (chat.pending) parts.push(renderPending(chat.pending));

  if (chat.note) {
    parts.push('<div class="note"><div class="cap">will be sent with the next result</div>' + esc(chat.note.text) +
      pastesRow(chat.note.chips) +
      '<div style="text-align:right"><button class="link" data-act="unhold">[x]</button></div></div>');
  }

  if (chat.working) parts.push('<div style="display:flex"><button class="stop" data-act="stop">stop</button></div>');

  parts.push(renderComposer(chat));

  return '<div class="dock">' + parts.join('') + '</div>';
}

function renderComposer(chat) {
  const chips = chat.draftChips || [];
  const cards = chips.map((c) => pasteCard(c, true)).join('');
  const ta = '<textarea id="composer" rows="1" placeholder="type a message — enter sends, shift+enter breaks the line"></textarea>';
  const hint = 'enter send · busy = hold · ctrl+space continue · esc deny · ctrl+s stop';
  const send = '<button class="send" data-act="sendnow">send ⏎</button>';

  if (variant === 'A') {
    return '<div class="composer v-prompt">' +
      (cards ? '<div class="attachments">' + cards + '</div>' : '') +
      '<div class="inputrow"><span class="pm">›</span>' + ta + '</div>' +
      '<div class="foot"><span class="hint">' + hint + '</span>' + send + '</div>' +
    '</div>';
  }
  if (variant === 'B') {
    return '<div class="composer v-field">' +
      (cards ? '<div class="attachments">' + cards + '</div>' : '') +
      '<div class="inputrow">' + ta + send + '</div>' +
      '<div class="foot"><span class="hint">enter send · shift+enter newline · paste 1000+ chars becomes a file</span></div>' +
    '</div>';
  }
  return '<div class="composer v-split">' +
    (cards ? '<div class="attachments">' + cards + '</div>' : '') +
    '<div class="splitrow">' + ta + send + '</div>' +
    '<div class="foot"><span class="hint">' + hint + '</span></div>' +
  '</div>';
}

function renderPending(p) {
  const actions = p.denyOpen
    ? '<div class="ask"><span>reason (optional)</span>' +
      '<input type="text" id="deny-reason" value="' + esc(p.denyReason) + '">' +
      '<button class="no" data-act="canceldeny">esc</button>' +
      '<button class="go" data-act="senddeny">send</button></div>'
    : '<div class="card-foot"><button class="no" data-act="deny">deny</button>' +
      '<button class="go" data-act="approve">approve</button></div>';

  return '<div class="card ' + p.type + '">' +
    '<div class="card-head">' + (p.type === 'shell' ? '▸ ' : '') + esc(TITLES[p.type] || p.type) + '</div>' +
    '<div class="card-body">' + esc(p.body) + '</div>' + actions + '</div>';
}

/* ---------------- right rail ---------------- */
function renderRail(chat) {
  if (!chat) return '<aside class="rail"><div class="rail-head">turns</div></aside>';
  const rows = chat.turns.map((t, i) => {
    const cls = (chat.historyIndex === i ? ' sel' : '') + ((t.reply.autoRead || t.user.auto) ? ' auto' : '');
    const mark = t.reply.interrupted ? '<span class="xmark">×</span>' : '';
    const tag = t.reply.autoRead ? ' read' : (t.user.auto ? ' auto' : '');
    return '<div class="rail-row' + cls + '" data-turn="' + i + '">' +
      '<span class="n">' + String(i + 1).padStart(2, '0') + '</span>' + mark + esc(tag) + '</div>';
  }).join('');
  return '<aside class="rail"><div class="rail-head">turns</div>' + (rows || '<div class="rail-row" style="cursor:default">none</div>') + '</aside>';
}

/* ---------------- history ---------------- */
function renderHistory(chat) {
  const t = chat.turns[chat.historyIndex];
  if (!t) return '';
  const heading = t.reply.autoRead ? 'assistant · auto-run read · no approval' : 'turn ' + (chat.historyIndex + 1);
  let user;
  if (t.user.auto) {
    user = '<div class="folded" data-act="folduser">app · auto-sent (' + esc(t.user.label || 'auto-run read') + ') — click to show</div>' +
      (chat.foldedUser ? pastesRow(t.user.chips) + '<div class="u">' + esc(t.user.text) + '</div>' : '');
  } else {
    user = pastesRow(t.user.chips) + '<div class="u">' + esc(t.user.text) + '</div>';
  }
  return '<div class="hist">' +
    '<div class="hist-top"><button data-act="goback">go back</button><span class="sp"></span>' +
    '<span>context: ' + chat.turns.length + ' turns</span></div>' +
    '<h3>' + esc(heading) + '</h3>' + user + '<div class="r">' + esc(t.reply.text) + '</div></div>';
}

/* ---------------- overlays ---------------- */
function renderOverlays(chat) {
  let out = '';
  if (app.settingsOpen) {
    out += '<div class="veil" data-act="closesettings"><div class="modal"><header>settings</header>' +
      '<div class="bd">font size: ' + app.fontSize + ' px\ntavily key: ' + (app.tavilyKey ? 'set' : 'not set') + '</div>' +
      '<div class="fld"><span>font</span><button data-act="fontdown">−</button><button data-act="fontup">+</button>' +
      '<span>key</span><input type="text" id="tavkey" value="' + esc(app.tavilyKey) + '"></div>' +
      '<footer><button data-act="closesettings">close</button></footer></div></div>';
  }
  if (app.chipPreview) {
    const p = app.chipPreview;
    out += '<div class="veil" data-act="hidechip"><div class="modal"><header>' + esc(pname(p)) + ' · ' + p.chars + ' chars</header>' +
      '<div class="bd">' + esc(p.text) + '</div>' +
      '<footer><button data-act="hidechip">close</button></footer></div></div>';
  }
  if (chat && chat.thinking && chat.thinking.showFull) {
    out += '<div class="veil" data-act="hidethinking"><div class="modal"><header>reasoning snapshot</header>' +
      '<div class="bd">' + esc(chat.thinking.full) + '</div>' +
      '<footer><button data-act="hidethinking">close</button></footer></div></div>';
  }
  if (app.popupNote) out += '<div class="toast">' + esc(app.popupNote) + '</div>';
  return out;
}

/* ---------------- events ---------------- */
function findChip(id) {
  if (CHIPS[id]) return CHIPS[id];
  const chat = app.chat;
  if (!chat) return null;
  for (const c of chat.draftChips) if (c.id === id) return c;
  for (const t of chat.turns) for (const c of (t.user.chips || [])) if (c.id === id) return c;
  return null;
}

function onClick(e) {
  const t = e.target;
  const chat = app.chat;

  const vr = t.closest('[data-variant]');
  if (vr) { variant = vr.getAttribute('data-variant'); app.emit(); return; }
  const rm = t.closest('[data-rmchip]');
  if (rm) { e.stopPropagation(); app.removeDraftChip(rm.getAttribute('data-rmchip')); return; }
  const chip = t.closest('[data-chip]');
  if (chip) {
    const c = findChip(chip.getAttribute('data-chip'));
    if (c) app.showChip(c);
    return;
  }
  const close = t.closest('[data-closetab]');
  if (close) { e.stopPropagation(); app.closeTab(close.getAttribute('data-closetab')); return; }
  const tab = t.closest('[data-tab]');
  if (tab) { app.activateTab(tab.getAttribute('data-tab')); return; }

  const menu = t.closest('[data-menuchat]');
  if (menu) {
    e.stopPropagation();
    const id = menu.getAttribute('data-menuchat');
    const c = chatById(id);
    if (!c) return;
    const name = window.prompt('Rename chat (empty deletes)', c.name);
    if (name === null) return;
    if (!name.trim()) app.deleteChat(id); else app.renameChat(id, name);
    return;
  }
  const row = t.closest('[data-chat]');
  if (row) { app.selectChat(row.getAttribute('data-chat')); return; }
  const turn = t.closest('[data-turn]');
  if (turn) { app.openHistory(Number(turn.getAttribute('data-turn'))); return; }

  const act = t.getAttribute('data-act');
  if (act) handleAct(act);
}

function handleAct(act) {
  const chat = app.chat;
  switch (act) {
    case 'newchat': app.newChat(); break;
    case 'settings': app.openSettings(); break;
    case 'closesettings': app.closeSettings(); break;
    case 'fontup': app.setFontSize(Math.min(22, app.fontSize + 1)); break;
    case 'fontdown': app.setFontSize(Math.max(11, app.fontSize - 1)); break;
    case 'hidechip': app.hideChip(); break;
    case 'sendnow': app.sendFromComposer(); break;
    case 'copy':
      if (chat && chat.turns.length && navigator.clipboard) navigator.clipboard.writeText(chat.turns[chat.turns.length - 1].reply.text);
      flash('reply copied');
      break;
    case 'regen': app.regenerate(); break;
    case 'approve': app.approve(); break;
    case 'deny': app.openDeny(); break;
    case 'canceldeny': app.cancelDeny(); break;
    case 'senddeny': app.sendDeny(); break;
    case 'heldsend': app.sendHeldReport(); break;
    case 'helddismiss': app.dismissHeldReport(); break;
    case 'shelldeliver': app.sendShellOutput(); break;
    case 'shelldismiss': app.dismissShell(); break;
    case 'stop': app.stopTurn(); break;
    case 'unhold': app.unholdNote(); break;
    case 'goback': app.closeHistory(); break;
    case 'folduser': if (chat) { chat.foldedUser = !chat.foldedUser; app.emit(); } break;
    case 'thinkingwin': if (chat && chat.thinking) { chat.thinking.showFull = true; app.emit(); } break;
    case 'hidethinking': if (chat && chat.thinking) { chat.thinking.showFull = false; app.emit(); } break;
  }
}

function onInput(e) {
  const t = e.target;
  if (t.id === 'composer') { if (app.chat) app.chat.draft = t.value; grow(t); return; }
  if (t.id === 'deny-reason') { app.setDenyReason(t.value); return; }
  if (t.id === 'held-reason') { app.setHeldReason(t.value); return; }
  if (t.id === 'tavkey') { app.setTavilyKey(t.value); return; }
}

function onKeyDown(e) {
  const t = e.target;
  const chat = app.chat;

  if (t.id === 'composer' && e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); app.sendFromComposer(); return; }
  if (t.id === 'deny-reason') {
    if (e.key === 'Enter') { e.preventDefault(); app.sendDeny(); return; }
    if (e.key === 'Escape') { e.preventDefault(); app.cancelDeny(); return; }
  }
  if (t.id === 'held-reason') {
    if (e.key === 'Enter') { e.preventDefault(); app.sendHeldReport(); return; }
    if (e.key === 'Escape') { e.preventDefault(); app.dismissHeldReport(); return; }
  }
  if (e.key === 'Escape' && chat) {
    if (chat.pending && !chat.pending.denyOpen) { e.preventDefault(); app.openDeny(); return; }
    if (chat.shell && chat.shell.status === 'running') { e.preventDefault(); app.interruptShell(); return; }
    if (chat.shell && chat.shell.status === 'done') { e.preventDefault(); app.dismissShell(); return; }
    if (chat.heldReport) { e.preventDefault(); app.dismissHeldReport(); return; }
  }
  if (e.key === ' ') {
    if (e.ctrlKey && e.shiftKey && chat) { e.preventDefault(); app.approve(); return; }
    if (e.ctrlKey && chat) {
      e.preventDefault();
      if (chat.heldReport) app.sendHeldReport();
      else if (chat.pending) app.approve();
      else if (chat.shell && chat.shell.status === 'done') app.sendShellOutput();
      else app.continueChain();
      return;
    }
  }
  if (e.ctrlKey && e.key.toLowerCase() === 's') { e.preventDefault(); app.stopTurn(); return; }
  if (e.ctrlKey && e.key.toLowerCase() === 'f') {
    e.preventDefault();
    if (app.chat) app.chat.historyIndex = null;
    app.requestFocus(); app.emit(); return;
  }
  if (e.ctrlKey && e.key.toLowerCase() === 'w') { e.preventDefault(); app.rephrase(); return; }
  if (e.ctrlKey && e.key.toLowerCase() === 'n') { e.preventDefault(); app.newChat(); return; }
  if (e.ctrlKey && /^[1-5]$/.test(e.key)) {
    e.preventDefault();
    const id = app.tabs[Number(e.key) - 1];
    if (id) app.activateTab(id);
    return;
  }
}

let ft = null;
function flash(msg) {
  const b = document.createElement('div');
  b.className = 'toast';
  b.textContent = msg;
  document.body.appendChild(b);
  if (ft) clearTimeout(ft);
  ft = setTimeout(() => b.remove(), 1200);
}

window.addEventListener('paste', (e) => {
  if (!app.chat || e.target.id !== 'composer') return;
  const text = e.clipboardData.getData('text');
  if (e.target.value.length > 0 || e.target.selectionStart !== e.target.selectionEnd) return;
  if (text.replace(/\s+$/, '').length >= 1000) { e.preventDefault(); app.addPastedChip(text); }
});

render();
})();
