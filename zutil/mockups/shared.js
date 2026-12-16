(function () {
  const POOL = [
    'Templates', 'AI Prompts', 'Text', 'Terminal Commands', 'Projects',
    'Rust errors', 'SQL tricks', 'Deploy notes', 'Meeting notes', 'Git fixes',
    'Prompt: review', 'Prompt: refactor', 'Prompt: explain', 'Terminal: ripgrep', 'Terminal: ffmpeg',
    'Brainstorm', 'Password hints', 'Shell aliases', 'Todo', 'Read later',
    'Weekly review', 'Grocery list', 'Docker', 'Cargo tips', 'Nginx',
    'Systemctl', 'SSH config', 'Backups', 'Bookmarks', 'Ideas', 'Voice lines',
  ];

  function itemsFrom(count) {
    return Array.from({ length: count }, function (_, i) {
      return {
        label: POOL[i] || ('Item ' + (i + 1)),
        counter: (i * 7 + 3) % 90,
        shortcut: i % 3 === 0
          ? String.fromCharCode(97 + (i % 26))
          : i % 3 === 1
            ? ('ctrl+' + String.fromCharCode(97 + (i % 26)))
            : '',
      };
    });
  }

  function available() {
    const side = document.querySelector('.side-menu');
    const sw = side ? side.offsetWidth : 0;
    const w = window.innerWidth - sw;
    const h = window.innerHeight;
    return { w: w, h: h, cx: w / 2, cy: h / 2, min: Math.min(w, h) };
  }

  function createNode(item) {
    const node = document.createElement('div');
    node.className = 'node';
    node.innerHTML = '<div class="box"></div><div class="shortcut"></div><div class="counter"></div>';
    node.querySelector('.box').textContent = item.label;
    node.querySelector('.shortcut').textContent = item.shortcut || '';
    node.querySelector('.counter').textContent = String(item.counter);
    return node;
  }

  function anchorBits(node) {
    const box = node.querySelector('.box');
    const sc = node.querySelector('.shortcut');
    const ct = node.querySelector('.counter');
    const bw = box.getBoundingClientRect().width;
    const sr = sc.getBoundingClientRect();
    const cr = ct.getBoundingClientRect();
    sc.style.left = (-bw / 2 - 6 - sr.width) + 'px';
    sc.style.top = (-sr.height / 2) + 'px';
    ct.style.left = (bw / 2 + 6) + 'px';
    ct.style.top = (-cr.height / 2) + 'px';
  }

  function ringEl(stage, cx, cy, r, extra) {
    const d = document.createElement('div');
    d.className = 'ring' + (extra ? ' ' + extra : '');
    d.style.left = cx + 'px';
    d.style.top = cy + 'px';
    d.style.width = (r * 2) + 'px';
    d.style.height = (r * 2) + 'px';
    stage.appendChild(d);
    return d;
  }

  function placeRing(stage, items, cx, cy, r) {
    const nodes = items.map(function (item, i) {
      const a = -Math.PI / 2 + (i * Math.PI * 2) / items.length;
      const node = createNode(item);
      node.style.left = (cx + Math.cos(a) * r) + 'px';
      node.style.top = (cy + Math.sin(a) * r) + 'px';
      stage.appendChild(node);
      return node;
    });
    nodes.forEach(anchorBits);
    return nodes;
  }

  function bindClick(stage, onPick) {
    stage.querySelectorAll('.box').forEach(function (box) {
      box.addEventListener('click', function () { onPick(box.textContent); });
    });
  }

  function bindToolbar(onCount) {
    const buttons = Array.from(document.querySelectorAll('.mock-bar button'));
    buttons.forEach(function (b) {
      b.addEventListener('click', function () {
        buttons.forEach(function (x) { x.classList.toggle('on', x === b); });
        onCount(Number(b.dataset.n));
      });
    });
  }

  window.mock = {
    itemsFrom: itemsFrom,
    available: available,
    createNode: createNode,
    anchorBits: anchorBits,
    ringEl: ringEl,
    placeRing: placeRing,
    bindClick: bindClick,
    bindToolbar: bindToolbar,
  };
})();
