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
    const image = await page.evaluate(() => image.toDataURL());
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
  // Par numéro de touche (voir src/eadk.rs).
  const clic = (touche) => page.click(`[data-touche="${touche}"]`);

  // L'écran de lancement laisse place à l'accueil sans toucher à rien.
  await page.waitForTimeout(300);
  await ecran("lancement");
  await page.waitForTimeout(3000);
  await ecran("accueil");

  await page.keyboard.type("x^3-3x+1");
  await ecran("saisie");
  await page.screenshot({ path: path.join(dossier, "page.png") });
  await touches("Enter", "Enter");
  await ecran("derivee");
  await touches("Enter");
  await ecran("etapes");
  // Une étape de plus, puis toutes.
  await touches("Enter");
  await ecran("etape-suivante");
  await touches("o");
  await ecran("etapes-toutes");
  await retour(3);
  await touches("Enter", "ArrowRight", "ArrowRight", "Enter");
  await ecran("variations");
  await touches("Enter");
  await ecran("courbe");
  // Curseur libre : la flèche se répète quand on la garde enfoncée.
  await touches("+", "o");
  await page.keyboard.down("ArrowRight");
  await page.waitForTimeout(1000);
  await page.keyboard.up("ArrowRight");
  await ecran("zoom");

  // Inéquation, tangente et nombres complexes, chacun dans une application neuve.
  const relancer = async () => {
    await clic(6);
    await page.waitForFunction(() => app);
  };
  await relancer();
  await page.keyboard.type("x^2-5x+6");
  await touches("Enter", "5");
  await ecran("inequation-saisie");
  await touches("Enter");
  await ecran("inequation");
  await relancer();
  await page.keyboard.type("x^3-3x+1");
  await touches("Enter", "2", "2", "Enter");
  await ecran("tangente");
  await touches("Enter");
  await ecran("tangente-courbe");
  await relancer();
  await page.keyboard.type("x+*2");
  await touches("Enter", "Enter");
  await ecran("faute");
  await relancer();
  await page.keyboard.type("(1+2i)/(3-i)");
  await ecran("complexe-saisie");
  await touches("Enter");
  await ecran("complexe");
  await touches(...Array(12).fill("ArrowDown"));
  await ecran("complexe-formes");
  await relancer();
  await page.keyboard.type("x^2+x+1");
  await touches("Enter", "ArrowDown", "Enter");
  await ecran("racines-complexes");

  // Un chiffre ouvre une question de la grille : 3 pour les variations.
  await relancer();
  await page.keyboard.type("x^3-3x+1");
  await touches("Enter");
  await ecran("grille");
  await touches("3");
  await ecran("raccourci");

  // Étude complète, jusqu'aux variations, puis le tableau.
  await relancer();
  await page.keyboard.type("(x^2+1)/(x-4)");
  await touches("Enter", "9");
  await ecran("etude");
  await touches(...Array(9).fill("ArrowDown"));
  await ecran("etude-variations");
  await touches("Enter");
  await ecran("etude-tableau");

  // Suites, sans fonction : la touche x écrit n, ou u(n) pour une récurrence.
  await relancer();
  await touches("ArrowDown", "0");
  await ecran("suite-vide");
  await page.keyboard.type("5-3*0.8^x");
  await touches("ArrowDown");
  await page.keyboard.type("4.9");
  await ecran("suite-saisie");
  await touches("Enter");
  await ecran("suite");
  await touches(...Array(12).fill("ArrowDown"));
  await ecran("suite-seuil");
  await relancer();
  await touches("ArrowDown", "0", "ArrowRight", "ArrowDown");
  await page.keyboard.type("(3x+2)/(x+4)");
  await touches("ArrowDown", "0", "ArrowDown", "1");
  await ecran("recurrence-saisie");
  await touches("Enter", ...Array(6).fill("ArrowDown"));
  await ecran("recurrence");

  // L'aide des touches, ouverte puis fermée.
  await touches("h");
  await ecran("aide");
  await touches("Escape");
  await ecran("aide-fermee");

  // Fractions et puissances pendant la frappe, avec une case vide puis le curseur au milieu.
  await relancer();
  await page.keyboard.type("x^(1/2)+(x+1)/");
  await ecran("fraction-vide");
  await page.keyboard.type("(2x-1)");
  await touches(...Array(9).fill("ArrowLeft"));
  await ecran("fraction-curseur");
  await relancer();
  await page.keyboard.type("1/(1+1/(x+1))");
  await ecran("fraction-double");

  // Une primitive confiée à l'IA, qui se trompe : la réponse reste cachée.
  await relancer();
  await page.keyboard.type("lx)/(x^2+1)");
  await touches("Enter", "ArrowDown", "ArrowDown", "ArrowRight");
  await ecran("ia-saisie");
  const debut = Date.now();
  await touches("Enter");
  console.log(`Réponse de l'IA : ${Date.now() - debut} ms`);
  await ecran("ia");

  // Une primitive qui ne s'écrit pas, à la souris. Home relance l'application.
  const [HOME, X, TAN, FERMANTE, EXE] = [6, 14, 26, 34, 52];
  await clic(HOME);
  await page.waitForFunction(() => app);
  for (const touche of [X, TAN, X, FERMANTE, EXE]) await clic(touche);
  await touches("ArrowDown", "ArrowDown", "ArrowRight");
  await ecran("souris");
  await clic(EXE);
  await ecran("sans-primitive");
  // À la place, l'intégrale entre deux bornes ; tan n'est pas définie en π/2.
  await clic(EXE);
  await page.keyboard.type("0,1");
  await ecran("bornes");
  await touches("Enter");
  await ecran("integrale");
  await touches("v", "Backspace", "2", "Enter");
  await ecran("integrale-impossible");
  // Les paramètres, par-dessus : thème sombre, puis une autre couleur.
  await touches("b", "ArrowRight");
  await ecran("parametres");
  await touches("ArrowDown", "ArrowRight", "ArrowRight");
  await ecran("parametres-couleur");
  await touches("Escape");
  await ecran("sombre");

  // Clavier français : l'accent circonflexe attend la touche suivante.
  await clic(HOME);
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

  // Ce que l'application a sauvegardé ne doit pas l'empêcher de se rouvrir.
  await page.reload();
  await page.waitForFunction(() => app);

  // Sur téléphone, avec les doigts ; rien ne doit dépasser sur le côté.
  const telephone = await chrome.newPage({
    viewport: { width: 390, height: 664 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true,
  });
  telephone.on("pageerror", (e) => erreurs.push(e.message));
  await telephone.goto(pathToFileURL(path.resolve(page_pc)).href);
  await telephone.waitForFunction(() => app);
  // Après l'écran de lancement, l'image ne bouge plus toute seule.
  await telephone.waitForTimeout(3500);
  const vide = await telephone.evaluate(() => image.toDataURL());
  await telephone.tap(`[data-touche="${X}"]`);
  if (vide === (await telephone.evaluate(() => image.toDataURL()))) erreurs.push("toucher sans effet");
  if (await telephone.evaluate(() => document.documentElement.scrollWidth > innerWidth)) {
    erreurs.push("la page dépasse sur téléphone");
  }
  await telephone.screenshot({ path: path.join(dossier, "page-telephone.png") });
  await chrome.close();
  if (erreurs.length) {
    console.error(erreurs.join("\n"));
    process.exit(1);
  }
  console.log(`${numero} écrans, aucune erreur`);
})();
