import type { Attachment } from 'svelte/attachments';

const reducedMotion = '(prefers-reduced-motion: reduce)';

/** Spreads a ripple from the pointer each time the element is pressed, unless the system asks for less motion. */
export const ripple: Attachment<HTMLElement> = (element) => {
	const spread = (event: PointerEvent) => {
		if (matchMedia(reducedMotion).matches) return;

		const bounds = element.getBoundingClientRect();
		const size = Math.max(bounds.width, bounds.height) * 2;
		const wave = document.createElement('span');

		wave.className = 'ripple';
		wave.style.width = wave.style.height = `${size}px`;
		wave.style.left = `${event.clientX - bounds.left - size / 2}px`;
		wave.style.top = `${event.clientY - bounds.top - size / 2}px`;
		wave.addEventListener('animationend', () => wave.remove(), { once: true });
		element.append(wave);
	};

	element.dataset.ripple = '';
	element.addEventListener('pointerdown', spread);

	return () => element.removeEventListener('pointerdown', spread);
};
