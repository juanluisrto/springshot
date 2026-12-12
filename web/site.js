// springshot landing page: copy buttons and the gallery's "view larger"
// dialog. The page reads and works without this file.

"use strict";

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

for (const figure of document.querySelectorAll("figure.code")) {
  const code = figure.querySelector("code.sh");
  if (!code) continue;
  const button = document.createElement("button");
  button.type = "button";
  button.className = "copy";
  button.textContent = "Copy";
  button.setAttribute("aria-label", "Copy the commands");
  let timer = 0;
  button.addEventListener("click", async () => {
    try {
      await copyText(code.textContent.trim());
      button.textContent = "Copied";
    } catch {
      button.textContent = "Failed";
    }
    clearTimeout(timer);
    timer = setTimeout(() => (button.textContent = "Copy"), 1600);
  });
  figure.append(button);
}

// ------------------------------------------------------------ zoom ----

const dialog = document.getElementById("zoom");
const shots = [...document.querySelectorAll("#shots .shot")];

if (dialog && typeof dialog.showModal === "function" && shots.length) {
  const image = document.getElementById("zoom-img");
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
