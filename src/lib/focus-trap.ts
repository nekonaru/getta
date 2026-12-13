const FOCUSABLE_SELECTOR =
	'button, a[href], input, select, textarea, [tabindex]:not([tabindex="-1"])';

/**
 * Keep Tab navigation inside a dialog container: wrap from the last
 * focusable element to the first (and back with Shift+Tab). No-op for
 * other keys, a missing container, or a container with no focusables.
 */
export function trapTabKeydown(container: HTMLElement | null, event: KeyboardEvent): void {
	if (event.key !== "Tab" || !container) return;
	// Disabled controls cannot receive focus, so they must not become
	// wrap targets at the boundaries.
	const focusable = [...container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)].filter(
		(el) => (el as unknown as { disabled?: boolean }).disabled !== true,
	);
	if (focusable.length === 0) return;
	const first = focusable[0];
	const last = focusable[focusable.length - 1];
	// The container itself receives initial focus (tabindex="-1") and sits
	// just before the first focusable: Shift+Tab wraps to the last element,
	// Tab moves forward to the first.
	if (event.shiftKey && (document.activeElement === first || document.activeElement === container)) {
		event.preventDefault();
		last.focus();
	} else if (
		!event.shiftKey &&
		(document.activeElement === last || document.activeElement === container)
	) {
		event.preventDefault();
		first.focus();
	}
}
