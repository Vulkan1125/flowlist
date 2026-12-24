// Print a process's menu bar as tab-separated rows:
//   menu <TAB> item <TAB> shortcut
// Submenus are flattened with " > " between their titles. Separators are
// skipped. Needs Accessibility permission, like the other GUI probes.

import AppKit
import ApplicationServices
import Foundation

guard CommandLine.arguments.count > 1, let pid = pid_t(CommandLine.arguments[1]) else {
    exit(1)
}

func attribute(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    let result = AXUIElementCopyAttributeValue(element, name as CFString, &value)
    return result == .success ? value : nil
}

func stringAttribute(_ element: AXUIElement, _ name: String) -> String? {
    attribute(element, name) as? String
}

func children(_ element: AXUIElement) -> [AXUIElement] {
    attribute(element, "AXChildren") as? [AXUIElement] ?? []
}

func shortcut(_ item: AXUIElement) -> String {
    guard let char = stringAttribute(item, "AXMenuItemCmdChar"), !char.isEmpty else {
        return ""
    }
    let modifiers = (attribute(item, "AXMenuItemCmdModifiers") as? Int) ?? 0
    var prefix = ""
    if modifiers & 1 != 0 { prefix += "shift-" }
    if modifiers & 2 != 0 { prefix += "alt-" }
    if modifiers & 4 != 0 { prefix += "ctrl-" }
    if modifiers & 8 == 0 { prefix += "cmd-" }
    return prefix + char
}

func walk(_ menu: AXUIElement, path: String) {
    for item in children(menu) {
        guard let title = stringAttribute(item, "AXTitle"), !title.isEmpty else {
            continue
        }
        let submenu = children(item).first
        let submenuItems = submenu.map(children) ?? []
        let hasSubmenu = !submenuItems.isEmpty
        if hasSubmenu {
            print("\(path)\t\(title)\t")
            if let submenu {
                walk(submenu, path: path + " > " + title)
            }
        } else {
            print("\(path)\t\(title)\t\(shortcut(item))")
        }
    }
}

let app = AXUIElementCreateApplication(pid)
guard let menuBar = attribute(app, "AXMenuBar") else {
    exit(2)
}
for menuBarItem in children(menuBar as! AXUIElement) {
    guard let title = stringAttribute(menuBarItem, "AXTitle"), !title.isEmpty else {
        continue
    }
    if let submenu = children(menuBarItem).first {
        walk(submenu, path: title)
    }
}
