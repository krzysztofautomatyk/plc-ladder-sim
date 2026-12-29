import { beforeEach, describe, expect, it, vi } from "vitest";

// The events of the backend come from the same stand-in.
vi.mock("../../shared/ipc/events", async () => ({
  onListenFailure: () => {},
  ...(await import("../../shared/ipc/api")),
}));
vi.mock("../../shared/ipc/api", () => ({
  api: {},
  listenScanTick: vi.fn(),
  listenMemory: vi.fn(),
  listenFault: vi.fn(),
}));

beforeEach(() => vi.resetModules());

describe("the Watch / Force table view", () => {
  it("draws sections, 1–10 column choices, resizers and value controls", async () => {
    const { render } = await import("svelte/server");
    const { plc } = await import("../../shared/stores/plc.svelte");
    const { default: WatchForceView } = await import("./WatchForceView.svelte");

    plc.symbols = [
      {
        id: "t0",
        name: "Start_PB",
        area: "discrete",
        index: 0,
        data_type: "bool",
        comment: "Start linii",
        address_display: "I0",
      },
      {
        id: "t1",
        name: "Parts_In",
        area: "holding",
        index: 20,
        data_type: "word",
        comment: "Licznik wejść",
        address_display: "R20",
      },
    ];
    plc.watchTables = [
      {
        id: "wt1",
        name: "Moja tabela",
        columns: 4,
        columnWidths: [210, 260, 230, 240],
        sections: [
          {
            id: "ws1",
            name: "Sekcja operatora",
            items: [
              { id: "i0", address: "I0" },
              { id: "i1", address: "R20" },
            ],
          },
        ],
      },
    ];
    plc.selectedWatchTableId = "wt1";

    const html = render(WatchForceView).body.replace(/<!--.*?-->/g, "");

    expect(html).toContain("Watch / Force tables");
    expect(html).toContain("Moja tabela");
    expect(html).toContain("Sekcja operatora");
    expect(html).toContain("Start_PB");
    expect(html).toContain("Parts_In");
    expect(html).toContain("grid-template-columns: 210px 260px 230px 240px");
    expect(html).toContain("Zmień szerokość kolumny 4");
    for (const n of [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]) {
      expect(html).toMatch(new RegExp(`>${n}</button>`));
    }
    expect(html).toContain("Force…");
    expect(html).toContain("klik = przełącz");
    expect(html).toContain("+ Dodaj zmienną");
    expect(html).toContain("width:940px");
    // Per-table palette (16 default colours with background + font colour) and RO/RW access.
    expect(html).toContain("Kolory tabeli (16)");
    expect(html).toContain("Czerwony");
    expect(html).toContain("Kolor tła");
    expect(html).toContain("Kolor czcionki");
    expect(html).toContain("Read only");
    expect(html).toContain("Read/write");
    expect(html).toContain("Przesuń wcześniej");
    expect(html).toContain("Przesuń później");
    expect(html).toContain("Dodaj kolor");
    expect(html).toContain("Tryb edycji");
    expect(html).toContain("Edycja");
    expect(html).toContain("Praca");
    expect(html).toContain("Tryb zapisu bitu");
    expect(html).toContain("Przełącz 0/1");
    expect(html).toContain("Przytrzymaj = 1");
    expect(html).toContain("Przytrzymaj = 0");
    expect(html).toContain(">Ukryj</button>");
    expect(html).toContain("Opcje sekcji Sekcja operatora: Pokaż / Ukryj");
    expect(html).toContain(">⋯</button>");
  });

  it("work mode hides editing controls and collapse hides a section content", async () => {
    const { render } = await import("svelte/server");
    const { plc } = await import("../../shared/stores/plc.svelte");
    const { default: WatchForceView } = await import("./WatchForceView.svelte");

    plc.symbols = [
      {
        id: "t0",
        name: "Start_PB",
        area: "discrete",
        index: 0,
        data_type: "bool",
        comment: "Start linii",
        address_display: "I0",
      },
    ];
    plc.watchTables = [
      {
        id: "wt1",
        name: "Moja tabela",
        columns: 4,
        columnWidths: [230, 230, 230, 230],
        sections: [
          {
            id: "ws1",
            name: "Sekcja 1",
            items: [
              { id: "i0", address: "I0", access: "rw", writeMode: "hold1" },
              { id: "q0", address: "Q0", access: "ro", colorId: "c01", colorWhen: "off" },
            ],
          },
          {
            id: "ws2",
            name: "Ukryta sekcja",
            collapsed: true,
            items: [{ id: "i1", address: "R20", access: "ro" }],
          },
        ],
      },
    ];
    plc.selectedWatchTableId = "wt1";
    plc.watchMode = "work";

    let html = render(WatchForceView).body.replace(/<!--.*?-->/g, "");
    expect(html).toContain("Tryb pracy");
    expect(html).toContain("Start_PB");
    expect(html).toContain("Start linii");
    // Read-only cells look disabled; no text labels or access/write-mode icons.
    expect(html).toContain('data-access="rw"');
    expect(html).toContain('data-access="ro"');
    expect(html).toMatch(/class="wf-cell[^"]*readonly/);
    // A coloured read-only cell still carries disabled/readonly semantics.
    expect(html).toMatch(/class="wf-cell[^"]*colored[^"]*readonly|class="wf-cell[^"]*readonly[^"]*colored/);
    expect(html).toContain('aria-disabled="true"');
    expect(html).toContain("background:#c62828;color:#ffffff");
    expect(html).not.toContain("wf-shape");
    expect(html).not.toContain("shape-ro");
    expect(html).not.toContain("shape-rw");
    expect(html).not.toContain('<span class="wf-ro">');
    expect(html).not.toContain(">Read only<");
    expect(html).not.toContain(">Read/write<");
    // Hold buttons carry the hand icon (only hold mode, not toggle).
    expect(html).toContain("✋");
    expect(html.match(/✋/g)?.length).toBe(1);
    // Value bit sits next to the label, comment below.
    const cellStart = html.indexOf('data-access="rw"');
    const tagPos = html.indexOf("Start_PB", cellStart);
    const valuePos = html.indexOf("wf-value", cellStart);
    const descPos = html.indexOf("wf-desc", cellStart);
    expect(tagPos).toBeGreaterThan(cellStart);
    expect(valuePos).toBeGreaterThan(tagPos);
    expect(descPos).toBeGreaterThan(valuePos);
    expect(html).toContain("Pokaż");
    expect(html).toContain("Ukryj");
    expect(html).not.toContain("Dodaj zmienną");
    expect(html).not.toContain("Kolory tabeli");
    expect(html).not.toContain("Tryb zapisu bitu");
    expect(html).not.toContain("Przesuń wcześniej");
    expect(html).not.toContain("Usuń sekcję");
    // The collapsed section keeps its header/button but hides the R20 cell.
    expect(html).toContain("Ukryta sekcja");
    expect(html).not.toContain(">R20<");
    // Work view is much smaller than the editor view.
    plc.watchMode = "edit";
    const editHtml = render(WatchForceView).body.replace(/<!--.*?-->/g, "");
    expect(editHtml).toContain("Dodaj zmienną");
    expect(editHtml.length).toBeGreaterThan(html.length);
  });

  it("keeps the .bit suffix when resolving a bit watch item through its tagId", async () => {
    const { render } = await import("svelte/server");
    const { plc } = await import("../../shared/stores/plc.svelte");
    const { default: WatchForceView } = await import("./WatchForceView.svelte");
    plc.symbols = [
      {
        id: "tag_r1",
        name: "Level",
        area: "holding",
        index: 1,
        data_type: "word",
        comment: "Level word",
        address_display: "R1",
      },
    ];
    plc.watchTables = [
      {
        id: "wt1",
        name: "Bits",
        columns: 4,
        columnWidths: [230, 230, 230, 230],
        sections: [
          {
            id: "ws1",
            name: "Bit group",
            items: [{ id: "i0", address: "R1.5", tagId: "tag_r1" }],
          },
        ],
      },
    ];
    plc.selectedWatchTableId = "wt1";
    plc.watchMode = "work";
    const html = render(WatchForceView).body.replace(/<!--.*?-->/g, "");
    expect(html).toContain("R1.5");
    expect(html).not.toContain(">R1<");
    expect(html).not.toContain("Force…");
  });
});
