import { describe, expect, it, vi } from "vitest";
import { render } from "svelte/server";
import type { LadderElement, Rung } from "../../../shared/lib/types";
import ElementPropertiesDialog from "./ElementPropertiesDialog.svelte";
import LadderNetwork from "./LadderNetwork.svelte";

const contact = (id: string, index: number): LadderElement => ({
  type: "contact_no",
  id,
  address: { area: "discrete", index },
});

const rung: Rung = {
  id: "r1",
  comment: "Start",
  enabled: true,
  or_branches: [[contact("seal", 1)]],
  elements: [contact("a", 0), { type: "coil", id: "q", address: { area: "coil", index: 0 } }],
};

const html = (props: Record<string, unknown>) =>
  render(LadderNetwork, {
    props: { rung, networkNo: 3, selected: false, active: false, isElementActive: () => false, ...props },
  }).body.replace(/<!--.*?-->/g, "");

describe("LadderNetwork", () => {
  it("draws every element of the network once", () => {
    const out = html({ editable: true });
    for (const id of ["a", "seal", "q"]) {
      expect(out.split(`data-element-id="${id}"`)).toHaveLength(2);
    }
    expect(out).toContain("Network 3");
  });

  it("has nothing to press or change when it is only a drawing", () => {
    expect(html({ onMenu: vi.fn(), editable: true })).toContain("Polecenia dla sieci");
    const out = html({});
    expect(out).not.toContain("Polecenia dla sieci");
    expect(out).not.toContain('role="button"');
    expect(out).toContain("readonly");
  });

  it("marks the element that has a fault", () => {
    const out = html({ editable: true, issues: new Map([["a", ["Adres poza zakresem."]]]) });
    expect(out.split('aria-label="Adres poza zakresem."')).toHaveLength(2);
  });
});

describe("ElementPropertiesDialog", () => {
  const dialog = (element: LadderElement) =>
    render(ElementPropertiesDialog, {
      props: { element, subtitle: "Prog, Network 3", onClose: vi.fn(), onApply: vi.fn() },
    }).body.replace(/<!--.*?-->/g, "");

  it("has one address box and the types of the family for a contact", () => {
    const out = dialog(contact("a", 7));
    expect(out).toContain('role="dialog"');
    expect(out).toContain("Prog, Network 3");
    expect(out).toContain('value="I7"');
    expect(out).toContain("Styk rozwierny (NC)");
    expect(out).not.toContain("Cewka zanegowana");
    expect(out).toContain("Zastosuj");
  });

  it("shows the time and the number of a timer", () => {
    const out = dialog({ type: "ton", id: "t", timer_index: 4, preset_ms: 1500 });
    expect(out).toContain("Czas PT");
    expect(out).toContain("Numer timera");
  });
});
