(function () {
'use strict';

const app = window.Harness.createApp();
app.seed();

const root = document.getElementById('root');
root.addEventListener('click', onClick);
root.addEventListener('input', onInput);
root.addEventListener('keydown', onKeyDown);
app.on(render);

let el = {};

function esc(s) {
  return String(s == null ? '' : s)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;');
}

const TITLES = { zap: 'Zap', shell: 'Shell', propose: 'Pre-approve', websearch: 'Web search' };

function blockTitle(type) {
  return TITLES[type] || type;
}

function chatById(id) {
  return app.chats.find((c) => c.id === id);
}

/* ---------------- render ---------------- */
function render() {
  const chat = app.chat;
  root.style.setProperty('--ui-font', app.fontSize + 'px');

  const sidebar = renderSidebar(chat);
  const center = renderCenter(chat);
  const turns = renderTurns(chat);

  root.innerHTML =
    '<div class="shell-layout">' +
      sidebar +
      center +
      turns +
    '</div>' +
    renderWindows(chat);

  el.composer = document.getElementById('composer');
  el.denyInput = document.getElementById('deny-reason');
  el.heldInput = document.getElementById('held-reason');
  el.turns = document.querySelector('.turns');
  el.reply = document.querySelector('.reply-scroll');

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
  if (el.turns) el.turns.scrollTop = el.turns.scrollHeight;
  if (el.reply) el.reply.scrollTop = el.reply.scrollHeight;
}

function autoGrow(ta) {
  ta.style.height = 'auto';
  ta.style.height = Math.min(450, ta.scrollHeight) + 'px';
}

function renderSidebar(chat) {
  const rows = app.sidebarChats().map((c) => {
    const sel = chat && c.id === chat.id ? ' sel' : '';
    const unsaved = c.saved ? '' : ' unsaved';
    return '<div class="chat-row' + sel + unsaved + '" data-chat="' + c.id + '">' +
      '<span class="nm">' + esc(c.name) + '</span>' +
      (c.working ? '<span class="dot">•</span>' : '') +
      '<span class="more" data-menuchat="' + c.id + '">…</span>' +
    '</div>';
  }).join('');

  return '<aside class="sidebar">' +
    '<div class="side-head">' +
      '<button class="btn primary" data-act="newchat">New chat +</button>' +
      '<div class="side-actions">' +
        (app.fake ? '<button class="btn ghost" data-act="fake">Fake</button>' : '') +
        '<button class="btn ghost" data-act="settings">⚙</button>' +
      '</div>' +
    '</div>' +
    '<div class="chat-list">' + (rows || '<div class="chat-row unsaved" style="cursor:default">no saved chats</div>') + '</div>' +
    '<div class="side-foot">harness · mock · page1</div>' +
  '</aside>';
}

function renderCenter(chat) {
  const tabs = app.tabs.map((id) => {
    const c = chatById(id);
    if (!c) return '';
    const sel = chat && c.id === chat.id ? ' sel' : '';
    const work = c.working ? ' working' : ' waiting';
    return '<div class="tab' + sel + work + '" data-tab="' + c.id + '">' +
      '<span class="nm">' + esc(c.name) + '</span>' +
      '<span class="x' + (c.working ? ' off' : '') + '" data-closetab="' + c.id + '">×</span>' +
    '</div>';
  }).join('');

  const tabbar = '<div class="tabs">' + tabs +
    '<div class="tab-add" data-act="newchat">+</div></div>';

  if (!chat) {
    return '<section class="center">' + tabbar +
      '<div class="reply-scroll"><span class="reply-empty">No chat open. New chat + or Ctrl+N.</span></div>' +
    '</section>';
  }

  if (chat.historyIndex != null) {
    return '<section class="center">' + tabbar + renderHistory(chat) + '</section>';
  }

  const last = chat.turns[chat.turns.length - 1];

  const top =
    '<div class="main-top">' +
      '<button class="btn ghost" data-act="copy">Copy reply</button>' +
      '<button class="btn ghost" data-act="regen"' + (chat.working || !last ? ' disabled' : '') + '>Regenerate</button>' +
      '<span class="spacer"></span>' +
      '<span class="ctx">context: ' + chat.turns.length + ' turns</span>' +
    '</div>';

  let thinking = '';
  if (chat.thinking) {
    const t = chat.thinking;
    if (t.phase === 'thinking') {
      thinking = '<div class="thinking" data-act="thinkingwin"><span class="spinner"></span>' +
        '<span class="lbl">Thinking</span><span class="snip">' + esc(t.current) + '</span></div>';
    } else {
      thinking = '<div class="thinking" data-act="thinkingwin"><span class="lbl">Stopped Thinking</span></div>';
    }
  }

  const autoFlag = last && last.user.auto
    ? '<div class="auto-flag">auto-sent by the app: ' + esc(last.user.label || 'auto-run read') + '</div>'
    : '';

  const replyText = last ? last.reply.text : '';
  const reply = '<div class="reply-scroll">' +
    (replyText ? esc(replyText) : '<span class="reply-empty">' + (chat.working ? 'waiting…' : 'no reply yet') + '</span>') +
    '</div>';

  return '<section class="center">' + tabbar + top + thinking + autoFlag + reply + renderBottom(chat) + '</section>';
}

function renderBottom(chat) {
  const parts = [];

  if (chat.statusLine) parts.push('<div class="status-line">' + esc(chat.statusLine) + '</div>');

  if (chat.searching) {
    parts.push('<div class="shell-panel"><div class="shell-head"><span class="spinner"></span> searching the web...</div></div>');
  }

  if (chat.heldReport) {
    parts.push('<div class="held-report">' +
      '<pre>' + esc(chat.heldReport.report) + '</pre>' +
      '<div class="deny-row" style="padding:0">' +
        '<span>Reason (optional):</span>' +
        '<input type="text" id="held-reason" value="' + esc(chat.heldReport.reason) + '">' +
        '<button class="btn" data-act="heldsend">Send</button>' +
        '<button class="btn ghost" data-act="helddismiss">Dismiss</button>' +
      '</div>' +
    '</div>');
  }

  if (chat.shell) {
    const s = chat.shell;
    if (s.status === 'running') {
      parts.push('<div class="shell-panel">' +
        '<div class="shell-head"><span class="spinner"></span> shell running' +
        '<span class="right">Esc to interrupt</span></div>' +
        '<div class="shell-out">' + esc(s.out) + '</div>' +
      '</div>');
    } else {
      parts.push('<div class="shell-panel">' +
        '<div class="shell-head">exit code ' + s.code + '</div>' +
        '<div class="shell-out">' + esc(s.out) + '</div>' +
        '<div class="shell-actions">' +
          '<button class="btn" data-act="shelldismiss">Dismiss</button>' +
          '<button class="btn primary" data-act="shelldeliver">Send to model</button>' +
        '</div>' +
      '</div>');
    }
  }

  if (chat.pending) parts.push(renderPending(chat.pending));

  if (chat.note) {
    parts.push('<div class="note-box">' +
      '<div class="note-cap">will be sent with the next result</div>' +
      esc(chat.note.text) +
      chat.note.chips.map((c) => '<div class="note-cap">pasted ' + c.chars + ' chars</div>').join('') +
      '<div style="text-align:right;margin-top:4px"><button class="btn ghost" data-act="unhold">x</button></div>' +
    '</div>');
  }

  if (chat.working) {
    parts.push('<div class="foot-row"><button class="btn danger" data-act="stop">Stop</button><span class="spacer"></span></div>');
  }

  if (!chat.working) {
    parts.push('<!-- composer -->');
  }

  parts.push(renderComposer(chat));

  return '<div class="bottom">' + parts.join('') + '</div>';
}

function renderPending(p) {
  const title = blockTitle(p.type);
  const icon = p.type === 'shell' ? '▸ ' : '';
  let body = '<div class="block-body">' + esc(p.body) + '</div>';
  let actions;
  if (p.denyOpen) {
    actions = '<div class="deny-row">' +
      '<span>Reason (optional):</span>' +
      '<input type="text" id="deny-reason" value="' + esc(p.denyReason) + '">' +
      '<button class="btn ghost" data-act="canceldeny">Esc</button>' +
      '<button class="btn" data-act="senddeny">Send</button>' +
    '</div>';
  } else {
    actions = '<div class="block-actions">' +
      '<button class="btn" data-act="deny">Deny</button>' +
      '<button class="btn primary" data-act="approve">Approve</button>' +
    '</div>';
  }
  return '<div class="block ' + p.type + '">' +
    '<div class="block-title">' + icon + esc(title) + '</div>' +
    body + actions +
  '</div>';
}

function renderComposer(chat) {
  const chips = chat.draftChips.map((c) =>
    '<span class="chip" data-chip="' + c.id + '">pasted ' + c.chars + ' chars<span class="x" data-rmchip="' + c.id + '">×</span></span>'
  ).join('');

  return '<div class="composer">' +
    (chips ? '<div class="chips">' + chips + '</div>' : '') +
    '<textarea id="composer" rows="1" placeholder="Message (Enter to send, Shift+Enter for a line break)"></textarea>' +
    '<div class="composer-hint">Enter sends · while busy, Enter holds the text · Ctrl+Space continue · Esc denies · Ctrl+S stop</div>' +
  '</div>';
}

function renderTurns(chat) {
  if (!chat) return '<aside class="turns"></aside>';
  const rows = chat.turns.map((t, i) => {
    const n = i + 1;
    const sel = chat.historyIndex === i ? ' sel' : '';
    const auto = t.reply.autoRead ? ' auto' : '';
    const interrupted = t.reply.interrupted ? ' <span class="xmark">×</span>' : '';
    let label = '';
    if (t.reply.autoRead) label = ' (dot) read';
    else if (t.user.auto) label = ' (dot) auto-sent';
    return '<div class="turn-row' + sel + auto + '" data-turn="' + i + '">' +
      '<span class="n">' + n + '</span>' + interrupted + esc(label) +
    '</div>';
  }).join('');
  return '<aside class="turns">' + rows + '</aside>';
}

function renderHistory(chat) {
  const t = chat.turns[chat.historyIndex];
  if (!t) return '';
  const heading = t.reply.autoRead
    ? 'Assistant (auto-run read, no approval)'
    : 'Turn ' + (chat.historyIndex + 1);
  let user;
  if (t.user.auto) {
    user = '<div class="folded" data-act="folduser">App, auto-sent (' + esc(t.user.label || 'auto-run read') + ') — click to show</div>' +
      (chat.foldedUser ? '<div class="u">' + esc(t.user.text) + '</div>' : '');
  } else {
    user = '<div class="u">' + esc(t.user.text) + '</div>';
  }
  return '<div class="history">' +
    '<div class="main-top" style="border:0;padding:0 0 10px">' +
      '<button class="btn" data-act="goback">Go back</button>' +
      '<span class="spacer"></span>' +
      '<span class="ctx" style="color:var(--faint);font-size:.85em">context: ' + chat.turns.length + ' turns</span>' +
    '</div>' +
    '<h3>' + esc(heading) + '</h3>' +
    user +
    '<div class="r">' + esc(t.reply.text) + '</div>' +
  '</div>';
}

function renderWindows(chat) {
  let out = '';

  if (app.settingsOpen) {
    out += '<div class="overlay" data-act="closesettings"><div class="window">' +
      '<header>Settings</header>' +
      '<div class="body">Font size: ' + app.fontSize + ' px\n' +
        'Gemini API key: ' + (app.geminiKey ? 'set' : 'not set') + '\n\n' +
        'This window is a mock. Nothing here persists.</div>' +
      '<div class="field"><span>Font size</span>' +
        '<button class="btn" data-act="fontdown">−</button>' +
        '<button class="btn" data-act="fontup">+</button>' +
        '<span>Gemini key</span>' +
        '<input type="text" id="gemkey" value="' + esc(app.geminiKey) + '">' +
      '</div>' +
      '<footer><button class="btn" data-act="closesettings">Close</button></footer>' +
    '</div></div>';
  }

  if (app.chipPreview) {
    out += '<div class="overlay" data-act="hidechip"><div class="window">' +
      '<header>pasted ' + app.chipPreview.chars + ' chars</header>' +
      '<div class="body">' + esc(app.chipPreview.text) + '</div>' +
      '<footer><button class="btn" data-act="hidechip">Close</button></footer>' +
    '</div></div>';
  }

  if (chat && chat.thinking && chat.thinking.showFull) {
    out += '<div class="overlay" data-act="hidethinking"><div class="window">' +
      '<header>Reasoning snapshot</header>' +
      '<div class="body">' + esc(chat.thinking.full) + '</div>' +
      '<footer><button class="btn" data-act="hidethinking">Close</button></footer>' +
    '</div></div>';
  }

  if (app.popupNote) {
    out += '<div class="toast">' + esc(app.popupNote) + '</div>';
  }

  return out;
}

/* ---------------- events ---------------- */
function onClick(e) {
  const t = e.target;
  const chat = app.chat;
  const act = t.getAttribute('data-act');

  const tabEl = t.closest('[data-tab]');
  const closeTab = t.closest('[data-closetab]');
  const chatEl = t.closest('[data-chat]');
  const menuChat = t.closest('[data-menuchat]');
  const turnEl = t.closest('[data-turn]');
  const chipEl = t.closest('[data-chip]');
  const rmChip = t.closest('[data-rmchip]');

  if (rmChip) { e.stopPropagation(); app.removeDraftChip(rmChip.getAttribute('data-rmchip')); return; }
  if (chipEl) {
    const c = chat && chat.draftChips.find((x) => x.id === chipEl.getAttribute('data-chip'));
    if (c) app.showChip(c);
    return;
  }

  if (closeTab) { e.stopPropagation(); app.closeTab(closeTab.getAttribute('data-closetab')); return; }
  if (tabEl) { app.activateTab(tabEl.getAttribute('data-tab')); return; }

  if (menuChat) {
    e.stopPropagation();
    const id = menuChat.getAttribute('data-menuchat');
    const menuChatObj = chatById(id);
    if (!menuChatObj) return;
    const name = window.prompt('Rename chat (Cancel keeps it, empty deletes)', menuChatObj.name);
    if (name === null) return;
    if (name.trim() === '') { app.deleteChat(id); return; }
    app.renameChat(id, name);
    return;
  }
  if (chatEl) { app.selectChat(chatEl.getAttribute('data-chat')); return; }
  if (turnEl) { app.openHistory(Number(turnEl.getAttribute('data-turn'))); return; }

  if (act) handleAct(act, e);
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
      if (chat && chat.turns.length) {
        const txt = chat.turns[chat.turns.length - 1].reply.text;
        if (navigator.clipboard) navigator.clipboard.writeText(txt);
        flash('reply copied');
      }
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
    case 'folduser':
      if (chat) { chat.foldedUser = !chat.foldedUser; app.emit(); }
      break;
    case 'thinkingwin':
      if (chat && chat.thinking) { chat.thinking.showFull = true; app.emit(); }
      break;
    case 'hidethinking':
      if (chat && chat.thinking) { chat.thinking.showFull = false; app.emit(); }
      break;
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
  if (t.id === 'gemkey') { app.setGeminiKey(t.value); return; }
}

function onKeyDown(e) {
  const t = e.target;
  const chat = app.chat;

  if (t.id === 'composer') {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      app.sendFromComposer();
      return;
    }
    if (e.key === 'Enter' && e.shiftKey) return;
  }

  if (t.id === 'deny-reason') {
    if (e.key === 'Enter') { e.preventDefault(); app.sendDeny(); return; }
    if (e.key === 'Escape') { e.preventDefault(); app.cancelDeny(); return; }
  }

  if (t.id === 'held-reason') {
    if (e.key === 'Enter') { e.preventDefault(); app.sendHeldReport(); return; }
    if (e.key === 'Escape') { e.preventDefault(); app.dismissHeldReport(); return; }
  }

  if (e.key === 'Escape' && t.id === 'composer' && chat) {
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
  if (!app.chat) return;
  if (e.target.id !== 'composer') return;
  const text = e.clipboardData.getData('text');
  if (e.target.value.length > 0 || e.target.selectionStart !== e.target.selectionEnd) return;
  if (text.replace(/\s+$/, '').length >= 1000) {
    e.preventDefault();
    app.addPastedChip(text);
  }
});

render();
})();
