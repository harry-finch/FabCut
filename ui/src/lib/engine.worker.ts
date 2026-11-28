// Web Worker du moteur : charge le WebAssembly de `fabcut-wasm`, annonce sa
// version, le catalogue des machines et la machine active, puis répond aux
// demandes du fil principal. Le calcul ne bloque jamais l'interface.

import init, {
  clean_apply,
  clean_preview,
  cut_presets,
  engine_version,
  generate_test_cut,
  generate_toolpath,
  inspect,
  load,
  machine,
  machines,
  place,
  set_machine,
} from '../wasm/fabcut.js';

type Request =
  | { kind: 'inspect'; id: number; text: string; unit: string; clean: string }
  | { kind: 'load'; id: number; geo: number; text: string; unit: string; clean: string }
  | { kind: 'place'; id: number; geo: number; matrix: number[] }
  | { kind: 'preview'; id: number; geo: number; opts: string; k: number }
  | { kind: 'clean'; id: number; geo: number; opts: string; k: number; next: number }
  | { kind: 'set_machine'; id: number; config: string }
  | { kind: 'cut_presets'; id: number }
  | { kind: 'generate_toolpath'; id: number; items: string; params: string; mapping: string }
  | { kind: 'generate_test_cut'; id: number; params: string; mapping: string };

/** `postMessage` du worker (les types DOM ne connaissent que celui de `window`). */
const post = (msg: unknown) => (self as unknown as Worker).postMessage(msg);

const ready = init().then(() =>
  post({
    kind: 'ready',
    version: engine_version(),
    machines: JSON.parse(machines()),
    machine: JSON.parse(machine()),
  }),
);
ready.catch((e) => post({ kind: 'failed', error: String(e) }));

onmessage = async (ev: MessageEvent<Request>) => {
  await ready;
  const req = ev.data;
  try {
    let value: string;
    if (req.kind === 'inspect') value = inspect(req.text, req.unit, req.clean);
    else if (req.kind === 'load') value = load(req.geo, req.text, req.unit, req.clean);
    else if (req.kind === 'place') value = place(req.geo, new Float64Array(req.matrix));
    else if (req.kind === 'preview') value = clean_preview(req.geo, req.opts, req.k);
    else if (req.kind === 'set_machine') value = set_machine(req.config);
    else if (req.kind === 'cut_presets') value = cut_presets();
    else if (req.kind === 'generate_toolpath') value = generate_toolpath(req.items, req.params, req.mapping);
    else if (req.kind === 'generate_test_cut') value = generate_test_cut(req.params, req.mapping);
    else value = clean_apply(req.geo, req.opts, req.k, req.next);
    post({ kind: 'result', id: req.id, ok: true, value: JSON.parse(value) });
  } catch (e) {
    post({ kind: 'result', id: req.id, ok: false, error: String(e) });
  }
};
