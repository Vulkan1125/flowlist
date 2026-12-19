// Draw a Flowlist icon shape on a palette plate.
//
// Usage:
//   swift scripts/make-icon.swift <output.png> <shape> <palette> [mode]
//
// Shapes: origami_f, plane, stack, folio, cascade, folded, checklist, fan
// Palettes: paper, ink, terracotta, slate, sage, amber, plum, graphite
// Modes: master (1024 full icon, default), foreground (432 Android adaptive
//        foreground), mac (512 transparent artwork for Dock compositing),
//        background (512 plate only), play (512 full-bleed Google Play icon).
//
// All maths uses a 1024 px top-left origin; modes scale or inset as needed.
// Everything is drawn with Core Graphics for zero extra dependencies.

import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

typealias RGB = (CGFloat, CGFloat, CGFloat)

func hex(_ value: UInt32) -> RGB {
    (
        CGFloat((value >> 16) & 0xFF) / 255.0,
        CGFloat((value >> 8) & 0xFF) / 255.0,
        CGFloat(value & 0xFF) / 255.0
    )
}

let paperColor = hex(0xF7F0E4)
let sandColor = hex(0xE0D4C0)
let sheetColor = hex(0xFBF6EC)
let sheetMid = hex(0xE0D4C0)
let detailInk = hex(0x241E19)
let coralColor = hex(0xEC674F)

struct Plate {
    let key: String
    let top: RGB
    let bottom: RGB
    let light: Bool
}

let plates: [String: Plate] = [
    "paper": Plate(key: "paper", top: hex(0xEFE3D2), bottom: hex(0xDCCBB3), light: true),
    "ink": Plate(key: "ink", top: hex(0x2A241F), bottom: hex(0x181513), light: false),
    "terracotta": Plate(key: "terracotta", top: hex(0xC05A45), bottom: hex(0x9D4637), light: false),
    // Classic Flowlist blue, used by the Original icon and blue themes.
    "slate": Plate(key: "slate", top: hex(0x3D82CC), bottom: hex(0x21599E), light: false),
    "sage": Plate(key: "sage", top: hex(0x50856A), bottom: hex(0x3B6650), light: false),
    "amber": Plate(key: "amber", top: hex(0xC57A35), bottom: hex(0x9F5F24), light: false),
    "plum": Plate(key: "plum", top: hex(0x735D9E), bottom: hex(0x57437F), light: false),
    "graphite": Plate(key: "graphite", top: hex(0x45413D), bottom: hex(0x2E2B28), light: false),
]

struct Art {
    let primary: RGB
    let secondary: RGB
    let accent: RGB
}

func art(for palette: String) -> Art? {
    switch palette {
    case "paper":
        return Art(primary: detailInk, secondary: hex(0xB3A087), accent: hex(0xDC4C3E))
    case "ink":
        return Art(primary: paperColor, secondary: sandColor, accent: coralColor)
    case "terracotta":
        return Art(primary: paperColor, secondary: sandColor, accent: detailInk)
    case "slate":
        return Art(primary: paperColor, secondary: sandColor, accent: hex(0xF07A62))
    case "sage":
        return Art(primary: paperColor, secondary: sandColor, accent: hex(0xF07A62))
    case "amber":
        return Art(primary: paperColor, secondary: sandColor, accent: detailInk)
    case "plum":
        return Art(primary: paperColor, secondary: sandColor, accent: hex(0xF07A62))
    case "graphite":
        return Art(primary: paperColor, secondary: sandColor, accent: coralColor)
    default:
        return nil
    }
}

let shapes = ["origami_f", "plane", "stack", "fan", "folio", "cascade", "folded", "checklist", "original"]

let arguments = CommandLine.arguments
guard arguments.count >= 4 else {
    fputs("usage: make-icon.swift <output.png> <shape|background> <palette> [mode]\n", stderr)
    exit(2)
}
let output = arguments[1]
let shape = arguments[2].lowercased()
let paletteKey = arguments[3].lowercased()
let mode = arguments.count > 4 ? arguments[4].lowercased() : "master"
guard let plate = plates[paletteKey], let tokens = art(for: paletteKey) else {
    fputs("unknown or invalid palette \(paletteKey)\n", stderr)
    exit(2)
}
guard shape == "background" || shapes.contains(shape) else {
    fputs("unknown shape \(shape)\n", stderr)
    exit(2)
}

let space = CGColorSpaceCreateDeviceRGB()
func makeContext(_ side: Int) -> CGContext {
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
    return context
}

func color(_ value: RGB, _ alpha: CGFloat = 1) -> CGColor {
    CGColor(red: value.0, green: value.1, blue: value.2, alpha: alpha)
}

/// Master artwork coordinates use a top-left origin in a 1024 px square.
func P(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
    CGPoint(x: x, y: 1024 - y)
}

func roundedRect(_ x: CGFloat, _ y: CGFloat, _ width: CGFloat, _ height: CGFloat, _ radius: CGFloat) -> CGPath {
    CGPath(
        roundedRect: CGRect(x: x, y: 1024 - y - height, width: width, height: height),
        cornerWidth: radius,
        cornerHeight: radius,
        transform: nil
    )
}

func capsule(_ context: CGContext, x: CGFloat, top: CGFloat, width: CGFloat, height: CGFloat, fill: CGColor) {
    context.addPath(roundedRect(x, top, width, height, height / 2))
    context.setFillColor(fill)
    context.fillPath()
}

func polygon(_ context: CGContext, _ points: [(CGFloat, CGFloat)], fill: CGColor, shadow: Bool = false) {
    let path = CGMutablePath()
    path.move(to: P(points[0].0, points[0].1))
    for point in points.dropFirst() {
        path.addLine(to: P(point.0, point.1))
    }
    path.closeSubpath()
    if shadow {
        context.saveGState()
        context.setShadow(
            offset: CGSize(width: 0, height: -16),
            blur: 32,
            color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.32)
        )
        context.addPath(path)
        context.setFillColor(fill)
        context.fillPath()
        context.restoreGState()
    } else {
        context.addPath(path)
        context.setFillColor(fill)
        context.fillPath()
    }
}

func scaled(_ context: CGContext, cx: CGFloat, cy: CGFloat, scale: CGFloat, _ draw: () -> Void) {
    context.saveGState()
    context.translateBy(x: 512, y: 512)
    context.scaleBy(x: scale, y: scale)
    context.translateBy(x: -cx, y: -(1024 - cy))
    draw()
    context.restoreGState()
}

func drawPlate(_ context: CGContext) {
    let field = CGRect(x: 72, y: 72, width: 880, height: 880)
    let rounded = CGPath(roundedRect: field, cornerWidth: 200, cornerHeight: 200, transform: nil)
    context.saveGState()
    context.addPath(rounded)
    context.clip()

    let gradient = CGGradient(
        colorsSpace: space,
        colors: [color(plate.top), color(plate.bottom)] as CFArray,
        locations: [0, 1]
    )!
    context.drawLinearGradient(gradient, start: P(512, 72), end: P(512, 952), options: [])

    let glowColor: RGB = plate.light ? (1, 1, 1) : paperColor
    let glowAlpha: CGFloat = plate.light ? 0.35 : 0.08
    let glow = CGGradient(
        colorsSpace: space,
        colors: [color(glowColor, glowAlpha), color(glowColor, 0)] as CFArray,
        locations: [0, 1]
    )!
    context.drawRadialGradient(
        glow,
        startCenter: P(300, 240),
        startRadius: 0,
        endCenter: P(300, 240),
        endRadius: plate.light ? 560 : 540,
        options: []
    )
    context.restoreGState()

    context.addPath(rounded)
    context.setStrokeColor(color(plate.light ? detailInk : paperColor, plate.light ? 0.12 : 0.07))
    context.setLineWidth(6)
    context.strokePath()
}

func drawOrigamiF(_ context: CGContext, _ t: Art) {
    scaled(context, cx: 513, cy: 535, scale: 1.12) {
        polygon(
            context,
            [
                (306, 770), (306, 300), (720, 300), (684, 386),
                (392, 386), (392, 504), (648, 504), (648, 566),
                (476, 566), (476, 704), (614, 704), (574, 770),
            ],
            fill: color(t.primary),
            shadow: true
        )
        polygon(context, [(306, 770), (306, 300), (360, 340), (360, 728)], fill: color(t.secondary))
        polygon(context, [(392, 386), (684, 386), (648, 432), (392, 432)], fill: color(t.accent))
    }
}

func drawPlane(_ context: CGContext, _ t: Art) {
    scaled(context, cx: 535, cy: 494, scale: 1.12) {
        polygon(context, [(300, 368), (770, 300), (512, 520)], fill: color(t.primary), shadow: true)
        polygon(context, [(300, 368), (770, 300), (482, 462)], fill: color(t.primary))
        polygon(context, [(770, 300), (512, 520), (402, 692)], fill: color(t.secondary))
        polygon(context, [(770, 300), (512, 520), (486, 464)], fill: color(t.accent))
    }
}

func drawCascade(_ context: CGContext, _ t: Art) {
    scaled(context, cx: 512, cy: 512, scale: 1.06) {
        context.translateBy(x: 512, y: 512)
        context.rotate(by: -0.30)
        func bar(y: CGFloat, x0: CGFloat, length: CGFloat, fill: CGColor) {
            let rect = CGRect(x: x0, y: y - 46, width: length, height: 92)
            context.addPath(CGPath(roundedRect: rect, cornerWidth: 46, cornerHeight: 46, transform: nil))
            context.setFillColor(fill)
            context.fillPath()
        }
        bar(y: 150, x0: -310, length: 470, fill: color(t.primary))
        bar(y: 0, x0: -190, length: 430, fill: color(t.accent))
        bar(y: -150, x0: -70, length: 380, fill: color(t.primary))
    }
}

func drawFolded(_ context: CGContext, _ t: Art) {
    let check = CGMutablePath()
    check.move(to: P(314, 452))
    check.addCurve(to: P(454, 610), control1: P(350, 512), control2: P(402, 574))
    check.addCurve(to: P(710, 368), control1: P(532, 528), control2: P(612, 444))
    context.setLineCap(.round)
    context.setLineJoin(.round)
    context.saveGState()
    context.translateBy(x: 14, y: -20)
    context.addPath(check)
    context.setStrokeColor(color(t.accent))
    context.setLineWidth(126)
    context.strokePath()
    context.restoreGState()
    context.addPath(check)
    context.setStrokeColor(color(t.primary))
    context.setLineWidth(86)
    context.strokePath()
}

func drawChecklist(_ context: CGContext, _ t: Art) {
    context.setLineCap(.round)
    context.setLineJoin(.round)
    context.setStrokeColor(color(t.primary))
    context.setLineWidth(80)
    let check = CGMutablePath()
    check.move(to: P(286, 388))
    check.addCurve(to: P(370, 472), control1: P(312, 420), control2: P(342, 452))
    check.addCurve(to: P(458, 356), control1: P(400, 438), control2: P(430, 396))
    context.addPath(check)
    context.strokePath()
    capsule(context, x: 534, top: 440, width: 244, height: 84, fill: color(t.primary))
    context.setFillColor(color(t.accent))
    let dot = P(300, 648)
    context.fillEllipse(in: CGRect(x: dot.x - 42, y: dot.y - 42, width: 84, height: 84))
    capsule(context, x: 534, top: 606, width: 210, height: 84, fill: color(t.primary))
}

func drawFolio(_ context: CGContext, _ t: Art) {
    context.saveGState()
    context.translateBy(x: 512, y: 512)
    context.rotate(by: -0.055)
    let sheetRect = CGRect(x: -238, y: -300, width: 476, height: 600)
    let sheet = CGPath(roundedRect: sheetRect, cornerWidth: 54, cornerHeight: 54, transform: nil)
    context.saveGState()
    context.setShadow(
        offset: CGSize(width: 0, height: -18),
        blur: 42,
        color: CGColor(red: 0, green: 0, blue: 0, alpha: t.primary == detailInk ? 0.26 : 0.28)
    )
    let gradient = CGGradient(
        colorsSpace: space,
        colors: [
            CGColor(red: 0.992, green: 0.976, blue: 0.945, alpha: 1),
            CGColor(red: 0.941, green: 0.906, blue: 0.843, alpha: 1),
        ] as CFArray,
        locations: [0, 1]
    )!
    context.addPath(sheet)
    context.clip()
    context.drawLinearGradient(
        gradient,
        start: CGPoint(x: 0, y: 300),
        end: CGPoint(x: 0, y: -300),
        options: []
    )
    context.restoreGState()
    context.restoreGState()

    context.saveGState()
    context.translateBy(x: 512, y: 512)
    context.rotate(by: -0.055)
    context.setStrokeColor(color(t.accent))
    context.setLineWidth(54)
    context.setLineCap(.round)
    context.setLineJoin(.round)
    let check = CGMutablePath()
    check.move(to: CGPoint(x: -150, y: 120))
    check.addLine(to: CGPoint(x: -98, y: 68))
    check.addLine(to: CGPoint(x: -16, y: 164))
    context.addPath(check)
    context.strokePath()
    let lineInk = color(detailInk)
    func bar(_ x: CGFloat, _ y: CGFloat, _ width: CGFloat) {
        let rect = CGRect(x: x, y: y, width: width, height: 32)
        context.addPath(CGPath(roundedRect: rect, cornerWidth: 16, cornerHeight: 16, transform: nil))
        context.setFillColor(lineInk)
        context.fillPath()
    }
    bar(30, 118, 160)
    bar(30, 30, 142)
    bar(-158, -88, 320)
    bar(-158, -162, 230)
    context.restoreGState()
}

func drawStack(_ context: CGContext, _ t: Art) {
    context.translateBy(x: 512, y: 512)
    func sheet(angle: CGFloat, dx: CGFloat, dy: CGFloat, fill: CGColor) {
        context.saveGState()
        context.translateBy(x: dx, y: dy)
        context.rotate(by: angle)
        let rect = CGRect(x: -190, y: -245, width: 380, height: 490)
        let path = CGPath(roundedRect: rect, cornerWidth: 46, cornerHeight: 46, transform: nil)
        context.setShadow(
            offset: CGSize(width: 0, height: -16),
            blur: 30,
            color: CGColor(red: 0, green: 0, blue: 0, alpha: t.primary == detailInk ? 0.30 : 0.25)
        )
        context.addPath(path)
        context.setFillColor(fill)
        context.fillPath()
        context.restoreGState()
        context.setShadow(offset: .zero, blur: 0, color: nil)
    }
    sheet(angle: 0.175, dx: -70, dy: 38, fill: color(t.accent))
    sheet(angle: 0.085, dx: -22, dy: 12, fill: color(sheetMid))

    let width: CGFloat = 380
    let height: CGFloat = 490
    let corner: CGFloat = 46
    let cut: CGFloat = 80
    let dx: CGFloat = 24
    let dy: CGFloat = -18

    context.saveGState()
    context.translateBy(x: dx, y: dy)
    context.rotate(by: -0.055)

    let backingRect = CGRect(x: -width / 2 - 6, y: -height / 2 - 6, width: width + 12, height: height + 12)
    let backing = CGPath(roundedRect: backingRect, cornerWidth: corner, cornerHeight: corner, transform: nil)
    context.saveGState()
    context.setShadow(
        offset: CGSize(width: 0, height: -18),
        blur: 34,
        color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.30)
    )
    context.addPath(backing)
    context.setFillColor(color(t.accent))
    context.fillPath()
    context.restoreGState()

    let left = -width / 2, right = width / 2, bottom = -height / 2, top = height / 2
    let page = CGMutablePath()
    page.move(to: CGPoint(x: left + corner, y: bottom))
    page.addLine(to: CGPoint(x: right - corner, y: bottom))
    page.addQuadCurve(to: CGPoint(x: right, y: bottom + corner), control: CGPoint(x: right, y: bottom))
    page.addLine(to: CGPoint(x: right, y: top - cut))
    page.addLine(to: CGPoint(x: right - cut, y: top))
    page.addLine(to: CGPoint(x: left + corner, y: top))
    page.addQuadCurve(to: CGPoint(x: left, y: top - corner), control: CGPoint(x: left, y: top))
    page.addLine(to: CGPoint(x: left, y: bottom + corner))
    page.addQuadCurve(to: CGPoint(x: left + corner, y: bottom), control: CGPoint(x: left, y: bottom))
    page.closeSubpath()
    context.addPath(page)
    context.setShadow(
        offset: CGSize(width: 0, height: -14),
        blur: 26,
        color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.20)
    )
    context.setFillColor(color(sheetColor))
    context.fillPath()
    context.setShadow(offset: .zero, blur: 0, color: nil)

    let a = CGPoint(x: right, y: top - cut)
    let b = CGPoint(x: right - cut, y: top)
    let c = CGPoint(x: right - cut, y: top - cut)
    let flap = CGMutablePath()
    flap.move(to: a)
    flap.addLine(to: b)
    flap.addLine(to: c)
    flap.closeSubpath()
    context.saveGState()
    context.setShadow(
        offset: CGSize(width: -4, height: -6),
        blur: 12,
        color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.25)
    )
    context.addPath(flap)
    context.setFillColor(color(sheetMid))
    context.fillPath()
    context.restoreGState()
    context.move(to: a)
    context.addLine(to: c)
    context.addLine(to: b)
    context.setStrokeColor(color(detailInk, 0.08))
    context.setLineWidth(3)
    context.strokePath()
    context.restoreGState()
}

func drawFan(_ context: CGContext, _ t: Art) {
    let pivot = P(512, 684)
    let radius: CGFloat = 392
    let count = 5
    let total: CGFloat = .pi * 0.72
    let start = CGFloat.pi / 2 + total / 2
    let step = total / CGFloat(count)
    let gap = 0.018
    let panelColors = [t.primary, t.secondary, t.accent, t.secondary, t.primary]
    for index in 0..<count {
        let a0 = start - CGFloat(index) * step - step / 2 + gap
        let a1 = start - CGFloat(index) * step + step / 2 - gap
        let wedge = CGMutablePath()
        wedge.move(to: pivot)
        wedge.addLine(to: CGPoint(x: pivot.x + cos(a0) * radius, y: pivot.y + sin(a0) * radius))
        wedge.addArc(center: pivot, radius: radius, startAngle: a0, endAngle: a1, clockwise: false)
        wedge.addLine(to: pivot)
        wedge.closeSubpath()
        context.addPath(wedge)
        context.setFillColor(color(panelColors[index]))
        context.fillPath()
    }
    let cap = P(512, 684)
    context.setFillColor(color(t.primary))
    context.fillEllipse(in: CGRect(x: cap.x - 42, y: cap.y - 42, width: 84, height: 84))
    context.setFillColor(color(t.accent))
    context.fillEllipse(in: CGRect(x: cap.x - 22, y: cap.y - 22, width: 44, height: 44))
}

/// The classic Flowlist checklist: three white rings, checkmarks and bars.
/// Uses the original 1024 coordinates (Core Graphics bottom-left origin).
func drawOriginal(_ context: CGContext, _ t: Art) {
    context.saveGState()
    context.setStrokeColor(color(t.primary, 0.9))
    context.setFillColor(color(t.primary, 0.92))
    for index in 0..<3 {
        let y = 700 - CGFloat(index) * 170
        let center = CGPoint(x: 300, y: y)
        context.setLineWidth(26)
        context.addArc(
            center: center,
            radius: 62,
            startAngle: 0,
            endAngle: .pi * 2,
            clockwise: false
        )
        context.strokePath()
        context.setLineWidth(28)
        context.setLineCap(.round)
        context.setLineJoin(.round)
        context.move(to: CGPoint(x: center.x - 32, y: center.y - 2))
        context.addLine(to: CGPoint(x: center.x - 8, y: center.y - 28))
        context.addLine(to: CGPoint(x: center.x + 38, y: center.y + 22))
        context.strokePath()
        let width: CGFloat = index == 2 ? 300 : 340
        let bar = CGRect(x: 420, y: y - 27, width: width, height: 54)
        context.addPath(
            CGPath(
                roundedRect: bar,
                cornerWidth: 27,
                cornerHeight: 27,
                transform: nil
            )
        )
        context.fillPath()
    }
    context.restoreGState()
}

func drawArtwork(_ context: CGContext, shape: String) {
    switch shape {
    case "origami_f": drawOrigamiF(context, tokens)
    case "plane": drawPlane(context, tokens)
    case "stack": drawStack(context, tokens)
    case "folio": drawFolio(context, tokens)
    case "cascade": drawCascade(context, tokens)
    case "folded": drawFolded(context, tokens)
    case "checklist": drawChecklist(context, tokens)
    case "fan": drawFan(context, tokens)
    case "original": drawOriginal(context, tokens)
    default: fatalError("handled shape missing")
    }
}

let masterSide = 1024
func writePNG(_ image: CGImage, to path: String) {
    let url = URL(fileURLWithPath: path)
    guard
        let destination = CGImageDestinationCreateWithURL(
            url as CFURL,
            UTType.png.identifier as CFString,
            1,
            nil
        )
    else {
        fatalError("could not create \(path)")
    }
    CGImageDestinationAddImage(destination, image, nil)
    guard CGImageDestinationFinalize(destination) else {
        fatalError("could not write \(path)")
    }
}

switch mode {
case "background":
    let out = makeContext(512)
    out.scaleBy(x: 0.5, y: 0.5)
    drawPlate(out)
    writePNG(out.makeImage()!, to: output)
case "mac":
    let out = makeContext(512)
    out.scaleBy(x: 0.5, y: 0.5)
    drawArtwork(out, shape: shape)
    writePNG(out.makeImage()!, to: output)
case "foreground":
    let artwork = makeContext(masterSide)
    drawArtwork(artwork, shape: shape)
    let out = makeContext(432)
    let inset: CGFloat = 432 * 0.06
    out.interpolationQuality = .high
    out.draw(
        artwork.makeImage()!,
        in: CGRect(x: inset, y: inset, width: 432 - inset * 2, height: 432 - inset * 2)
    )
    writePNG(out.makeImage()!, to: output)
case "master":
    let out = makeContext(masterSide)
    drawPlate(out)
    drawArtwork(out, shape: shape)
    writePNG(out.makeImage()!, to: output)
case "play":
    // Google Play asks for a full square (it applies the rounded corners and
    // shadow itself), so paint the gradient edge to edge and scale the
    // artwork up to sit comfortably inside the store icon mask.
    let side = 512
    let out = makeContext(side)
    let gradient = CGGradient(
        colorsSpace: space,
        colors: [color(plate.top), color(plate.bottom)] as CFArray,
        locations: [0, 1]
    )!
    out.drawLinearGradient(
        gradient,
        start: CGPoint(x: 0, y: CGFloat(side)),
        end: CGPoint(x: 0, y: 0),
        options: []
    )
    let glowColor: RGB = plate.light ? (1, 1, 1) : paperColor
    let glowAlpha: CGFloat = plate.light ? 0.35 : 0.08
    let glow = CGGradient(
        colorsSpace: space,
        colors: [color(glowColor, glowAlpha), color(glowColor, 0)] as CFArray,
        locations: [0, 1]
    )!
    out.drawRadialGradient(
        glow,
        startCenter: CGPoint(x: 150, y: 390),
        startRadius: 0,
        endCenter: CGPoint(x: 150, y: 390),
        endRadius: 280,
        options: []
    )
    let scale: CGFloat = 0.5 * 1.17
    out.translateBy(x: CGFloat(side) / 2 - 512 * scale, y: CGFloat(side) / 2 - 512 * scale)
    out.scaleBy(x: scale, y: scale)
    drawArtwork(out, shape: shape)
    writePNG(out.makeImage()!, to: output)
default:
    fputs("unknown mode \(mode)\n", stderr)
    exit(2)
}
