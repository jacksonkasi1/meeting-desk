// For typing_check.py: `windows <pid>` prints the windows of a process that
// are on screen, as JSON, counted from the upper left corner. `menu <pid>`
// prints the entries of its open menu. `click <x> <y>`
// clicks there, but only while the process `<pid>` given third is in front.
import AppKit

let args = CommandLine.arguments
if args.count >= 3, args[1] == "windows", let pid = Int(args[2]) {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    let mine = all.filter { ($0[kCGWindowOwnerPID as String] as? Int) == pid }
    let frames = mine.compactMap { $0[kCGWindowBounds as String] as? [String: Any] }.map { box in
        ["x": box["X"] ?? 0, "y": box["Y"] ?? 0, "w": box["Width"] ?? 0, "h": box["Height"] ?? 0]
    }
    let json = try JSONSerialization.data(withJSONObject: frames)
    print(String(data: json, encoding: .utf8) ?? "[]")
} else if args.count >= 5, args[1] == "click", let x = Double(args[2]), let y = Double(args[3]), let pid = Int32(args[4]) {
    // Never a click into the apps of the person at this Mac.
    guard NSWorkspace.shared.frontmostApplication?.processIdentifier == pid else {
        print("not in front")
        exit(1)
    }
    let at = CGPoint(x: x, y: y)
    for kind in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
        CGEvent(mouseEventSource: nil, mouseType: kind, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap)
        usleep(60_000)
    }
} else if args.count >= 3, args[1] == "menu", let pid = Int32(args[2]) {
    // The entries of an open menu of the process: name and middle, as JSON.
    func value(_ element: AXUIElement, _ name: String) -> AnyObject? {
        var out: AnyObject?
        return AXUIElementCopyAttributeValue(element, name as CFString, &out) == .success ? out : nil
    }
    var entries: [[String: Any]] = []
    func walk(_ element: AXUIElement, _ depth: Int) {
        if value(element, "AXRole") as? String == "AXMenuItem", let place = value(element, "AXPosition"), let size = value(element, "AXSize") {
            var point = CGPoint.zero
            var box = CGSize.zero
            AXValueGetValue(place as! AXValue, .cgPoint, &point)
            AXValueGetValue(size as! AXValue, .cgSize, &box)
            entries.append(["name": value(element, "AXTitle") as? String ?? "", "x": point.x + box.width / 2, "y": point.y + box.height / 2])
        }
        guard depth < 5 else { return }
        for child in value(element, "AXChildren") as? [AXUIElement] ?? [] { walk(child, depth + 1) }
    }
    walk(AXUIElementCreateApplication(pid), 0)
    let json = try JSONSerialization.data(withJSONObject: entries)
    print(String(data: json, encoding: .utf8) ?? "[]")
} else {
    exit(2)
}
