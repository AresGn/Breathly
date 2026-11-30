<script lang="ts">
	import { t } from '#lib/i18n/i18n.svelte.js';

	// Attribut `style=` et directive `style:` : prouvés compatibles avec la CSP (ADR 0014, ticket #34).
	const barWidth = '40%';
</script>

<div class="card stack" role="status" aria-busy="true" aria-label={t('component.state.loading')}>
	<div class="skel skel--lg" style="width: 55%"></div>
	<div class="skel" style="height: 10px; border-radius: 999px"></div>
	<div class="skel" style:width={barWidth}></div>
</div>
