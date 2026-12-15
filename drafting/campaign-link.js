(() => {
	const ready = "lebaosite:local-campaign-shelf";
	const probeHash = "#check-campaign-shelf";
	if (document.currentScript.hasAttribute("data-campaign-shelf")) {
		if (location.hash === probeHash && window.parent !== window) {
			window.parent.postMessage(ready, "*");
		}
		return;
	}

	// Opening the real shelf in a hidden frame works on disk, where fetch
	// cannot read another local file. The guide remains the working fallback.
	const link = document.querySelector("#campaign-link");
	const shelf = new URL("local/index.html", document.baseURI);
	const probe = document.createElement("iframe");
	probe.hidden = true;
	// A sandboxed file document cannot load its adjacent script in Chromium.
	if (shelf.protocol !== "file:") probe.sandbox.add("allow-scripts");
	probe.src = `${shelf.href}${probeHash}`;
	function showShelf(event) {
		if (event.source !== probe.contentWindow || event.data !== ready) return;
		link.href = shelf.href;
		link.textContent = "Local campaign shelf";
		window.removeEventListener("message", showShelf);
		probe.remove();
	}
	window.addEventListener("message", showShelf);
	document.body.append(probe);
})();
