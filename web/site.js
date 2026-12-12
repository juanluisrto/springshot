// springshot landing page: copy buttons and the gallery's "view larger"
// dialog. The page reads and works without this file.

"use strict";

// ----------------------------------------------------------- links ----

// The links to the site's text files (the scenes, the references, llms.txt)
// are absolute in the HTML: a client that runs no script may have this page
// at the address without the trailing slash, where a relative link leads
// nowhere. Here the address has its slash (the script in <head> put it
// back), so they become relative again and a copy of the site served
// somewhere else, a local server or the mirror, links to its own files.
const canonical = document.querySelector('link[rel="canonical"]');
if (canonical && /(\/|\.html)$/.test(location.pathname)) {
  const site = `${canonical.getAttribute("href")}/`;
  for (const a of document.querySelectorAll("a[href]")) {
    const href = a.getAttribute("href");
    if (href.startsWith(site)) a.setAttribute("href", href.slice(site.length));
  }
}

// ------------------------------------------------------------ copy ----

function copyText(text) {
  if (navigator.clipboard && window.isSecureContext) return navigator.clipboard.writeText(text);
  return new Promise((done, fail) => {
    const area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.style.cssText = "position:fixed;top:0;left:0;opacity:0";
    document.body.append(area);
    area.select();
    const ok = document.execCommand("copy");
    area.remove();
    ok ? done() : fail(new Error("copy refused"));
  });
}

// One polite live region says what was copied: the button's own text changes
// too, but a change of the focused button's name is not announced everywhere.
const said = document.createElement("p");
said.className = "sr";
said.setAttribute("role", "status");
document.body.append(said);

for (const figure of document.querySelectorAll("figure.code")) {
  const code = figure.querySelector("code");
  if (!code) continue;
  // "scene.json" for a block with a file name, "the commands" for a shell block.
  const file = figure.querySelector(".file");
  const what = file ? file.textContent.trim() : "the commands";
  const button = document.createElement("button");
  button.type = "button";
  button.className = "copy";
  button.textContent = "Copy";
  button.title = `Copy ${what}`;
  let timer = 0;
  button.addEventListener("click", async () => {
    try {
      // textContent leaves out the highlighting spans.
      await copyText(code.textContent.trim());
      button.textContent = "Copied";
      said.textContent = `Copied ${what}`;
    } catch {
      button.textContent = "Failed";
      said.textContent = "Copying failed";
    }
    clearTimeout(timer);
    timer = setTimeout(() => {
      button.textContent = "Copy";
      said.textContent = "";
    }, 1600);
  });
  figure.append(button);
}

// ------------------------------------------------------------ zoom ----

const dialog = document.getElementById("zoom");
const shots = [...document.querySelectorAll("#shots .shot")];

if (dialog && typeof dialog.showModal === "function" && shots.length) {
  // The picture is made here, so the page has no <img> without a src.
  const image = new Image();
  image.id = "zoom-img";
  dialog.querySelector(".zoom-body").prepend(image);
  const close = dialog.querySelector(".zoom-close");
  const title = document.getElementById("zoom-title");
  const desc = document.getElementById("zoom-desc");
  const links = document.getElementById("zoom-links");
  const count = document.getElementById("zoom-count");
  let current = 0;

  const show = (index) => {
    current = (index + shots.length) % shots.length;
    const shot = shots[current];
    const anchor = shot.querySelector(".shot-img");
    const thumb = anchor.querySelector("img");
    // The preview that is already loaded shows at once; the larger file replaces it.
    image.src = thumb.currentSrc || thumb.src;
    image.width = thumb.width;
    image.height = thumb.height;
    image.alt = thumb.alt;
    const big = new Image();
    big.onload = () => {
      if (shots[current] === shot) image.src = big.src;
    };
    big.src = anchor.href;
    title.textContent = shot.querySelector("h3").textContent;
    desc.innerHTML = shot.querySelector("p").innerHTML;
    links.innerHTML = shot.querySelector(".shot-links").innerHTML;
    count.textContent = `${current + 1} / ${shots.length}`;
  };

  shots.forEach((shot, index) => {
    shot.querySelector(".shot-img").addEventListener("click", (event) => {
      if (event.metaKey || event.ctrlKey || event.shiftKey || event.button !== 0) return;
      event.preventDefault();
      show(index);
      dialog.showModal();
      close.focus();
    });
  });

  document.getElementById("zoom-prev").addEventListener("click", () => show(current - 1));
  document.getElementById("zoom-next").addEventListener("click", () => show(current + 1));
  dialog.addEventListener("keydown", (event) => {
    if (event.key === "ArrowLeft") show(current - 1);
    if (event.key === "ArrowRight") show(current + 1);
  });
  // A click on the backdrop closes it.
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) dialog.close();
  });
}
