// Messages of gvmarket in es, gl and en. `{name}` marks a value filled in by `message`.
import type { Language } from '../data/types.ts';

const en = {
  usage: 'Usage:\n  gvmarket list\n  gvmarket install <id>\n  gvmarket update [<id>]\n  gvmarket remove <id>\nOption: --catalog <file or https URL>',
  error: 'Error: {reason}',
  noProducts: 'The catalog has no products.',
  listLine: '{id}  {version}  {name} [{state}]',
  stateNone: 'not installed',
  stateInstalled: 'installed',
  stateUpdate: 'installed {installed}, update available',
  unknownProduct: "'{id}' is not in the catalog.",
  notInstalled: "'{id}' is not installed.",
  unsupported: "'{id}' cannot be installed by gvmarket on this system. Follow the instructions, or see the release: {url}",
  noSha: 'Warning: the catalog has no sha256 for {name}; only its size will be checked.',
  confirmNoSha: 'Install without checking the sha256?',
  noTerminal: 'No terminal to ask for confirmation: taking the answer as no.',
  cancelled: 'Cancelled.',
  downloading: 'Downloading {name}...',
  installed: "Installed '{id}' {version} in {path}.",
  scriptSaved: 'The script is at {path}',
  scriptInstructions: 'No asset to download. Instructions:',
  confirmRun: 'Run the script now? (sha256: {sha256}, {size} bytes)',
  scriptNotRun: 'The script was not run. Run it yourself when you want.',
  scriptFailed: 'The script ended with code {code}; not registered as installed.',
  scriptDone: "Script of '{id}' {version} done and registered.",
  upToDate: "'{id}' is up to date ({version}).",
  updating: "Updating '{id}' from {from} to {to}.",
  nothingToUpdate: 'Nothing to update.',
  removed: "Removed '{id}'.",
  cannotRemoveScript: "'{id}' was installed by a script; gvmarket cannot remove it. Use its own instructions.",
  missingId: 'Missing the product id.',
  typeChanged: "'{id}' changed its kind of install (AppImage or script) in the catalog; gvmarket does not update across kinds. Remove it by hand and install it again.",
} as const;

export type MessageKey = keyof typeof en;
type Messages = Record<MessageKey, string>;

const es: Messages = {
  usage: 'Uso:\n  gvmarket list\n  gvmarket install <id>\n  gvmarket update [<id>]\n  gvmarket remove <id>\nOpción: --catalog <archivo o URL https>',
  error: 'Error: {reason}',
  noProducts: 'El catálogo no tiene productos.',
  listLine: '{id}  {version}  {name} [{state}]',
  stateNone: 'sin instalar',
  stateInstalled: 'instalado',
  stateUpdate: 'instalado {installed}, hay actualización',
  unknownProduct: "'{id}' no está en el catálogo.",
  notInstalled: "'{id}' no está instalado.",
  unsupported: "gvmarket no puede instalar '{id}' en este sistema. Sigue las instrucciones o mira la release: {url}",
  noSha: 'Aviso: el catálogo no trae sha256 de {name}; solo se comprobará su tamaño.',
  confirmNoSha: '¿Instalar sin comprobar la sha256?',
  noTerminal: 'No hay terminal para pedir confirmación: se toma como no.',
  cancelled: 'Cancelado.',
  downloading: 'Descargando {name}...',
  installed: "Instalado '{id}' {version} en {path}.",
  scriptSaved: 'El script está en {path}',
  scriptInstructions: 'No hay asset que descargar. Instrucciones:',
  confirmRun: '¿Ejecutar el script ahora? (sha256: {sha256}, {size} bytes)',
  scriptNotRun: 'No se ejecutó el script. Ejecútalo tú cuando quieras.',
  scriptFailed: 'El script terminó con código {code}; no se registra como instalado.',
  scriptDone: "Script de '{id}' {version} terminado y registrado.",
  upToDate: "'{id}' está al día ({version}).",
  updating: "Actualizando '{id}' de {from} a {to}.",
  nothingToUpdate: 'Nada que actualizar.',
  removed: "Quitado '{id}'.",
  cannotRemoveScript: "'{id}' se instaló con un script; gvmarket no puede quitarlo. Usa sus propias instrucciones.",
  missingId: 'Falta el id del producto.',
  typeChanged: "'{id}' cambió de tipo de instalación (AppImage o script) en el catálogo; gvmarket no actualiza entre tipos. Quítalo a mano e instálalo de nuevo.",
};

const gl: Messages = {
  usage: 'Uso:\n  gvmarket list\n  gvmarket install <id>\n  gvmarket update [<id>]\n  gvmarket remove <id>\nOpción: --catalog <ficheiro ou URL https>',
  error: 'Erro: {reason}',
  noProducts: 'O catálogo non ten produtos.',
  listLine: '{id}  {version}  {name} [{state}]',
  stateNone: 'sen instalar',
  stateInstalled: 'instalado',
  stateUpdate: 'instalado {installed}, hai actualización',
  unknownProduct: "'{id}' non está no catálogo.",
  notInstalled: "'{id}' non está instalado.",
  unsupported: "gvmarket non pode instalar '{id}' neste sistema. Segue as instrucións ou mira a release: {url}",
  noSha: 'Aviso: o catálogo non trae sha256 de {name}; só se comprobará o seu tamaño.',
  confirmNoSha: 'Instalar sen comprobar a sha256?',
  noTerminal: 'Non hai terminal para pedir confirmación: tómase como non.',
  cancelled: 'Cancelado.',
  downloading: 'Descargando {name}...',
  installed: "Instalado '{id}' {version} en {path}.",
  scriptSaved: 'O script está en {path}',
  scriptInstructions: 'Non hai asset que descargar. Instrucións:',
  confirmRun: 'Executar o script agora? (sha256: {sha256}, {size} bytes)',
  scriptNotRun: 'Non se executou o script. Execútao ti cando queiras.',
  scriptFailed: 'O script rematou co código {code}; non se rexistra como instalado.',
  scriptDone: "Script de '{id}' {version} rematado e rexistrado.",
  upToDate: "'{id}' está ao día ({version}).",
  updating: "Actualizando '{id}' de {from} a {to}.",
  nothingToUpdate: 'Nada que actualizar.',
  removed: "Quitado '{id}'.",
  cannotRemoveScript: "'{id}' instalouse cun script; gvmarket non pode quitalo. Usa as súas propias instrucións.",
  missingId: 'Falta o id do produto.',
  typeChanged: "'{id}' cambiou de tipo de instalación (AppImage ou script) no catálogo; gvmarket non actualiza entre tipos. Quítao a man e instálao de novo.",
};

export const MESSAGES: Record<Language, Messages> = { es, gl, en };

/** The first of LC_ALL, LC_MESSAGES, LANG that is set and not empty decides; anything but es or gl is en. */
export function pickLanguage(env: Record<string, string | undefined>): Language {
  for (const name of ['LC_ALL', 'LC_MESSAGES', 'LANG']) {
    const value = env[name];
    if (value) {
      const prefix = value.toLowerCase().match(/^[a-z]+/)?.[0];
      return prefix === 'es' || prefix === 'gl' ? prefix : 'en';
    }
  }
  return 'en';
}

export function message(language: Language, key: MessageKey, values: Record<string, string | number> = {}): string {
  return MESSAGES[language][key].replace(/\{(\w+)\}/g, (_, name: string) => String(values[name] ?? ''));
}
