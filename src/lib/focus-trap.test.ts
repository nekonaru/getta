// @vitest-environment jsdom
import { afterEach, describe, expect, it } from "vitest";
import { trapTabKeydown } from "./focus-trap";

function setup(html: string): HTMLDivElement {
	const container = document.createElement("div");
	container.innerHTML = html;
	document.body.append(container);
	return container;
}

function tabEvent(shiftKey = false): KeyboardEvent {
	return new KeyboardEvent("keydown", { key: "Tab", shiftKey, cancelable: true });
}

afterEach(() => {
	document.body.innerHTML = "";
});

describe("trapTabKeydown", () => {
	it("wraps forward from the last focusable to the first", () => {
		const container = setup(`<button>one</button><button>two</button>`);
		const [first, second] = [...container.querySelectorAll("button")];
		second.focus();
		const event = tabEvent();
		trapTabKeydown(container, event);
		expect(event.defaultPrevented).toBe(true);
		expect(document.activeElement).toBe(first);
	});

	it("wraps backward with Shift+Tab from the first focusable", () => {
		const container = setup(`<button>one</button><button>two</button>`);
		const [first, second] = [...container.querySelectorAll("button")];
		first.focus();
		const event = tabEvent(true);
		trapTabKeydown(container, event);
		expect(event.defaultPrevented).toBe(true);
		expect(document.activeElement).toBe(second);
	});

	it("wraps Shift+Tab from the focused container to the last focusable", () => {
		const container = setup(`<button>one</button><button>two</button>`);
		container.tabIndex = -1;
		const [, second] = [...container.querySelectorAll("button")];
		container.focus();
		const event = tabEvent(true);
		trapTabKeydown(container, event);
		expect(event.defaultPrevented).toBe(true);
		expect(document.activeElement).toBe(second);
	});

	it("moves forward from the focused container to the first focusable", () => {
		const container = setup(`<button>one</button><button>two</button>`);
		container.tabIndex = -1;
		const [first] = [...container.querySelectorAll("button")];
		container.focus();
		const event = tabEvent();
		trapTabKeydown(container, event);
		expect(event.defaultPrevented).toBe(true);
		expect(document.activeElement).toBe(first);
	});

	it("skips disabled elements at the boundaries", () => {
		const container = setup(
			`<button disabled>one</button><button>two</button><button>three</button>`,
		);
		const [, second, third] = [...container.querySelectorAll("button")];
		third.focus();
		const forward = tabEvent();
		trapTabKeydown(container, forward);
		expect(forward.defaultPrevented).toBe(true);
		expect(document.activeElement).toBe(second);
		second.focus();
		const backward = tabEvent(true);
		trapTabKeydown(container, backward);
		expect(backward.defaultPrevented).toBe(true);
		expect(document.activeElement).toBe(third);
	});

	it("keeps focus on the only focusable element", () => {
		const container = setup(`<button>only</button>`);
		const [only] = [...container.querySelectorAll("button")];
		only.focus();
		const event = tabEvent();
		trapTabKeydown(container, event);
		expect(event.defaultPrevented).toBe(true);
		expect(document.activeElement).toBe(only);
	});

	it("leaves focus alone in the middle of the container", () => {
		const container = setup(
			`<button>one</button><button>two</button><button>three</button>`,
		);
		const [, second] = [...container.querySelectorAll("button")];
		second.focus();
		const event = tabEvent();
		trapTabKeydown(container, event);
		expect(event.defaultPrevented).toBe(false);
		expect(document.activeElement).toBe(second);
	});

	it("ignores non-Tab keys", () => {
		const container = setup(`<button>one</button><button>two</button>`);
		const [, second] = [...container.querySelectorAll("button")];
		second.focus();
		const event = new KeyboardEvent("keydown", { key: "Enter", cancelable: true });
		trapTabKeydown(container, event);
		expect(event.defaultPrevented).toBe(false);
		expect(document.activeElement).toBe(second);
	});

	it("no-ops for an empty container and a missing container", () => {
		const empty = setup(`<p>no focusables</p>`);
		expect(() => trapTabKeydown(empty, tabEvent())).not.toThrow();
		expect(() => trapTabKeydown(null, tabEvent())).not.toThrow();
	});
});
