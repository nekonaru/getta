// @vitest-environment jsdom
import { render } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import Sparkline from "./Sparkline.svelte";

describe("Sparkline", () => {
	it("renders nothing with fewer than two samples", () => {
		const { container } = render(Sparkline, { props: { samples: [5] } });
		expect(container.querySelector("svg")).toBeNull();
	});

	it("maps samples into the drawing box", () => {
		const { container } = render(Sparkline, {
			props: { samples: [0, 10], width: 100, height: 20 }
		});
		const line = container.querySelector("polyline");
		expect(line).not.toBeNull();
		expect(line!.getAttribute("points")!.split(" ")).toEqual(["0.0,19.0", "100.0,2.0"]);
	});

	it("treats an all-zero series as a flat line at the bottom", () => {
		const { container } = render(Sparkline, {
			props: { samples: [0, 0], width: 100, height: 20 }
		});
		const points = container.querySelector("polyline")!.getAttribute("points")!;
		expect(points).toBe("0.0,19.0 100.0,19.0");
	});
});
