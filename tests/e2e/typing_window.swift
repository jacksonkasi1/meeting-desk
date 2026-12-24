// A window with one text field, for typing.py. Return "sends": the text goes
// to the file `sent` and the field is emptied, as in a chat. A line written
// to `order` replaces the text, as a person would who corrects it.
import AppKit

let folder = URL(fileURLWithPath: CommandLine.arguments[1])
func write(_ text: String, _ name: String) {
    try? text.write(to: folder.appendingPathComponent(name), atomically: true, encoding: .utf8)
}

final class Field: NSTextView {
    var sent: [String] = []
    override func keyDown(with event: NSEvent) {
        guard event.keyCode == 36 else { return super.keyDown(with: event) }
        sent.append(string)
        write(sent.joined(separator: "\n--\n"), "sent")
        string = ""
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let window = NSWindow(contentRect: NSRect(x: 200, y: 300, width: 420, height: 120), styleMask: [.titled], backing: .buffered, defer: false)
window.title = "Meeting Desk typing test"
let field = Field(frame: window.contentView!.bounds)
field.isAutomaticQuoteSubstitutionEnabled = false
field.isAutomaticSpellingCorrectionEnabled = false
window.contentView!.addSubview(field)
window.makeKeyAndOrderFront(nil)
window.makeFirstResponder(field)
app.activate(ignoringOtherApps: true)
Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { _ in
    write(field.string, "text")
    let order = folder.appendingPathComponent("order")
    guard let text = try? String(contentsOf: order, encoding: .utf8) else { return }
    try? FileManager.default.removeItem(at: order)
    field.string = text
    field.setSelectedRange(NSRange(location: text.utf16.count, length: 0))
}
// Never longer than the test.
Timer.scheduledTimer(withTimeInterval: 60, repeats: false) { _ in app.terminate(nil) }
app.run()
