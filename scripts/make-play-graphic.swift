import CoreGraphics
import CoreText
import Foundation
import ImageIO
import UniformTypeIdentifiers

// Draw the 1024x500 Google Play feature graphic from the store icon and the
// app's bundled Manrope font.
//
// Usage: swift scripts/make-play-graphic.swift <icon-512.png> <output.png> <manrope.ttf>
//
// The output is a 24-bit sRGB PNG with no alpha channel, as Play requires.
// All key content (icon, wordmark, tagline) stays inside the centre of the
// canvas so it survives Play's preview crops.
let args = CommandLine.arguments
guard args.count >= 4 else {
    fputs("usage: make-play-graphic.swift <icon.png> <output.png> <manrope.ttf>\n", stderr)
    exit(2)
}
let iconPath = args[1]
let outputPath = args[2]
let fontPath = args[3]

var fontError: Unmanaged<CFError>?
CTFontManagerRegisterFontsForURL(URL(fileURLWithPath: fontPath) as CFURL, .process, &fontError)

let width = 1024
let height = 500
let space = CGColorSpaceCreateDeviceRGB()
guard let context = CGContext(
    data: nil,
    width: width,
    height: height,
    bitsPerComponent: 8,
    bytesPerRow: 0,
    space: space,
    bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue
) else {
    fatalError("could not create context")
}
context.setAllowsAntialiasing(true)
context.setShouldAntialias(true)
context.interpolationQuality = .high

typealias RGB = (CGFloat, CGFloat, CGFloat)
func rgb(_ hex: UInt32) -> RGB {
    (
        CGFloat((hex >> 16) & 0xFF) / 255.0,
        CGFloat((hex >> 8) & 0xFF) / 255.0,
        CGFloat(hex & 0xFF) / 255.0
    )
}
func color(_ c: RGB, _ alpha: CGFloat = 1) -> CGColor {
    CGColor(red: c.0, green: c.1, blue: c.2, alpha: alpha)
}

let slateTop = rgb(0x3E83CD)
let slateBottom = rgb(0x1F569B)
let paper = rgb(0xFBF6EC)
let sand = rgb(0xEFE3D2)
let coral = rgb(0xF6AD9D)

// Background: full-bleed Slate gradient with a soft glow and edge accents.
let background = CGGradient(
    colorsSpace: space,
    colors: [color(slateTop), color(slateBottom)] as CFArray,
    locations: [0, 1]
)!
context.drawLinearGradient(
    background,
    start: CGPoint(x: 0, y: CGFloat(height)),
    end: CGPoint(x: 0, y: 0),
    options: []
)
let glow = CGGradient(
    colorsSpace: space,
    colors: [color(paper, 0.10), color(paper, 0)] as CFArray,
    locations: [0, 1]
)!
context.drawRadialGradient(
    glow,
    startCenter: CGPoint(x: 190, y: 420),
    startRadius: 0,
    endCenter: CGPoint(x: 190, y: 420),
    endRadius: 460,
    options: []
)
let shade = CGGradient(
    colorsSpace: space,
    colors: [color(rgb(0x0E2B52), 0.24), color(rgb(0x0E2B52), 0)] as CFArray,
    locations: [0, 1]
)!
context.drawRadialGradient(
    shade,
    startCenter: CGPoint(x: 880, y: 60),
    startRadius: 0,
    endCenter: CGPoint(x: 880, y: 60),
    endRadius: 440,
    options: []
)

// Faint oversized checklist rows at the edges (kept away from the lockup).
func ghostChecklist(at origin: CGPoint, rotation: CGFloat, flipped: Bool) {
    context.saveGState()
    context.translateBy(x: origin.x, y: origin.y)
    context.rotate(by: rotation)
    let s: CGFloat = flipped ? -1 : 1
    for row in 0..<3 {
        let y = CGFloat(1 - row) * 74
        let circle = CGRect(x: -34 * s, y: y - 34, width: 68, height: 68)
        context.setStrokeColor(color(paper, 0.07))
        context.setLineWidth(15)
        context.strokeEllipse(in: circle)
        let bar = CGRect(x: 52 * s, y: y - 13, width: 170, height: 26)
        let barPath = CGPath(roundedRect: bar, cornerWidth: 13, cornerHeight: 13, transform: nil)
        context.addPath(barPath)
        context.setFillColor(color(paper, 0.07))
        context.fillPath()
    }
    context.restoreGState()
}
ghostChecklist(at: CGPoint(x: 66, y: 250), rotation: 0.16, flipped: false)
ghostChecklist(at: CGPoint(x: 958, y: 250), rotation: -0.16, flipped: true)

// Load the store icon drawn by make-icon.swift.
guard
    let iconSource = CGImageSourceCreateWithURL(URL(fileURLWithPath: iconPath) as CFURL, nil),
    let icon = CGImageSourceCreateImageAtIndex(iconSource, 0, nil)
else {
    fatalError("could not read \(iconPath)")
}

// Typography.
func font(_ name: String, _ size: CGFloat) -> CTFont {
    CTFontCreateWithName(name as CFString, size, nil)
}
let wordmarkFont = font("Manrope-ExtraBold", 106)
let taglineFont = font("Manrope-SemiBold", 27)
let sublineFont = font("Manrope-Medium", 21)

func line(_ text: String, _ f: CTFont, _ c: CGColor) -> (CTLine, CGFloat) {
    let attrs: [NSAttributedString.Key: Any] = [
        NSAttributedString.Key(kCTFontAttributeName as String): f,
        NSAttributedString.Key(kCTForegroundColorAttributeName as String): c,
    ]
    let attributed = NSAttributedString(string: text, attributes: attrs)
    let ctLine = CTLineCreateWithAttributedString(attributed)
    let w = CGFloat(CTLineGetTypographicBounds(ctLine, nil, nil, nil))
    return (ctLine, w)
}

let wordmark = line("Flowlist", wordmarkFont, color(paper))
let tagline = line("Local-first tasks & reminders.", taglineFont, color(sand))
let subline = line("No account. No cloud.", sublineFont, color(paper, 0.86))

let iconSize: CGFloat = 164
let gap: CGFloat = 38
let textWidth = max(wordmark.1, max(tagline.1, subline.1))
let totalWidth = iconSize + gap + textWidth
let startX = (CGFloat(width) - totalWidth) / 2
let centerY = CGFloat(height) / 2

// Icon: rounded square with a soft shadow and thin paper stroke.
let iconRect = CGRect(x: startX, y: centerY - iconSize / 2, width: iconSize, height: iconSize)
let corner = iconSize * 0.3
let iconShape = CGPath(roundedRect: iconRect, cornerWidth: corner, cornerHeight: corner, transform: nil)
context.saveGState()
context.setShadow(offset: CGSize(width: 0, height: -14), blur: 34, color: color(rgb(0x081C38), 0.42))
context.addPath(iconShape)
context.setFillColor(color(slateBottom))
context.fillPath()
context.restoreGState()
context.saveGState()
context.addPath(iconShape)
context.clip()
context.draw(icon, in: iconRect)
context.restoreGState()
context.addPath(iconShape)
context.setStrokeColor(color(paper, 0.42))
context.setLineWidth(2.5)
context.strokePath()

// Text block, vertically centred with the icon.
let wordmarkCap = CTFontGetCapHeight(wordmarkFont)
let taglineCap = CTFontGetCapHeight(taglineFont)
let sublineCap = CTFontGetCapHeight(sublineFont)
let wordToTagline: CGFloat = 34
let taglineToSubline: CGFloat = 24
let accentHeight: CGFloat = 6
let accentGap: CGFloat = 22
let blockHeight = accentHeight + accentGap + wordmarkCap + wordToTagline + taglineCap + taglineToSubline + sublineCap
let blockTop = centerY + blockHeight / 2
let textX = startX + iconSize + gap

let accentRect = CGRect(x: textX, y: blockTop - accentHeight, width: 58, height: accentHeight)
context.addPath(CGPath(roundedRect: accentRect, cornerWidth: accentHeight / 2, cornerHeight: accentHeight / 2, transform: nil))
context.setFillColor(color(coral))
context.fillPath()

let wordmarkBaseline = blockTop - accentHeight - accentGap - wordmarkCap
let taglineBaseline = wordmarkBaseline - wordToTagline - taglineCap
let sublineBaseline = taglineBaseline - taglineToSubline - sublineCap

context.textMatrix = .identity
context.textPosition = CGPoint(x: textX, y: wordmarkBaseline)
CTLineDraw(wordmark.0, context)
context.textPosition = CGPoint(x: textX, y: taglineBaseline)
CTLineDraw(tagline.0, context)
context.textPosition = CGPoint(x: textX, y: sublineBaseline)
CTLineDraw(subline.0, context)

guard let image = context.makeImage() else { fatalError("could not render graphic") }
let url = URL(fileURLWithPath: outputPath)
guard
    let destination = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil)
else {
    fatalError("could not create \(outputPath)")
}
CGImageDestinationAddImage(destination, image, nil)
guard CGImageDestinationFinalize(destination) else {
    fatalError("could not write \(outputPath)")
}
print("wrote \(outputPath) (lockup \(Int(totalWidth)) px)")
