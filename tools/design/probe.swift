// probe: drives kbx for the screenshots (mise run design:shots) the way a person would, without taking focus.
//
// Every event is posted with CGEvent at the HID level. AppleScript `keystroke` is not used: it
// returns focus to the calling app, which hides a launcher panel (ADR 0004). Nothing here needs
// Screen Recording permission; key events need Accessibility permission for the terminal.
//
//   probe key <keycode> [opt|cmd|shift|ctrl…]   one key press, modifiers joined by +
//   probe type <text>                           types a to z and spaces, one key every 20 ms
//   probe windows <owner>                       one line per window of the app
//   probe window-id <owner>                     the window number of the app's largest window
//   probe park                                  moves the pointer to the screen's top-left corner, off any window
import AppKit
import CoreGraphics

let source = CGEventSource(stateID: .hidSystemState)

func flags(_ spec: String) -> CGEventFlags {
    var flags: CGEventFlags = []
    for part in spec.split(separator: "+") {
        switch part {
        case "opt": flags.insert(.maskAlternate)
        case "cmd": flags.insert(.maskCommand)
        case "shift": flags.insert(.maskShift)
        case "ctrl": flags.insert(.maskControl)
        default: break
        }
    }
    return flags
}

func post(_ code: CGKeyCode, _ mods: CGEventFlags, down: Bool) {
    let event = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down)!
    event.flags = mods
    event.post(tap: .cghidEventTap)
}

func press(_ code: CGKeyCode, _ mods: CGEventFlags) {
    for down in [true, false] {
        post(code, mods, down: down)
        usleep(10_000)
    }
}

/// The virtual key codes of a to z and space on a US keyboard.
let codes: [Character: CGKeyCode] = [
    "a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12, "w": 13, "e": 14,
    "r": 15, "y": 16, "t": 17, "o": 31, "u": 32, "i": 34, "p": 35, "l": 37, "j": 38, "k": 40, "n": 45, "m": 46, " ": 49,
]

/// Presses each character's own key: kbx reads the key as well as the text it types.
func type(_ text: String) {
    for character in text {
        guard let code = codes[character] else {
            fputs("cannot type \(character): only a to z and space\n", stderr)
            exit(2)
        }
        press(code, [])
        usleep(20_000)
    }
}

/// The app's windows that are on screen and larger than a menu-bar item.
func visibleWindows(_ owner: String) -> [[String: Any]] {
    let info = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    return info.filter { window in
        guard (window[kCGWindowOwnerName as String] as? String) == owner,
              let bounds = window[kCGWindowBounds as String] as? [String: CGFloat] else { return false }
        return (bounds["Width"] ?? 0) > 100 && (bounds["Height"] ?? 0) > 40
    }
}

let args = CommandLine.arguments
guard args.count >= 2 else { fputs("usage: probe key|type|windows|window-id|park …\n", stderr); exit(2) }

switch args[1] {
case "key":
    press(CGKeyCode(Int(args[2])!), flags(args.count > 3 ? args[3] : ""))
case "type":
    type(args[2])
case "windows":
    let info = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as? [[String: Any]] ?? []
    for window in info where (window[kCGWindowOwnerName as String] as? String) == args[2] {
        let bounds = window[kCGWindowBounds as String] as? [String: CGFloat] ?? [:]
        print("onscreen=\(window[kCGWindowIsOnscreen as String] as? Bool ?? false) layer=\(window[kCGWindowLayer as String] ?? 0) \(Int(bounds["Width"] ?? 0))x\(Int(bounds["Height"] ?? 0))")
    }
case "park":
    // A moved event, not a warp: apps keep a hover until the pointer is seen to leave.
    CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: CGPoint(x: 0, y: 0), mouseButton: .left)?.post(tap: .cghidEventTap)
case "window-id":
    // The window number of the owner's largest on-screen window, for `screencapture -l`.
    let ids = visibleWindows(args[2])
        .sorted { (($0[kCGWindowBounds as String] as? [String: CGFloat])?["Width"] ?? 0) > (($1[kCGWindowBounds as String] as? [String: CGFloat])?["Width"] ?? 0) }
        .compactMap { $0[kCGWindowNumber as String] as? Int }
    guard let id = ids.first else { fputs("no window of \(args[2])\n", stderr); exit(1) }
    print(id)
default:
    fputs("unknown command \(args[1])\n", stderr)
    exit(2)
}
