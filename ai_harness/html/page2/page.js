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

function esc(s) {
  return String(s == null ? '' : s)
    .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

const TITLES = { zap: 'Zap', shell: 'Shell', propose: 'Pre-approve', websearch: 'Web search' };

function chatById(id) { return app.chats.find((c) => c.id === id); }

function render() {
  const chat = app.chat;
  root.style.setProperty('--ui-font', app.fontSize + 'px');

  root.innerHTML = '<div class="app">' + renderSide(chat) + renderMain(chat) + '</div>' + renderWindows(chat);

  el.composer = document.getElementById('composer');
  el.denyInput = document.getElementById('deny-reason');
  el.heldInput = document.getElementById('held-reason');
  el.content = document.querySelector('.content');

  if (el.composer) {
    el.composer.value = chat ? chat.draft : '';
    autoGrow(el.composer);
  }
  if (el.composer && el.focused !== app.focusRequest) {
    el.focused = app.focusRequest;
    el.composer.focus();
    el.composer.setSelectionRange(el.composer.value.length, el.composer.value.length);
  }
  if (el.denyInput) el.denyInput.focus();
  if (el.heldInput) el.heldInput.focus();
  if (el.content) el.content.scrollTop = el.content.scrollHeight;
}

function autoGrow(ta) {
  ta.style.height = 'auto';
  ta.style.height = Math.min(450, ta.scrollHeight) + 'px';
}

/* ---------- sidebar ---------- */
function renderSide(chat) {
  const rows = app.sidebarChats().map((c) => {
    const sel = chat && c.id === chat.id ? ' sel' : '';
    const unsaved = c.saved ? '' : ' unsaved';
    return '<div class="chat-row' + sel + unsaved + '" data-chat="' + c.id + '">' +
      '<span class="nm">' + esc(c.name) + '</span>' +
      (c.working ? '<span class="working">•</span>' : '<span class="more" data-menuchat="' + c.id + '">…</span>') +
    '</div>';
  }).join('');

  return '<aside class="side">' +
    '<div class="side-head">' +
      '<span class="brand">harness<small>mock</small></span>' +
      '<div class="right">' +
        '<button class="ghost tiny" data-act="settings">⚙</button>' +
      '</div>' +
    '</div>' +
    '<div class="chat-list">' +
      (rows || '<div class="chat-row unsaved" style="cursor:default;color:var(--faint)">no saved chats</div>') +
    '</div>' +
    '<div class="side-foot">page2 · warm paper</div>' +
  '</aside>';
}

/* ---------- main ---------- */
function renderMain(chat) {
  const tabs = app.tabs.map((id) => {
    const c = chatById(id);
    if (!c) return '';
    const sel = chat && c.id === chat.id ? ' sel' : '';
    const state = c.working ? ' working' : ' waiting';
    return '<div class="tab' + sel + state + '" data-tab="' + c.id + '">' +
      '<span class="nm">' + esc(c.name) + '</span>' +
      '<span class="x' + (c.working ? ' off' : '') + '" data-closetab="' + c.id + '">×</span>' +
    '</div>';
  }).join('');

  const topbar = '<div class="topbar">' +
    '<div class="tabs">' + tabs + '<span class="tab-add" data-act="newchat">+</span></div>' +
    '<span class="spacer"></span>' +
    '<button class="ghost tiny" data-act="copy">Copy reply</button>' +
    '<button class="ghost tiny" data-act="regen"' + (chat && (chat.working || !chat.turns.length) ? ' disabled' : '') + '>Regenerate</button>' +
    '<span class="ctx">' + (chat ? 'context: ' + chat.turns.length + ' turns' : '') + '</span>' +
    '<button class="primary tiny" data-act="newchat">New chat</button>' +
  '</div>';

  if (!chat) {
    return '<section class="main">' + topbar +
      '<div class="content"><div class="inner"><span class="reply-empty">No chat open. New chat.</span></div></div>' +
    '</section>';
  }

  const strip = renderStrip(chat);

  if (chat.historyIndex != null) {
    return '<section class="main">' + topbar + strip + renderHistory(chat) + '</section>';
  }

  const last = chat.turns[chat.turns.length - 1];

  let body = '';
  if (last) {
    if (last.user.auto) {
      body += '<div class="msg-user auto">' +
        '<div><div class="flag">auto-sent by the app: ' + esc(last.user.label || 'auto-run read') + '</div>' +
        '<div class="bubble">' + esc(last.user.text) + '</div></div></div>';
    } else {
      body += '<div class="msg-user"><div>' +
        (last.user.chips.length ? '<div class="chips">' + last.user.chips.map((c) =>
          '<span class="chip">pasted ' + c.chars + ' chars</span>').join('') + '</div>' : '') +
        '<div class="bubble">' + esc(last.user.text) + '</div></div></div>';
    }
  }

  if (chat.thinking) {
    const t = chat.thinking;
    if (t.phase === 'thinking') {
      body += '<div class="thinking" data-act="thinkingwin"><span class="spinner"></span>' +
        '<span class="lbl">Thinking</span><span class="snip">' + esc(t.current) + '</span></div>';
    } else {
      body += '<div class="thinking" data-act="thinkingwin"><span class="lbl">Stopped Thinking</span></div>';
    }
  }

  const replyText = last ? last.reply.text : '';
  body += '<div class="reply">' + (replyText ? esc(replyText) :
    '<span class="reply-empty">' + (chat.working ? 'waiting…' : 'no reply yet') + '</span>') + '</div>';

  return '<section class="main">' + topbar + strip +
    '<div class="content"><div class="inner">' + body + '</div></div>' +
    renderComposer(chat) +
  '</section>';
}

function renderStrip(chat) {
  const pills = chat.turns.map((t, i) => {
    const sel = chat.historyIndex === i ? ' sel' : '';
    const auto = t.reply.autoRead || t.user.auto ? ' auto' : '';
    const inter = t.reply.interrupted ? '<span class="xmark">×</span>' : '';
    return '<span class="pill' + sel + auto + '" data-turn="' + i + '">' + (i + 1) + inter + '</span>';
  }).join('');
  return '<div class="strip"><span class="lbl">turns</span>' + (pills || '<span class="lbl">none</span>') + '</div>';
}

/* ---------- composer area ---------- */
function renderComposer(chat) {
  const parts = [];

  if (chat.statusLine) parts.push('<div class="status-line">' + esc(chat.statusLine) + '</div>');

  if (chat.searching) {
    parts.push('<div class="shell-panel"><div class="shell-head"><span class="spinner"></span> searching the web...</div></div>');
  }

  if (chat.heldReport) {
    parts.push('<div class="held-report"><pre>' + esc(chat.heldReport.report) + '</pre>' +
      '<div class="deny-row" style="padding:0"><span>Reason (optional):</span>' +
      '<input type="text" id="held-reason" value="' + esc(chat.heldReport.reason) + '">' +
      '<button data-act="heldsend">Send</button>' +
      '<button class="ghost" data-act="helddismiss">Dismiss</button></div></div>');
  }

  if (chat.shell) {
    const s = chat.shell;
    if (s.status === 'running') {
      parts.push('<div class="shell-panel"><div class="shell-head"><span class="spinner"></span> shell running' +
        '<span class="right">Esc to interrupt</span></div><div class="shell-out">' + esc(s.out) + '</div></div>');
    } else {
      parts.push('<div class="shell-panel"><div class="shell-head">exit code ' + s.code + '</div>' +
        '<div class="shell-out">' + esc(s.out) + '</div>' +
        '<div class="shell-actions"><button class="ghost" data-act="shelldismiss">Dismiss</button>' +
        '<button class="primary" data-act="shelldeliver">Send to model</button></div></div>');
    }
  }

  if (chat.pending) parts.push(renderPending(chat.pending));

  if (chat.note) {
    parts.push('<div class="note-box"><div class="note-cap">will be sent with the next result</div>' + esc(chat.note.text) +
      chat.note.chips.map((c) => '<div class="note-cap">pasted ' + c.chars + ' chars</div>').join('') +
      '<div style="text-align:right;margin-top:4px"><button class="ghost tiny" data-act="unhold">x</button></div></div>');
  }

  if (chat.working) parts.push('<div class="actions"><button class="danger tiny" data-act="stop">Stop</button><span class="spacer"></span></div>');

  const chips = chat.draftChips.map((c) =>
    '<span class="chip" data-chip="' + c.id + '">pasted ' + c.chars + ' chars<span class="x" data-rmchip="' + c.id + '">×</span></span>').join('');

  parts.push('<div class="inputcard">' +
    (chips ? '<div class="chips" style="justify-content:flex-start">' + chips + '</div>' : '') +
    '<textarea id="composer" rows="1" placeholder="Message — Enter to send, Shift+Enter for a new line"></textarea>' +
    '<div class="hint">while busy, Enter holds the text · Ctrl+Space continue · Esc denies · Ctrl+S stop</div>' +
  '</div>');

  return '<div class="composer-wrap"><div class="bottom-stack">' + parts.join('') + '</div></div>';
}

function renderPending(p) {
  const actions = p.denyOpen
    ? '<div class="deny-row"><span>Reason (optional):</span>' +
      '<input type="text" id="deny-reason" value="' + esc(p.denyReason) + '">' +
      '<button class="ghost" data-act="canceldeny">Esc</button>' +
      '<button data-act="senddeny">Send</button></div>'
    : '<div class="block-actions"><button data-act="deny">Deny</button>' +
      '<button class="primary" data-act="approve">Approve</button></div>';

  return '<div class="block ' + p.type + '">' +
    '<div class="block-head">' + (p.type === 'shell' ? '▸ ' : '') + esc(TITLES[p.type] || p.type) + '</div>' +
    '<div class="block-body">' + esc(p.body) + '</div>' + actions +
  '</div>';
}

/* ---------- history ---------- */
function renderHistory(chat) {
  const t = chat.turns[chat.historyIndex];
  if (!t) return '';
  const heading = t.reply.autoRead ? 'Assistant (auto-run read, no approval)' : 'Turn ' + (chat.historyIndex + 1);
  let user;
  if (t.user.auto) {
    user = '<div class="folded" data-act="folduser">App, auto-sent (' + esc(t.user.label || 'auto-run read') + ') — click to show</div>' +
      (chat.foldedUser ? '<div class="u">' + esc(t.user.text) + '</div>' : '');
  } else {
    user = '<div class="u">' + esc(t.user.text) + '</div>';
  }
  return '<div class="history">' +
    '<div class="actions" style="margin-bottom:14px"><button data-act="goback">Go back</button>' +
    '<span class="spacer"></span><span style="color:var(--faint)">context: ' + chat.turns.length + ' turns</span></div>' +
    '<h3>' + esc(heading) + '</h3>' + user + '<div class="r">' + esc(t.reply.text) + '</div>' +
  '</div>';
}

/* ---------- windows ---------- */
function renderWindows(chat) {
  let out = '';
  if (app.settingsOpen) {
    out += '<div class="overlay" data-act="closesettings"><div class="window"><header>Settings</header>' +
      '<div class="body">Font size: ' + app.fontSize + ' px\nTavily key: ' + (app.tavilyKey ? 'set' : 'not set') + '</div>' +
      '<div class="field"><span>Font size</span><button data-act="fontdown">−</button><button data-act="fontup">+</button>' +
      '<span>Key</span><input type="text" id="tavkey" value="' + esc(app.tavilyKey) + '"></div>' +
      '<footer><button data-act="closesettings">Close</button></footer></div></div>';
  }
  if (app.chipPreview) {
    out += '<div class="overlay" data-act="hidechip"><div class="window"><header>pasted ' + app.chipPreview.chars + ' chars</header>' +
      '<div class="body">' + esc(app.chipPreview.text) + '</div>' +
      '<footer><button data-act="hidechip">Close</button></footer></div></div>';
  }
  if (chat && chat.thinking && chat.thinking.showFull) {
    out += '<div class="overlay" data-act="hidethinking"><div class="window"><header>Reasoning snapshot</header>' +
      '<div class="body">' + esc(chat.thinking.full) + '</div>' +
      '<footer><button data-act="hidethinking">Close</button></footer></div></div>';
  }
  if (app.popupNote) out += '<div class="toast">' + esc(app.popupNote) + '</div>';
  return out;
}

/* ---------- events ---------- */
function onClick(e) {
  const t = e.target;
  const chat = app.chat;

  const rmChip = t.closest('[data-rmchip]');
  if (rmChip) { e.stopPropagation(); app.removeDraftChip(rmChip.getAttribute('data-rmchip')); return; }
  const chipEl = t.closest('[data-chip]');
  if (chipEl) {
    const c = chat && chat.draftChips.find((x) => x.id === chipEl.getAttribute('data-chip'));
    if (c) app.showChip(c);
    return;
  }

  const closeTab = t.closest('[data-closetab]');
  if (closeTab) { e.stopPropagation(); app.closeTab(closeTab.getAttribute('data-closetab')); return; }
  const tabEl = t.closest('[data-tab]');
  if (tabEl) { app.activateTab(tabEl.getAttribute('data-tab')); return; }

  const menuChat = t.closest('[data-menuchat]');
  if (menuChat) {
    e.stopPropagation();
    const id = menuChat.getAttribute('data-menuchat');
    const c = chatById(id);
    if (!c) return;
    const name = window.prompt('Rename chat (empty deletes)', c.name);
    if (name === null) return;
    if (!name.trim()) app.deleteChat(id);
    else app.renameChat(id, name);
    return;
  }
  const chatEl = t.closest('[data-chat]');
  if (chatEl) { app.selectChat(chatEl.getAttribute('data-chat')); return; }

  const turnEl = t.closest('[data-turn]');
  if (turnEl) { app.openHistory(Number(turnEl.getAttribute('data-turn'))); return; }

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
  if (t.id === 'composer') {
    if (app.chat) app.chat.draft = t.value;
    autoGrow(t);
    return;
  }
  if (t.id === 'deny-reason') { app.setDenyReason(t.value); return; }
  if (t.id === 'held-reason') { app.setHeldReason(t.value); return; }
  if (t.id === 'tavkey') { app.setTavilyKey(t.value); return; }
}

function onKeyDown(e) {
  const t = e.target;
  const chat = app.chat;

  if (t.id === 'composer' && e.key === 'Enter' && !e.shiftKey) {
    e.preventDefault();
    app.sendFromComposer();
    return;
  }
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
    app.requestFocus();
    app.emit();
    return;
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

let flashTimer = null;
function flash(msg) {
  const box = document.createElement('div');
  box.className = 'toast';
  box.textContent = msg;
  document.body.appendChild(box);
  if (flashTimer) clearTimeout(flashTimer);
  flashTimer = setTimeout(() => box.remove(), 1200);
}

window.addEventListener('paste', (e) => {
  if (!app.chat || e.target.id !== 'composer') return;
  const text = e.clipboardData.getData('text');
  if (e.target.value.length > 0 || e.target.selectionStart !== e.target.selectionEnd) return;
  if (text.replace(/\s+$/, '').length >= 1000) {
    e.preventDefault();
    app.addPastedChip(text);
  }
});

render();
})();
