// Draw the Flowlist app icon at 1024×1024 (or the 432 px Android adaptive
// foreground when asked for `foreground`).
//
// Usage:
//   swift scripts/make-icon.swift <output.png> [ink|red|blue|green|orange|purple|graphite|foreground]
//
// The mark is one flowing checklist: a checkmark sweeps into the first list
// line, with a bullet and a second flowing line beneath it. The signature ink
// tile uses warm paper strokes and a coral bullet; the five colour plates use
// paper strokes and a paper bullet so the artwork reads on every background.
// Everything is drawn with Core Graphics so the script has no dependency
// beyond the macOS SDK.

import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

struct Palette {
    let top: (CGFloat, CGFloat, CGFloat)
    let bottom: (CGFloat, CGFloat, CGFloat)
    let paper: (CGFloat, CGFloat, CGFloat)
    let accent: (CGFloat, CGFloat, CGFloat)
    let glow: CGFloat
}

let paper: (CGFloat, CGFloat, CGFloat) = (0.969, 0.941, 0.894)
let coral: (CGFloat, CGFloat, CGFloat) = (0.925, 0.404, 0.310)

let palettes: [String: Palette] = [
    "ink": Palette(
        top: (0.184, 0.157, 0.137),
        bottom: (0.094, 0.082, 0.073),
        paper: paper,
        accent: coral,
        glow: 0.10
    ),
    "red": Palette(
        top: (0.800, 0.365, 0.286),
        bottom: (0.706, 0.286, 0.216),
        paper: paper,
        accent: paper,
        glow: 0.06
    ),
    "blue": Palette(
        top: (0.294, 0.494, 0.686),
        bottom: (0.231, 0.408, 0.573),
        paper: paper,
        accent: paper,
        glow: 0.06
    ),
    "green": Palette(
        top: (0.314, 0.522, 0.392),
        bottom: (0.243, 0.424, 0.318),
        paper: paper,
        accent: paper,
        glow: 0.06
    ),
    "orange": Palette(
        top: (0.800, 0.494, 0.247),
        bottom: (0.714, 0.408, 0.180),
        paper: paper,
        accent: paper,
        glow: 0.06
    ),
    "purple": Palette(
        top: (0.463, 0.380, 0.659),
        bottom: (0.376, 0.298, 0.553),
        paper: paper,
        accent: paper,
        glow: 0.06
    ),
]

let output = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "icon.png"
let requested = CommandLine.arguments.count > 2 ? CommandLine.arguments[2].lowercased() : "ink"
let variant = requested == "graphite" ? "ink" : requested
let isForeground = variant == "foreground"

guard isForeground || palettes[variant] != nil else {
    fputs("unknown icon variant \(requested)\n", stderr)
    exit(2)
}

let side = isForeground ? 432 : 1024
let space = CGColorSpaceCreateDeviceRGB()
guard
    let context = CGContext(
        data: nil,
        width: side,
        height: side,
        bitsPerComponent: 8,
        bytesPerRow: 0,
        space: space,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
    )
else {
    fatalError("could not create the icon context")
}

context.setAllowsAntialiasing(true)
context.setShouldAntialias(true)

func color(_ value: (CGFloat, CGFloat, CGFloat), _ alpha: CGFloat = 1) -> CGColor {
    CGColor(red: value.0, green: value.1, blue: value.2, alpha: alpha)
}

/// Master artwork coordinates use a top-left origin inside a 1024 px square.
func P(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
    if isForeground {
        // Fit the glyph inside Android's 66 dp adaptive-icon safe circle: the
        // full master canvas maps to 108 dp, scaled 0.90 and centred.
        let scale = (CGFloat(side) / 1024.0) * 0.90
        return CGPoint(
            x: CGFloat(side) / 2.0 + (x - 512.0) * scale,
            y: CGFloat(side) / 2.0 - (y - 512.0) * scale
        )
    }
    return CGPoint(x: x, y: CGFloat(side) - y)
}

if isForeground {
    // Transparent layer for Android's adaptive icon; the launcher supplies
    // the colour plate behind it.
    context.setStrokeColor(color(paper))
    context.setFillColor(color(paper))
} else {
    let palette = palettes[variant]!

    // Rounded plate with a quiet vertical wash and a soft paper light.
    let field = CGRect(x: 72, y: 72, width: 880, height: 880)
    let rounded = CGPath(
        roundedRect: field,
        cornerWidth: 200,
        cornerHeight: 200,
        transform: nil
    )
    context.saveGState()
    context.addPath(rounded)
    context.clip()
    let gradient = CGGradient(
        colorsSpace: space,
        colors: [color(palette.top), color(palette.bottom)] as CFArray,
        locations: [0, 1]
    )!
    context.drawLinearGradient(
        gradient,
        start: P(512, 72),
        end: P(512, 952),
        options: []
    )
    let glow = CGGradient(
        colorsSpace: space,
        colors: [color(palette.paper, palette.glow), color(palette.paper, 0)] as CFArray,
        locations: [0, 1]
    )!
    context.drawRadialGradient(
        glow,
        startCenter: P(300, 230),
        startRadius: 0,
        endCenter: P(300, 230),
        endRadius: 560,
        options: []
    )
    context.restoreGState()
    context.addPath(rounded)
    context.setStrokeColor(CGColor(red: 1, green: 0.95, blue: 0.88, alpha: 0.07))
    context.setLineWidth(6)
    context.strokePath()

    context.setStrokeColor(color(palette.paper))
    context.setFillColor(color(palette.accent))
}

let scale = isForeground ? (CGFloat(side) / 1024.0) * 0.90 : 1.0
let dx: CGFloat = -28
let dy: CGFloat = 8
let row2dy: CGFloat = 22

// Check mark sweeping up into the first flowing list line.
context.setLineWidth(90 * scale)
context.setLineCap(.round)
context.setLineJoin(.round)
let flow = CGMutablePath()
flow.move(to: P(304 + dx, 374 + dy))
flow.addCurve(
    to: P(414 + dx, 512 + dy),
    control1: P(328 + dx, 434 + dy),
    control2: P(372 + dx, 486 + dy)
)
flow.addCurve(
    to: P(592 + dx, 350 + dy),
    control1: P(466 + dx, 452 + dy),
    control2: P(526 + dx, 360 + dy)
)
flow.addCurve(
    to: P(778 + dx, 366 + dy),
    control1: P(656 + dx, 340 + dy),
    control2: P(730 + dx, 336 + dy)
)
context.addPath(flow)
context.strokePath()

if isForeground {
    // Keep the bullet a knock-out of the foreground layer's single colour so
    // it stays legible on all six Android colour plates.
    context.setFillColor(color(paper))
}
let dotCenter = P(312 + dx, 622 + dy + row2dy)
let dotRadius = 46 * scale
context.fillEllipse(
    in: CGRect(
        x: dotCenter.x - dotRadius,
        y: dotCenter.y - dotRadius,
        width: dotRadius * 2,
        height: dotRadius * 2
    )
)

// Second list item: a gently flowing line after the bullet.
let row = CGMutablePath()
row.move(to: P(452 + dx, 620 + dy + row2dy))
row.addCurve(
    to: P(612 + dx, 610 + dy + row2dy),
    control1: P(510 + dx, 598 + dy + row2dy),
    control2: P(560 + dx, 594 + dy + row2dy)
)
row.addCurve(
    to: P(772 + dx, 590 + dy + row2dy),
    control1: P(670 + dx, 624 + dy + row2dy),
    control2: P(734 + dx, 628 + dy + row2dy)
)
context.addPath(row)
context.strokePath()

guard let image = context.makeImage() else {
    fatalError("could not render the icon")
}
let url = URL(fileURLWithPath: output)
guard
    let destination = CGImageDestinationCreateWithURL(
        url as CFURL,
        UTType.png.identifier as CFString,
        1,
        nil
    )
else {
    fatalError("could not create \(output)")
}
CGImageDestinationAddImage(destination, image, nil)
guard CGImageDestinationFinalize(destination) else {
    fatalError("could not write \(output)")
}
