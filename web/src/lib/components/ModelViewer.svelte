<script lang="ts">
	import BoxIcon from '@lucide/svelte/icons/box';
	import { onMount } from 'svelte';
	import type { BufferGeometry } from 'three';

	import type { ModelFormat } from '#lib/model-format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { cn } from '#lib/utils.js';

	let {
		url,
		format,
		label,
		thumbnail = false,
		class: className = ''
	}: {
		/** Where the file is fetched from. */
		url: string;
		format: ModelFormat;
		/** Names the model for assistive technology. */
		label: string;
		thumbnail?: boolean;
		class?: string;
	} = $props();

	let container: HTMLDivElement;
	let canvas: HTMLCanvasElement;
	let status = $state<'loading' | 'ready' | 'failed'>('loading');

	/** A theme token as an sRGB triple: three.js cannot read the theme's `oklch` colours itself. */
	function tokenColor(name: string): [number, number, number] {
		const context = document
			.createElement('canvas')
			.getContext('2d', { willReadFrequently: true })!;
		context.fillStyle = getComputedStyle(container).getPropertyValue(name);
		context.fillRect(0, 0, 1, 1);
		const [red, green, blue] = context.getImageData(0, 0, 1, 1).data;
		return [red / 255, green / 255, blue / 255];
	}

	// three.js is loaded only once a model is shown, so it stays out of the main bundle.
	onMount(() => {
		let destroyed = false;
		let cleanup = () => {};

		void (async () => {
			try {
				const [THREE, { OrbitControls }, { ThreeMFLoader }, { STLLoader }] = await Promise.all([
					import('three'),
					import('three/addons/controls/OrbitControls.js'),
					import('three/addons/loaders/3MFLoader.js'),
					import('three/addons/loaders/STLLoader.js')
				]);
				if (destroyed) return;

				const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
				renderer.setPixelRatio(window.devicePixelRatio);
				const scene = new THREE.Scene();
				const camera = new THREE.PerspectiveCamera(40, 1, 0.1, 1000);
				// The light follows the camera, so the side in view is always lit.
				camera.add(new THREE.DirectionalLight(undefined, 2));
				scene.add(camera, new THREE.AmbientLight(undefined, 1));

				const controls = thumbnail ? undefined : new OrbitControls(camera, canvas);
				const render = () => renderer.render(scene, camera);
				controls?.addEventListener('change', render);

				const resize = () => {
					const { clientWidth: width, clientHeight: height } = container;
					if (!width || !height) return;
					renderer.setSize(width, height, false);
					camera.aspect = width / height;
					camera.updateProjectionMatrix();
					render();
				};
				const observer = new ResizeObserver(resize);
				observer.observe(container);

				const material = new THREE.MeshStandardMaterial({ roughness: 0.6 });
				material.color.setRGB(...tokenColor('--model'), THREE.SRGBColorSpace);
				const model = new THREE.Group();
				// Both formats are Z-up; three.js is Y-up.
				model.rotation.x = -Math.PI / 2;
				scene.add(model);

				cleanup = () => {
					observer.disconnect();
					controls?.dispose();
					model.traverse((object) => {
						if (object instanceof THREE.Mesh) (object.geometry as BufferGeometry).dispose();
					});
					material.dispose();
					renderer.dispose();
				};

				if (format === 'stl') {
					model.add(new THREE.Mesh(await new STLLoader().loadAsync(url), material));
				} else {
					const group = await new ThreeMFLoader().loadAsync(url);
					group.traverse((object) => {
						if (object instanceof THREE.Mesh) object.material = material;
					});
					model.add(group);
				}
				if (destroyed) return;

				// Frame the whole model from above and in front, centred on the orbit's pivot.
				const box = new THREE.Box3().setFromObject(model);
				model.position.sub(box.getCenter(new THREE.Vector3()));
				const radius = box.getBoundingSphere(new THREE.Sphere()).radius || 1;
				const distance = (radius / Math.sin(THREE.MathUtils.degToRad(camera.fov / 2))) * 1.1;
				camera.position.set(1, 0.8, 1.4).setLength(distance);
				camera.near = distance / 100;
				camera.far = distance * 10;
				if (controls) {
					controls.maxDistance = distance * 4;
					controls.update();
				} else {
					camera.lookAt(0, 0, 0);
				}
				resize();
				status = 'ready';
			} catch {
				cleanup();
				if (!destroyed) status = 'failed';
			}
		})();

		return () => {
			destroyed = true;
			cleanup();
		};
	});
</script>

<!-- Drag to rotate, scroll to zoom, right-drag or shift-drag to pan. -->
<div
	bind:this={container}
	class={cn('relative overflow-hidden rounded-lg bg-muted', className)}
	role="img"
	aria-hidden={thumbnail}
	aria-label={label}
	data-status={status}
>
	<canvas bind:this={canvas} class="size-full cursor-grab touch-none active:cursor-grabbing"
	></canvas>
	{#if thumbnail && status === 'failed'}
		<BoxIcon class="absolute inset-0 m-auto size-12 text-muted-foreground" />
	{:else if status !== 'ready'}
		<p
			class="absolute inset-0 grid place-items-center p-4 text-center text-sm text-muted-foreground"
		>
			{status === 'loading' ? m.model_loading() : m.model_failed()}
		</p>
	{/if}
</div>
