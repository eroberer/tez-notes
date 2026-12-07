// Renders the Tez logo ("t." mark from docs/index.html) to PNG; the app
// icons in this folder were made with it (macOS, run from this folder):
//   swiftc -O render.swift -o /tmp/render
//   F=../fonts/Newsreader-Italic.ttf
//   icns: render each of 16..512 (and @2x) with inset 0.09 into tez.iconset/, then
//         iconutil -c icns tez.iconset -o tez.icns
//   ico:  render 16 24 32 48 64 128 256 with inset 0.03 and pack the PNGs into tez.ico
// usage: render <font.ttf> <out.png> <size> <inset-fraction>
import Foundation
import CoreGraphics
import CoreText
import ImageIO
import UniformTypeIdentifiers

let args = CommandLine.arguments
let fontURL = URL(fileURLWithPath: args[1]) as CFURL
let out = URL(fileURLWithPath: args[2]) as CFURL
let size = Int(args[3])!
let inset = Double(args[4])!

let descs = CTFontManagerCreateFontDescriptorsFromURL(fontURL) as! [CTFontDescriptor]
let s = Double(size)
let box = s * (1 - 2 * inset)
let unit = box / 120.0
let wght: UInt32 = 0x77676874, opsz: UInt32 = 0x6F70737A
let attrs: [CFString: Any] = [kCTFontVariationAttribute: [wght: 500, opsz: 72]]
let desc = CTFontDescriptorCreateCopyWithAttributes(descs[0], attrs as CFDictionary)
let font = CTFontCreateWithFontDescriptor(desc, 100 * unit, nil)

let cs = CGColorSpace(name: CGColorSpace.sRGB)!
let ctx = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0, space: cs,
                    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
func rgb(_ hex: UInt32) -> CGColor {
    CGColor(srgbRed: CGFloat((hex >> 16) & 255) / 255, green: CGFloat((hex >> 8) & 255) / 255, blue: CGFloat(hex & 255) / 255, alpha: 1)
}
// Flip so (0,0) is top-left like SVG.
ctx.translateBy(x: 0, y: s)
ctx.scaleBy(x: 1, y: -1)
let o = s * inset
let rect = CGRect(x: o, y: o, width: box, height: box)
ctx.addPath(CGPath(roundedRect: rect, cornerWidth: 28 * unit, cornerHeight: 28 * unit, transform: nil))
ctx.setFillColor(rgb(0x16171B))
ctx.fillPath()

// "t" with its baseline at y=94, centered at x=54.
let str = NSAttributedString(string: "t", attributes: [kCTFontAttributeName as NSAttributedString.Key: font,
                                                       kCTForegroundColorAttributeName as NSAttributedString.Key: rgb(0xF4F4F6)])
let line = CTLineCreateWithAttributedString(str)
let w = CTLineGetTypographicBounds(line, nil, nil, nil)
ctx.saveGState()
ctx.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
ctx.textPosition = CGPoint(x: o + 54 * unit - w / 2, y: o + 94 * unit)
CTLineDraw(line, ctx)
ctx.restoreGState()

ctx.setFillColor(rgb(0xFF6A3D))
ctx.fillEllipse(in: CGRect(x: o + (86 - 7) * unit, y: o + (88 - 7) * unit, width: 14 * unit, height: 14 * unit))

let img = ctx.makeImage()!
let dest = CGImageDestinationCreateWithURL(out, UTType.png.identifier as CFString, 1, nil)!
CGImageDestinationAddImage(dest, img, nil)
CGImageDestinationFinalize(dest)
