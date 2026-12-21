// Assemble le site à mettre en ligne dans website/_site : le contenu de website/ à la racine, plus ui/ (l'interface
// réelle de l'île et de la barre, chargée par island.html et bar.html via ../ui/, qui pointe alors sur /ui/).
// Les sources de la maquette pen.dev (wowisland.pen, ses images, scripts et shaders) restent hors du site.
// Mise en ligne : node website/build.mjs, puis netlify deploy --dir website/_site --prod
import { cpSync, rmSync, mkdirSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const web = dirname(fileURLToPath(import.meta.url));
const out = join(web, "_site");
const skip = (name) => name === "_site" || name === "build.mjs" || name === "scripts" || name === "shaders" || name.endsWith(".pen") || /^(generated(-\d+)?|real-bar-.+)\.png$/.test(name);

mkdirSync(out, { recursive: true });
for (const name of readdirSync(out)) rmSync(join(out, name), { recursive: true, force: true }); // vide sans supprimer le dossier (il peut être ouvert ailleurs)
for (const name of readdirSync(web)) if (!skip(name)) cpSync(join(web, name), join(out, name), { recursive: true });
cpSync(join(web, "..", "ui"), join(out, "ui"), { recursive: true });
console.log("site prêt :", out);
