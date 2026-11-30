/**
 * Essai `freezePrototype` + `invoke` (ticket #34, ADR 0014).
 *
 * Rejoue l'effet de `freezePrototype: true` (script d'init Tauri) puis appelle
 * `invoke`. Hors webview, l'IPC est absent : un rejet est attendu. Un TypeError
 * après le gel indiquerait que l'API casse sous `freezePrototype`.
 */
Object.freeze(Object.prototype);

const { invoke } = await import('@tauri-apps/api/core');

try {
	await invoke('pas_dans_la_liste');
	process.stderr.write('invoke a réussi hors webview : inattendu\n');
	process.exit(2);
} catch (error) {
	if (error instanceof TypeError) {
		process.stderr.write(`TypeError sous Object.prototype gelé : ${error}\n`);
		process.exit(1);
	}
	// Rejet IPC / « not available » : freezePrototype n'a pas cassé l'appel.
	process.exit(0);
}
