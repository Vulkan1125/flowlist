// Draw a Flowlist app icon at 1024×1024, or its Android adaptive foreground
// at 432 px.
//
// Usage:
//   swift scripts/make-icon.swift <output.png> [variant] [foreground]
//
// Variants: origami_f (default), plane, stack, folio, cascade, folded_ink,
// folded_paper, checklist.
//
// All eight marks share the warm paper, sand, coral and deep-ink palette.
// Everything is drawn with Core Graphics so the script has no dependency
// beyond the macOS SDK.

import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

typealias RGB = (CGFloat, CGFloat, CGFloat)

let paper: RGB = (0.969, 0.941, 0.894)
let sand: RGB = (0.878, 0.831, 0.753)
let coral: RGB = (0.925, 0.404, 0.310)
let ink: RGB = (0.094, 0.082, 0.073)
let inkTop: RGB = (0.165, 0.141, 0.122)
let paperTop: RGB = (0.984, 0.965, 0.929)
let paperBottom: RGB = (0.937, 0.894, 0.820)

let variants = [
    "origami_f", "plane", "stack", "folio",
    "cascade", "folded_ink", "folded_paper", "checklist",
]

let arguments = CommandLine.arguments
guard arguments.count >= 2 else {
    fputs("usage: make-icon.swift <output.png> [variant] [foreground]\n", stderr)
    exit(2)
}
let output = arguments[1]
let variant = arguments.count > 2 ? arguments[2].lowercased() : "origami_f"
let foregroundOnly = arguments.count > 3 && arguments[3].lowercased() == "foreground"
guard variants.contains(variant) else {
    fputs("unknown icon variant \(variant)\n", stderr)
    exit(2)
}

let space = CGColorSpaceCreateDeviceRGB()
let masterSide = 1024
let outputSide = foregroundOnly ? 432 : masterSide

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
    // Top-left coordinates.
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

/// Scale a mark drawn in top-left master coordinates around a pivot.
func scaled(_ context: CGContext, cx: CGFloat, cy: CGFloat, scale: CGFloat, _ draw: () -> Void) {
    context.saveGState()
    context.translateBy(x: 512, y: 512)
    context.scaleBy(x: scale, y: scale)
    context.translateBy(x: -cx, y: -(1024 - cy))
    draw()
    context.restoreGState()
}

func drawPlate(_ context: CGContext, variant: String) {
    let isPaper = variant == "folded_paper"
    let field = CGRect(x: 72, y: 72, width: 880, height: 880)
    let rounded = CGPath(roundedRect: field, cornerWidth: 200, cornerHeight: 200, transform: nil)
    context.saveGState()
    context.addPath(rounded)
    context.clip()

    let gradient = CGGradient(
        colorsSpace: space,
        colors: [
            color(isPaper ? paperTop : inkTop),
            color(isPaper ? paperBottom : ink),
        ] as CFArray,
        locations: [0, 1]
    )!
    context.drawLinearGradient(gradient, start: P(512, 72), end: P(512, 952), options: [])

    let glowColor: RGB = isPaper ? (1, 1, 1) : paper
    let glowAlpha: CGFloat = isPaper ? 0.45 : 0.08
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
        endRadius: isPaper ? 560 : 540,
        options: []
    )
    context.restoreGState()

    context.addPath(rounded)
    context.setStrokeColor(color(isPaper ? ink : paper, isPaper ? 0.10 : 0.07))
    context.setLineWidth(6)
    context.strokePath()
}

func drawOrigamiF(_ context: CGContext) {
    scaled(context, cx: 513, cy: 535, scale: 1.12) {
        polygon(
            context,
            [
                (306, 770), (306, 300), (720, 300), (684, 386),
                (392, 386), (392, 504), (648, 504), (648, 566),
                (476, 566), (476, 704), (614, 704), (574, 770),
            ],
            fill: color(paper),
            shadow: true
        )
        polygon(context, [(306, 770), (306, 300), (360, 340), (360, 728)], fill: color(sand))
        polygon(context, [(392, 386), (684, 386), (648, 432), (392, 432)], fill: color(coral))
    }
}

func drawPlane(_ context: CGContext) {
    scaled(context, cx: 535, cy: 494, scale: 1.12) {
        polygon(context, [(300, 368), (770, 300), (512, 520)], fill: color(paper), shadow: true)
        polygon(context, [(300, 368), (770, 300), (482, 462)], fill: color(paper))
        polygon(context, [(770, 300), (512, 520), (402, 692)], fill: color(sand))
        polygon(context, [(770, 300), (512, 520), (486, 464)], fill: color(coral))
    }
}

func drawCascade(_ context: CGContext) {
    scaled(context, cx: 512, cy: 512, scale: 1.06) {
        context.translateBy(x: 512, y: 512)
        context.rotate(by: -0.30)
        func bar(y: CGFloat, x0: CGFloat, length: CGFloat, fill: CGColor) {
            let rect = CGRect(x: x0, y: y - 46, width: length, height: 92)
            context.addPath(CGPath(roundedRect: rect, cornerWidth: 46, cornerHeight: 46, transform: nil))
            context.setFillColor(fill)
            context.fillPath()
        }
        bar(y: 150, x0: -310, length: 470, fill: color(paper))
        bar(y: 0, x0: -190, length: 430, fill: color(coral))
        bar(y: -150, x0: -70, length: 380, fill: color(paper))
    }
}

func drawFoldedCheck(_ context: CGContext, stroke: RGB) {
    let check = CGMutablePath()
    check.move(to: P(314, 452))
    check.addCurve(to: P(454, 610), control1: P(350, 512), control2: P(402, 574))
    check.addCurve(to: P(710, 368), control1: P(532, 528), control2: P(612, 444))
    context.setLineCap(.round)
    context.setLineJoin(.round)
    context.saveGState()
    context.translateBy(x: 14, y: -20)
    context.addPath(check)
    context.setStrokeColor(color(coral))
    context.setLineWidth(126)
    context.strokePath()
    context.restoreGState()
    context.addPath(check)
    context.setStrokeColor(color(stroke))
    context.setLineWidth(86)
    context.strokePath()
}

func drawChecklist(_ context: CGContext) {
    context.setLineCap(.round)
    context.setLineJoin(.round)
    context.setStrokeColor(color(paper))
    context.setLineWidth(80)
    let check = CGMutablePath()
    check.move(to: P(286, 388))
    check.addCurve(to: P(370, 472), control1: P(312, 420), control2: P(342, 452))
    check.addCurve(to: P(458, 356), control1: P(400, 438), control2: P(430, 396))
    context.addPath(check)
    context.strokePath()
    capsule(context, x: 534, top: 440, width: 244, height: 84, fill: color(paper))
    context.setFillColor(color(coral))
    let dot = P(300, 648)
    context.fillEllipse(in: CGRect(x: dot.x - 42, y: dot.y - 42, width: 84, height: 84))
    capsule(context, x: 534, top: 606, width: 210, height: 84, fill: color(paper))
}

func drawFolio(_ context: CGContext) {
    context.saveGState()
    context.translateBy(x: 512, y: 512)
    context.rotate(by: -0.055)
    let sheetRect = CGRect(x: -238, y: -300, width: 476, height: 600)
    let sheet = CGPath(roundedRect: sheetRect, cornerWidth: 54, cornerHeight: 54, transform: nil)
    context.saveGState()
    context.setShadow(
        offset: CGSize(width: 0, height: -18),
        blur: 42,
        color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.28)
    )
    let gradient = CGGradient(
        colorsSpace: space,
        colors: [
            CGColor(red: 0.988, green: 0.973, blue: 0.945, alpha: 1),
            CGColor(red: 0.945, green: 0.910, blue: 0.847, alpha: 1),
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
    context.setStrokeColor(color(coral))
    context.setLineWidth(54)
    context.setLineCap(.round)
    context.setLineJoin(.round)
    let check = CGMutablePath()
    check.move(to: CGPoint(x: -150, y: 120))
    check.addLine(to: CGPoint(x: -98, y: 68))
    check.addLine(to: CGPoint(x: -16, y: 164))
    context.addPath(check)
    context.strokePath()
    let lineInk = color(ink)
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

func drawStack(_ context: CGContext) {
    context.translateBy(x: 512, y: 512)
    func sheet(angle: CGFloat, dx: CGFloat, dy: CGFloat, width: CGFloat = 380, height: CGFloat = 490, radius: CGFloat = 46, fill: CGColor) {
        context.saveGState()
        context.translateBy(x: dx, y: dy)
        context.rotate(by: angle)
        let rect = CGRect(x: -width / 2, y: -height / 2, width: width, height: height)
        let path = CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil)
        context.setShadow(
            offset: CGSize(width: 0, height: -16),
            blur: 30,
            color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.25)
        )
        context.addPath(path)
        context.setFillColor(fill)
        context.fillPath()
        context.restoreGState()
        context.setShadow(offset: .zero, blur: 0, color: nil)
    }
    sheet(angle: 0.175, dx: -70, dy: 38, fill: color(coral))
    sheet(angle: 0.085, dx: -22, dy: 12, fill: color(sand))

    let width: CGFloat = 380
    let height: CGFloat = 490
    let corner: CGFloat = 46
    let cut: CGFloat = 80
    let frontAngle: CGFloat = -0.055
    let dx: CGFloat = 24
    let dy: CGFloat = -18

    context.saveGState()
    context.translateBy(x: dx, y: dy)
    context.rotate(by: frontAngle)

    let backingRect = CGRect(x: -width / 2 - 6, y: -height / 2 - 6, width: width + 12, height: height + 12)
    let backing = CGPath(roundedRect: backingRect, cornerWidth: corner, cornerHeight: corner, transform: nil)
    context.saveGState()
    context.setShadow(
        offset: CGSize(width: 0, height: -18),
        blur: 34,
        color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.32)
    )
    context.addPath(backing)
    context.setFillColor(color(coral))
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
    context.setFillColor(color(paper))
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
    context.setFillColor(color(sand))
    context.fillPath()
    context.restoreGState()
    context.move(to: a)
    context.addLine(to: c)
    context.addLine(to: b)
    context.setStrokeColor(color(ink, 0.08))
    context.setLineWidth(3)
    context.strokePath()
    context.restoreGState()
}

func drawArtwork(_ context: CGContext, variant: String) {
    switch variant {
    case "origami_f": drawOrigamiF(context)
    case "plane": drawPlane(context)
    case "stack": drawStack(context)
    case "folio": drawFolio(context)
    case "cascade": drawCascade(context)
    case "folded_ink": drawFoldedCheck(context, stroke: paper)
    case "folded_paper": drawFoldedCheck(context, stroke: ink)
    case "checklist": drawChecklist(context)
    default: fatalError("handled variant missing")
    }
}

let destination = makeContext(outputSide)
if foregroundOnly {
    // Full master canvas maps to 88% of the 108 dp adaptive-icon canvas so the
    // mark stays inside Android's 66 dp safe circle.
    let artwork = makeContext(masterSide)
    drawArtwork(artwork, variant: variant)
    let image = artwork.makeImage()!
    let inset = CGFloat(outputSide) * 0.06
    destination.interpolationQuality = .high
    destination.draw(
        image,
        in: CGRect(
            x: inset,
            y: inset,
            width: CGFloat(outputSide) - inset * 2,
            height: CGFloat(outputSide) - inset * 2
        )
    )
} else {
    drawPlate(destination, variant: variant)
    drawArtwork(destination, variant: variant)
}

guard let image = destination.makeImage() else {
    fatalError("could not render the icon")
}
let url = URL(fileURLWithPath: output)
guard
    let pngDestination = CGImageDestinationCreateWithURL(
        url as CFURL,
        UTType.png.identifier as CFString,
        1,
        nil
    )
else {
    fatalError("could not create \(output)")
}
CGImageDestinationAddImage(pngDestination, image, nil)
guard CGImageDestinationFinalize(pngDestination) else {
    fatalError("could not write \(output)")
}
