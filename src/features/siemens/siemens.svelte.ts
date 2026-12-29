/** Changes of the blocks, folders, data blocks and tag tables of a project for Siemens. */
import { t } from "../../shared/i18n/index.svelte";
import { collectProgramUsage } from "../../shared/ladder/address/addressUsage";
import { symbolDraft } from "../symbols/symbolDraft.svelte";
import { uid } from "../../shared/samples/demoProgram";
import type { DataType, PlcSymbol, SiemensTag } from "../../shared/types";
import { plc } from "../../shared/stores/plc.svelte";
import {
  DATA_BLOCK,
  DB_GROUP,
  DB_NUMBER,
  DB_SOURCE,
  freeName,
  freePlace,
  GROUP,
  GROUPS,
  isMember,
  isPlcTag,
  isRegister,
  listBlocks,
  listGroups,
  memberName,
  membersInOrder,
  membersOf,
  nameError,
  NUMBER,
  ORDER,
  parseValue,
  TYPES,
  valueText,
  VAR,
  withAccess,
  type Block,
  type Declared,
  type Member,
} from "../../shared/project/siemensBlocks";
import { startOfType } from "../../shared/ladder/dataTypes";

class SiemensProject {
  /** The data block on the screen. */
  openDb = $state("");
  /** The tag table on the screen; null shows the tags of all tables. */
  openTable = $state<string | null>(null);
  /** Tag tables that have no tag yet. */
  private emptyTables = $state<string[]>([]);

  readonly blocks = $derived(listBlocks(plc.programs, plc.symbols));
  readonly groups = $derived(listGroups(plc.programs, this.blocks));
  readonly tables = $derived.by(() => {
    const names = new Set(this.emptyTables);
    for (const tag of plc.symbols) if (isPlcTag(tag) && tag.siemens?.table) names.add(tag.siemens.table);
    return [...names].sort((a, b) => a.localeCompare(b));
  });

  // -- metadata ------------------------------------------------------------------

  private note(programId: string, change: Record<string, string | null>) {
    plc.programs = plc.programs.map((p) => {
      if (p.id !== programId) return p;
      const metadata = { ...p.program.metadata };
      for (const [key, value] of Object.entries(change)) {
        if (value) metadata[key] = value;
        else delete metadata[key];
      }
      return { ...p, program: { ...p.program, metadata } };
    });
  }

  private get mainId() {
    return plc.mainProgram.id;
  }

  private async save(): Promise<void> {
    await plc.persistWorkspace();
  }

  // -- folders ---------------------------------------------------------------------

  private keepGroups(paths: string[]) {
    this.note(this.mainId, { [GROUPS]: [...new Set(paths)].sort().join("\n") });
  }

  addGroup(parent: string, name: string): string {
    const siblings = this.children(parent);
    const error = nameError(name, siblings) || (name.includes("/") ? t("Nazwa grupy nie może mieć ukośnika.") : "");
    if (error) return error;
    this.keepGroups([...this.groups, parent ? `${parent}/${name.trim()}` : name.trim()]);
    void this.save();
    return "";
  }

  /** Names of the folders right below this one. */
  children(parent: string): string[] {
    const start = parent ? `${parent}/` : "";
    return this.groups
      .filter((g) => g.startsWith(start) && !g.slice(start.length).includes("/") && g !== parent)
      .map((g) => g.slice(start.length));
  }

  /** Gives every path below `from` a new beginning; null takes the folder away. */
  private movePaths(from: string, to: string | null) {
    const parent = from.includes("/") ? from.slice(0, from.lastIndexOf("/")) : "";
    const moved = (path: string) => {
      if (path !== from && !path.startsWith(`${from}/`)) return path;
      const rest = path.slice(from.length);
      return to !== null ? to + rest : [parent, rest.slice(1)].filter(Boolean).join("/");
    };
    const { blocks, groups } = this;
    for (const block of blocks) if (block.group && moved(block.group) !== block.group) this.place(block, moved(block.group));
    this.keepGroups(groups.map(moved).filter(Boolean));
  }

  renameGroup(path: string, name: string): string {
    const parent = path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "";
    const old = path.slice(parent ? parent.length + 1 : 0);
    const error = nameError(name, this.children(parent).filter((n) => n !== old));
    if (error) return error;
    this.movePaths(path, parent ? `${parent}/${name.trim()}` : name.trim());
    void this.save();
    return "";
  }

  /** The blocks in it move one folder up. */
  removeGroup(path: string) {
    this.movePaths(path, null);
    void this.save();
  }

  private place(block: Block, group: string) {
    if (block.kind === "DB") this.note(this.mainId, { [`${DB_GROUP}${block.name}`]: group });
    else this.note(block.key, { [GROUP]: group });
  }

  move(key: string, group: string) {
    const block = this.blocks.find((b) => b.key === key);
    if (!block || block.kind === "OB" || block.instance || block.group === group) return;
    // The old folder may have been there only because of this block.
    this.keepGroups(this.groups);
    this.place(block, group);
    void this.save();
  }

  // -- blocks ------------------------------------------------------------------------

  numberError(kind: Block["kind"], number: number | null, key = ""): string {
    if (number === null || !Number.isInteger(number) || number < 1 || number > 59999) return t("Numer od 1 do 59999.");
    const other = this.blocks.find((b) => b.kind === kind && b.number === number && b.key !== key);
    return other ? t("{0}{1} to już {2}.", kind, number, other.name) : "";
  }

  otherNames(key = ""): string[] {
    const blocks = this.blocks.filter((b) => b.key !== key).map((b) => b.name);
    // TIA Portal does not take a tag and a block of the same name.
    return [...blocks, ...plc.symbols.filter(isPlcTag).map((t) => t.name)];
  }

  /** With `number` null the block gets the first free one. */
  addBlock(kind: "FC" | "DB", name: string, number: number | null, group: string): string {
    const error = nameError(name, this.otherNames()) || (number === null ? "" : this.numberError(kind, number));
    if (error) return error;
    const clean = name.trim();
    if (kind === "FC") {
      const id = plc.addProgram(clean);
      const own = number ?? this.blocks.find((b) => b.key === id)!.number;
      this.note(id, { [NUMBER]: String(own), [GROUP]: group });
    } else {
      const taken = this.blocks.filter((b) => b.kind === "DB").map((b) => b.number);
      let own = number ?? 2;
      // DB1 belongs to the addresses %DB1.
      while (number === null && taken.includes(own)) own += 1;
      this.note(this.mainId, { [`${DB_NUMBER}${clean}`]: String(own), [`${DB_GROUP}${clean}`]: group });
      this.showDb(clean);
    }
    void this.save();
    return "";
  }

  async changeBlock(key: string, name: string, number: number): Promise<string> {
    const block = this.blocks.find((b) => b.key === key);
    if (!block) return t("Nie ma już tego bloku.");
    const clean = name.trim();
    const error = nameError(clean, this.otherNames(key)) || this.numberError(block.kind, number, key);
    if (error) return error;
    if (block.kind === "FC") {
      if (clean !== block.name) plc.renameProgram(key, clean);
      this.note(key, { [NUMBER]: String(number) });
    } else {
      if (clean !== block.name) {
        const failed = await symbolDraft.edit((tags) =>
          tags.map((t) => (membersOf(block.name, [t]).length && isMember(t) ? { ...t, name: `${clean}.${memberName(t)}` } : t)),
        );
        if (failed) return failed;
        const main = plc.mainProgram.program.metadata;
        const source = main[`${DB_SOURCE}${block.name}`];
        const own = this.members(block.name).filter((m) => m.declared);
        const order = main[`${ORDER}${block.name}`] ?? null;
        this.note(this.mainId, { ...this.withoutMembers(block.name) });
        this.note(this.mainId, {
          ...Object.fromEntries(own.map((m) => [`${VAR}${clean}.${m.name}`, JSON.stringify(m.declared)])),
          [`${ORDER}${clean}`]: order,
        });
        this.note(this.mainId, {
          [`${DB_NUMBER}${block.name}`]: null,
          [`${DB_GROUP}${block.name}`]: null,
          [`${DB_SOURCE}${block.name}`]: null,
          [`${DB_GROUP}${clean}`]: block.group,
          // The name stands in the XML once as an element of its own.
          [`${DB_SOURCE}${clean}`]: source?.replace(/<Name>[^<]*<\/Name>/, () => `<Name>${escapeXml(clean)}</Name>`) ?? null,
        });
        if (this.openDb === block.name) this.openDb = clean;
        plc.historyEpoch += 1;
      }
      this.note(this.mainId, { [`${DB_NUMBER}${clean}`]: String(number) });
    }
    await this.save();
    return "";
  }

  /** The networks that use a member of this block, for the question before it goes. */
  uses(tags: PlcSymbol[]): string[] {
    const places = new Set(tags.map((t) => `${t.area}:${t.index}`));
    const found = collectProgramUsage(plc.programs).usages.filter((u) => places.has(`${u.address.area}:${u.address.index}`));
    return [...new Set(found.map((u) => t("{0}, sieć {1}", u.programName, u.network)))];
  }

  async removeDb(name: string): Promise<string> {
    const members = membersOf(name, plc.symbols);
    const gone = new Set(members.map((t) => t.id));
    const error = await symbolDraft.edit((tags) => tags.filter((t) => !gone.has(t.id)));
    if (error) return error;
    this.dropStart(members);
    // Undo knows the programs only and would bring back a block without its members.
    plc.historyEpoch += 1;
    this.note(this.mainId, {
      [`${DB_NUMBER}${name}`]: null,
      [`${DB_GROUP}${name}`]: null,
      [`${DB_SOURCE}${name}`]: null,
      ...this.withoutMembers(name),
    });
    if (this.openDb === name) {
      this.openDb = "";
      plc.setView("ladder");
    }
    await this.save();
    return "";
  }

  showDb(name: string) {
    this.openDb = name;
    plc.setView("db");
  }

  showTable(name: string | null) {
    this.openTable = name;
    plc.setView("tags");
  }

  // -- declared members ---------------------------------------------------------------------

  /** All members of a data block in their order. */
  members(db: string): Member[] {
    return membersInOrder(db, plc.symbols, plc.mainProgram.program.metadata);
  }

  /** What takes the declarations of a block away. */
  private withoutMembers(db: string): Record<string, null> {
    const prefix = `${VAR}${db}.`.toLowerCase();
    const keys = Object.keys(plc.mainProgram.program.metadata).filter((k) => k.toLowerCase().startsWith(prefix));
    return Object.fromEntries([...keys, `${ORDER}${db}`].map((k) => [k, null]));
  }

  private keepOrder(db: string, names: string[]) {
    this.note(this.mainId, { [`${ORDER}${db}`]: names.join("\n") });
  }

  private declare(db: string, name: string, value: Declared | null) {
    this.note(this.mainId, { [`${VAR}${db}.${name}`]: value && JSON.stringify(value) });
  }

  private memberError(db: string, name: string, old: string): string {
    const others = db === DATA_BLOCK ? this.otherNames() : [];
    const own = this.members(db).map((m) => m.name).filter((n) => n !== old);
    // `Zadane.Czas` is a member of the structure `Zadane`.
    const parts = db === DATA_BLOCK ? [name] : name.split(".");
    return (
      parts.map((p) => nameError(p, [])).find(Boolean) ||
      nameError(parts.join("_"), []) ||
      ([...own, ...others].some((o) => o.toLowerCase() === name.trim().toLowerCase()) ? t("Ta nazwa jest już zajęta.") : "")
    );
  }

  /** Another name for a member of either kind; it stays in its line. */
  async rename(db: string, member: Member, name: string): Promise<string> {
    const clean = name.trim();
    const order = this.members(db).map((m) => (m.name === member.name ? clean : m.name));
    if (member.tag) {
      const error = await this.renameMember(db, member.tag, clean);
      if (error) return error;
    } else {
      const error = this.memberError(db, clean, member.name);
      if (error) return error;
      this.declare(db, member.name, null);
      this.declare(db, clean, member.declared);
    }
    this.keepOrder(db, order);
    await this.save();
    return "";
  }

  setDeclared(db: string, member: Member, change: Partial<Declared>) {
    if (!member.declared) return;
    this.declare(db, member.name, { ...member.declared, ...change });
    void this.save();
  }

  /**
   * Any type of TIA Portal. A type that the simulator calculates makes a tag, another one a
   * declaration, so a member that a program uses can only change among the calculated ones.
   */
  async setType(db: string, member: Member, type: string): Promise<string> {
    const own = TYPES.find((t) => t.name === type && !(db === DATA_BLOCK && t.id === "bool"));
    if (member.tag && own) return this.retype(db, member.tag, own.id);
    const names = this.members(db).map((m) => m.name);
    // Behind the registers a new declaration is the last one.
    const order = db === DATA_BLOCK && member.tag ? [...names.filter((n) => n !== member.name), member.name] : names;
    const start = (text: string) => {
      const result = startOfType(text, type);
      return "value" in result && result.value ? { start: result.value } : {};
    };
    // TIA Portal makes a new counter retentive, but not one in a structure or in DB1.
    const single = db !== DATA_BLOCK && !member.name.includes(".");
    const counter = /^(IEC_COUNTER|CT.*)$/.test(type) ? { retain: true } : {};
    if (member.tag) {
      const { tag } = member;
      const used = this.uses([tag]);
      if (used.length) return t("Zmiennej używają sieci ({0}), a symulator nie liczy typu {1}. Najpierw usuń ją z programu.", used[0], type);
      const old = this.startOf(tag);
      const error = await symbolDraft.edit((tags) => tags.filter((t) => t.id !== tag.id));
      if (error) return error;
      this.dropStart([tag]);
      const value: Declared = {
        type,
        ...(old ? start(valueText(old, tag.data_type)) : {}),
        ...(tag.comment ? { comment: tag.comment } : {}),
        ...(tag.siemens ? { siemens: tag.siemens } : {}),
      };
      this.declare(db, member.name, withAccess(value, single ? counter : {}));
    } else if (own) {
      const place = freePlace(db, own.id, plc.symbols);
      if (!place) return t("W pamięci symulatora nie ma już miejsca na taką zmienną.");
      const { declared } = member;
      const tag: PlcSymbol = {
        id: uid("tag"),
        name: db === DATA_BLOCK ? member.name : `${db}.${member.name}`,
        ...place,
        data_type: own.id,
        comment: declared.comment ?? "",
        address_display: "",
        ...(declared.siemens ? { siemens: declared.siemens } : {}),
      };
      const error = await symbolDraft.edit((tags) => [...tags, tag]);
      if (error) return error;
      this.declare(db, member.name, null);
      this.setStart(tag, parseValue(declared.start ?? "", own.id) ?? 0);
    } else {
      const { start: old, ...rest } = member.declared;
      this.declare(db, member.name, withAccess({ ...rest, type, ...start(old ?? "") }, single ? counter : {}));
      await this.save();
      return "";
    }
    this.keepOrder(db, order);
    // Undo knows the programs only, and the tag is not in them.
    plc.historyEpoch += 1;
    await this.save();
    return "";
  }

  async setMemberAccess(db: string, member: Member, change: Partial<SiemensTag>): Promise<string> {
    // Without optimized access a block is retentive as a whole, and so is a structure.
    const struct = member.name.includes(".") ? member.name.slice(0, member.name.indexOf(".") + 1).toLowerCase() : "";
    if (change.retain !== undefined && (db === DATA_BLOCK || struct)) {
      const all = this.members(db).filter((m) => m.name.toLowerCase().startsWith(struct));
      const ids = new Set(all.map((m) => m.tag?.id));
      const error = await symbolDraft.edit((tags) => tags.map((t) => (ids.has(t.id) ? withAccess(t, { retain: change.retain }) : t)));
      if (error) return error;
      for (const m of all) if (m.declared) this.declare(db, m.name, withAccess(m.declared, { retain: change.retain }));
    } else if (member.tag) return this.setAccess(member.tag, change);
    else this.declare(db, member.name, withAccess(member.declared, change));
    await this.save();
    return "";
  }

  async removeMember(db: string, member: Member): Promise<string> {
    if (member.tag) return this.removeTags([member.tag]);
    this.declare(db, member.name, null);
    await this.save();
    return "";
  }

  // -- members of a data block ----------------------------------------------------------

  startOf(tag: PlcSymbol): number {
    return plc.seeds.find((s) => s.area === tag.area && s.index === tag.index)?.value ?? 0;
  }

  private dropStart(tags: PlcSymbol[]) {
    const places = new Set(tags.map((t) => `${t.area}:${t.index}`));
    plc.seeds = plc.seeds.filter((s) => !places.has(`${s.area}:${s.index}`));
  }

  setStart(tag: PlcSymbol, value: number) {
    const others = plc.seeds.filter((s) => s.area !== tag.area || s.index !== tag.index);
    plc.seeds = value ? [...others, { area: tag.area, index: tag.index, value }] : others;
    void this.save();
  }

  async addMember(db: string, type: DataType = "int"): Promise<string> {
    const place = freePlace(db, type, plc.symbols);
    if (!place) return t("W pamięci symulatora nie ma już miejsca na taką zmienną.");
    const own = this.members(db).map((m) => m.name);
    const plain = freeName("Zmienna", own);
    const name = db === DATA_BLOCK ? freeName("Zmienna", [...own, ...plc.symbols.map((t) => t.name)]) : `${db}.${plain}`;
    const tag: PlcSymbol = { id: uid("tag"), name, ...place, data_type: type, comment: "", address_display: "" };
    const error = await symbolDraft.edit((tags) => [...tags, tag]);
    if (error) return error;
    this.keepOrder(db, [...own, memberName(tag)]);
    await this.save();
    return "";
  }

  async renameMember(db: string, tag: PlcSymbol, name: string): Promise<string> {
    const error = this.memberError(db, name, memberName(tag));
    if (error) return error;
    const clean = name.trim();
    return this.change(tag, { name: db === DATA_BLOCK ? clean : `${db}.${clean}` });
  }

  /** Another type can need another place in the memory, which only an unused tag can get. */
  async retype(db: string, tag: PlcSymbol, type: DataType): Promise<string> {
    if ((type === "bool") === (tag.data_type === "bool")) return this.change(tag, { data_type: type });
    const used = this.uses([tag]);
    if (used.length) return t("Zmiennej używają sieci ({0}), a Bool leży w innej pamięci. Najpierw usuń ją z programu.", used[0]);
    const place = freePlace(db, type, plc.symbols);
    if (!place) {
      return db === DATA_BLOCK
        ? t("Data_block_1 ma tylko zmienne 16-bitowe. Bool dodaj w osobnym bloku danych.")
        : t("W pamięci symulatora nie ma już miejsca na taką zmienną.");
    }
    this.dropStart([tag]);
    return this.change(tag, { data_type: type, ...place });
  }

  async change(tag: PlcSymbol, change: Partial<PlcSymbol>): Promise<string> {
    const error = await symbolDraft.edit((tags) => tags.map((t) => (t.id === tag.id ? { ...t, ...change } : t)));
    if (!error) await this.save();
    return error ?? "";
  }

  async setAccess(tag: PlcSymbol, change: Partial<SiemensTag>): Promise<string> {
    // Without optimized access a block is retentive as a whole.
    const all = change.retain !== undefined && isRegister(tag);
    const error = await symbolDraft.edit((tags) =>
      tags.map((t) => {
        if (all && isRegister(t)) return withAccess(t, { retain: change.retain });
        return t.id === tag.id ? withAccess(t, change) : t;
      }),
    );
    if (!error) await this.save();
    return error ?? "";
  }

  async removeTags(gone: PlcSymbol[]): Promise<string> {
    const ids = new Set(gone.map((t) => t.id));
    const error = await symbolDraft.edit((tags) => tags.filter((t) => !ids.has(t.id)));
    if (error) return error;
    this.dropStart(gone);
    await this.save();
    return "";
  }

  /** The start values become the values now, as after a download of the block. */
  async initialize(db: string) {
    const values = membersOf(db, plc.symbols).map((t) => ({ area: t.area, index: t.index, value: this.startOf(t) }));
    const errors = await plc.putValues(values);
    plc.tell(errors.length ? errors.join(" · ") : t("{0}: wartości początkowe wpisane", db), errors.length > 0);
  }

  // -- tag tables ---------------------------------------------------------------------------

  addTable(name: string): string {
    const error = nameError(name, this.tables);
    if (error) return error;
    this.emptyTables = [...this.emptyTables, name.trim()];
    this.showTable(name.trim());
    return "";
  }

  async renameTable(old: string, name: string): Promise<string> {
    const error = nameError(name, this.tables.filter((t) => t !== old));
    if (error) return error;
    const clean = name.trim();
    const failed = await symbolDraft.edit((tags) =>
      tags.map((t) => (t.siemens?.table === old ? withAccess(t, { table: clean }) : t)),
    );
    if (failed) return failed;
    this.emptyTables = this.emptyTables.map((t) => (t === old ? clean : t));
    if (this.openTable === old) this.openTable = clean;
    await this.save();
    return "";
  }

  /** Its tags move to the default table. */
  async removeTable(name: string): Promise<string> {
    const error = await symbolDraft.edit((tags) =>
      tags.map((t) => (t.siemens?.table === name ? withAccess(t, { table: "" }) : t)),
    );
    if (error) return error;
    this.emptyTables = this.emptyTables.filter((t) => t !== name);
    if (this.openTable === name) this.openTable = null;
    await this.save();
    return "";
  }

  async addTag(tag: PlcSymbol): Promise<string> {
    const error = await symbolDraft.edit((tags) => [...tags, tag]);
    if (!error) await this.save();
    return error ?? "";
  }
}

const escapeXml = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

export const siemens = new SiemensProject();
