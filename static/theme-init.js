// Restore the saved theme before first paint to avoid a flash.
// External file so the strict CSP (script-src 'self') can stay intact.
(function () {
	try {
		var t = localStorage.getItem("getta.theme");
		if (t === "light" || t === "dark" || t === "system") {
			document.documentElement.dataset.theme = t;
		}
		var accent = localStorage.getItem("getta.accent");
		if (accent && /^#[0-9a-fA-F]{3,8}$/.test(accent)) {
			document.documentElement.style.setProperty("--accent", accent);
		}
	} catch (e) {
		/* storage unavailable: keep default */
	}
})();
