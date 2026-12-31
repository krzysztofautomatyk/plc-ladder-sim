# 261231-edycja-online: zmiana programu w RUN, klikanie zmiennych, menu nawigatora

Cel: w symulacji zmienić program bez zatrzymania sterownika. Dobry program zostaje zastosowany, zły jest odrzucony z powodem.

1. Menu prawego klawisza w drzewie projektu (`MirrorTree`, `treeMenu.ts`, `ProjectNavigator`).
2. S7: `exec/carry.rs` (stan po nazwach), `sim/change.rs` (budowa, próba na kopii, podmiana), komenda `s7_change`.
3. Drabinka: `engine/exchange.rs`, próba przed `load_program` w RUN.
4. Okno: `ModeSwitch` (Edycja, Symulacja) w obu edytorach, powody odmowy, klik zmienia wartość, prawy przycisk wymusza.
5. Testy Rust i vitest, dokumentacja, sprawdzenie w oknie.
