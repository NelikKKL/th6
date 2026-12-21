// Keyboard + Gamepad -> the 16-bit DirectInput mask used by the original game.
// Bit layout matches src/Global.rs (TH_BUTTON_*).

export const BUTTON = {
  SHOOT: 1 << 0,
  BOMB: 1 << 1,
  FOCUS: 1 << 2,
  MENU: 1 << 3,
  UP: 1 << 4,
  DOWN: 1 << 5,
  LEFT: 1 << 6,
  RIGHT: 1 << 7,
  SKIP: 1 << 8,
  Q: 1 << 9,
  S: 1 << 10,
  HOME: 1 << 11,
  ENTER: 1 << 12,
};

const KEY_TO_BUTTON = new Map([
  ["KeyZ", BUTTON.SHOOT],
  ["KeyX", BUTTON.BOMB],
  ["ShiftLeft", BUTTON.FOCUS],
  ["ShiftRight", BUTTON.FOCUS],
  ["Escape", BUTTON.MENU],
  ["ControlLeft", BUTTON.SKIP],
  ["ControlRight", BUTTON.SKIP],
  ["ArrowUp", BUTTON.UP],
  ["ArrowDown", BUTTON.DOWN],
  ["ArrowLeft", BUTTON.LEFT],
  ["ArrowRight", BUTTON.RIGHT],
  ["Numpad8", BUTTON.UP],
  ["Numpad2", BUTTON.DOWN],
  ["Numpad4", BUTTON.LEFT],
  ["Numpad6", BUTTON.RIGHT],
  ["Numpad7", BUTTON.UP | BUTTON.LEFT],
  ["Numpad9", BUTTON.UP | BUTTON.RIGHT],
  ["Numpad1", BUTTON.DOWN | BUTTON.LEFT],
  ["Numpad3", BUTTON.DOWN | BUTTON.RIGHT],
  ["KeyQ", BUTTON.Q],
  ["KeyS", BUTTON.S],
  ["Home", BUTTON.HOME],
  ["Enter", BUTTON.ENTER],
  ["NumpadEnter", BUTTON.ENTER],
]);

const PREVENT_DEFAULT = new Set([
  "ArrowUp",
  "ArrowDown",
  "ArrowLeft",
  "ArrowRight",
  "Space",
  "Tab",
  "Enter",
  "NumpadEnter",
]);

export class Input {
  constructor(target = window) {
    this.keys = new Set();
    this.gamepadButtons = 0;
    this.anyPressed = false;

    target.addEventListener("keydown", (e) => {
      if (PREVENT_DEFAULT.has(e.code)) e.preventDefault();
      if (!this.keys.has(e.code)) this.anyPressed = true;
      this.keys.add(e.code);
    });
    target.addEventListener("keyup", (e) => {
      if (PREVENT_DEFAULT.has(e.code)) e.preventDefault();
      this.keys.delete(e.code);
    });
    window.addEventListener("blur", () => this.keys.clear());
  }

  /** Current button mask (keyboard + first connected gamepad). */
  buttons() {
    let mask = 0;
    for (const code of this.keys) {
      const b = KEY_TO_BUTTON.get(code);
      if (b) mask |= b;
    }
    mask |= this._pollGamepad();
    return mask & 0xffff;
  }

  _pollGamepad() {
    const pads = navigator.getGamepads ? navigator.getGamepads() : [];
    const pad = pads && pads[0];
    if (!pad) return 0;

    let mask = 0;
    const pressed = (i) => !!pad.buttons[i] && (pad.buttons[i].pressed || pad.buttons[i].value > 0.5);

    if (pressed(0)) mask |= BUTTON.SHOOT; // A / Cross
    if (pressed(1)) mask |= BUTTON.BOMB; // B / Circle
    if (pressed(2) || pressed(3)) mask |= BUTTON.BOMB; // X / Square, Y / Triangle
    if (pressed(4) || pressed(5)) mask |= BUTTON.FOCUS; // LB / RB
    if (pressed(6) || pressed(7)) mask |= BUTTON.FOCUS; // LT / RT
    if (pressed(9)) mask |= BUTTON.MENU; // Start
    if (pressed(8)) mask |= BUTTON.SKIP; // Back / Select

    const ax = pad.axes[0] || 0;
    const ay = pad.axes[1] || 0;
    const dead = 0.4;
    if (ax < -dead) mask |= BUTTON.LEFT;
    if (ax > dead) mask |= BUTTON.RIGHT;
    if (ay < -dead) mask |= BUTTON.UP;
    if (ay > dead) mask |= BUTTON.DOWN;

    // D-pad (standard mapping buttons 12..15).
    if (pressed(12)) mask |= BUTTON.UP;
    if (pressed(13)) mask |= BUTTON.DOWN;
    if (pressed(14)) mask |= BUTTON.LEFT;
    if (pressed(15)) mask |= BUTTON.RIGHT;

    return mask;
  }
}