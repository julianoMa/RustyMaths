// Essaie la version PC dans Chrome, au clavier et à la souris.
//
//     npm install --no-save playwright-core
//     node outils/essai_pc.js rustymaths-pc.html captures
//
// Échoue si la page signale une erreur ou si un appui ne change pas l'écran. Chaque
// étape laisse une image dans le dossier `captures`.
const fs = require("fs");
const path = require("path");
const { pathToFileURL } = require("url");
const { chromium } = require("playwright-core");

const [page_pc, dossier] = process.argv.slice(2);

(async () => {
  fs.mkdirSync(dossier, { recursive: true });
  const chrome = await chromium.launch({ channel: "chrome" });
  const page = await chrome.newPage({ viewport: { width: 1366, height: 650 } });
  const erreurs = [];
  page.on("pageerror", (e) => erreurs.push(e.message));
  page.on("console", (m) => m.type() === "error" && erreurs.push(m.text()));
  await page.goto(pathToFileURL(path.resolve(page_pc)).href);
  await page.waitForFunction(() => app);

  let numero = 0, avant = "";
  const ecran = async (nom) => {
    const image = await page.evaluate(() => canvas.toDataURL());
    if (image === avant) erreurs.push(`l'écran n'a pas changé : ${nom}`);
    avant = image;
    numero += 1;
    const fichier = `${String(numero).padStart(2, "0")}-${nom}.png`;
    fs.writeFileSync(path.join(dossier, fichier), Buffer.from(image.split(",")[1], "base64"));
  };
  const touches = async (...noms) => {
    for (const nom of noms) await page.keyboard.press(nom);
  };
  const retour = (fois) => touches(...Array(fois).fill("Escape"));
  const clic = (nom) => page.locator("#clavier button").filter({ hasText: nom }).first().click();

  await page.keyboard.type("x^3-3x+1");
  await ecran("saisie");
  await page.screenshot({ path: path.join(dossier, "page.png") });
  await touches("Enter", "Enter");
  await ecran("derivee");
  await touches("Enter");
  await ecran("etapes");
  await retour(3);
  await touches("Enter", "ArrowDown", "ArrowDown", "ArrowRight", "Enter");
  await ecran("variations");
  await touches("Enter");
  await ecran("courbe");
  // Curseur libre : la flèche se répète quand on la garde enfoncée.
  await touches("+", "o");
  await page.keyboard.down("ArrowRight");
  await page.waitForTimeout(1000);
  await page.keyboard.up("ArrowRight");
  await ecran("zoom");

  // Une primitive confiée à l'IA, à la souris. Home relance l'application.
  await clic("Home");
  await page.waitForFunction(() => app);
  for (const nom of [/^x/, /^tan/, /^x/, /^\)/, /^EXE/, /^→/]) await clic(nom);
  await ecran("souris");
  const debut = Date.now();
  await clic(/^EXE/);
  console.log(`Réponse de l'IA : ${Date.now() - debut} ms`);
  await ecran("ia");
  await touches("b");
  await ecran("sombre");

  // Clavier français : l'accent circonflexe attend la touche suivante.
  await clic("Home");
  await page.waitForFunction(() => app);
  await page.evaluate(() => {
    const appui = (key, code, shiftKey = false) => {
      dispatchEvent(new KeyboardEvent("keydown", { key, code, shiftKey }));
      dispatchEvent(new KeyboardEvent("keyup", { key, code }));
    };
    appui("x", "KeyX");
    appui("Dead", "BracketLeft");
    appui("^2", "Digit2", true);
    appui("+", "Equal", true);
    appui("x", "KeyX");
    appui("Dead", "BracketLeft");
    appui("ê", "KeyE");
    appui("x", "KeyX");
    appui(")", "Minus");
    appui("+", "Equal", true);
    appui("x", "KeyX");
    appui("²", "Backquote");
  });
  await ecran("azerty");

  await page.setViewportSize({ width: 420, height: 900 });
  await page.screenshot({ path: path.join(dossier, "page-etroite.png") });
  await chrome.close();
  if (erreurs.length) {
    console.error(erreurs.join("\n"));
    process.exit(1);
  }
  console.log(`${numero} écrans, aucune erreur`);
})();
