// Make a Windows-specific 1024px icon: trim the transparent canvas around the
// artwork, then scale it back up to leave only a small breathing margin.
//
// macOS icons intentionally sit inside a larger transparent canvas; Windows
// tiles and the taskbar expect the artwork to fill more of the icon.
//
// Usage: swift scripts/make-windows-icon.swift <source.png> <output.png>

import AppKit

let arguments = CommandLine.arguments
guard arguments.count == 3 else {
    fputs("usage: make-windows-icon.swift <source.png> <output.png>\n", stderr)
    exit(2)
}

guard let image = NSImage(contentsOfFile: arguments[1]),
      let rep = NSBitmapImageRep(data: image.tiffRepresentation!)
else {
    fputs("could not read \(arguments[1])\n", stderr)
    exit(1)
}

let width = rep.pixelsWide
let height = rep.pixelsHigh
var minX = width
var minY = height
var maxX = -1
var maxY = -1
for y in 0..<height {
    for x in 0..<width {
        if let color = rep.colorAt(x: x, y: y), color.alphaComponent > 0.02 {
            if x < minX { minX = x }
            if x > maxX { maxX = x }
            if y < minY { minY = y }
            if y > maxY { maxY = y }
        }
    }
}
if maxX < minX || maxY < minY {
    minX = 0
    minY = 0
    maxX = width - 1
    maxY = height - 1
}

let artWidth = maxX - minX + 1
let artHeight = maxY - minY + 1
let canvasSize = 1024.0
let fill = canvasSize * 0.96
let target = NSRect(x: (canvasSize - fill) / 2.0,
                    y: (canvasSize - fill) / 2.0,
                    width: fill,
                    height: fill)
let source = NSRect(x: minX, y: minY, width: artWidth, height: artHeight)

let canvas = NSImage(size: NSSize(width: canvasSize, height: canvasSize))
canvas.lockFocus()
NSGraphicsContext.current?.imageInterpolation = .high
image.draw(in: target, from: source, operation: .sourceOver, fraction: 1.0)
canvas.unlockFocus()

guard let tiff = canvas.tiffRepresentation,
      let outputRep = NSBitmapImageRep(data: tiff),
      let png = outputRep.representation(using: .png, properties: [:])
else {
    fputs("could not render the Windows icon\n", stderr)
    exit(1)
}
try png.write(to: URL(fileURLWithPath: arguments[2]))
print("wrote \(arguments[2]) from \(artWidth)x\(artHeight) artwork")
